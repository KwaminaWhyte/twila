//! `twila dap`: the debugger for editors, over the Debug Adapter Protocol on
//! stdin and stdout (ADR-066).
//!
//! The editor's `launch` starts an ordinary `twila test` or `twila dev --web`
//! as a child, so what the app prints stays apart from the protocol: the
//! child connects back over the loopback, with a token only it was given,
//! and answers the editor's requests itself ([`Held`]). This process passes
//! messages along and turns the child's output into the editor's console.

use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, mpsc};
use std::time::Duration;

use twila_lsp::json::{Json, NULL, obj};
use twila_lsp::{read_message, write_message};
use twila_vm::bytecode::Module;
use twila_vm::debug::{Debugger, Go, Paused, Why, children, stops};
use twila_vm::{InstanceId, Value};

/// Tells a child where its debugger listens: `<port>:<token>`.
const VAR: &str = "TWILA_DAP";
/// How long the child has to connect back.
const CONNECT: Duration = Duration::from_secs(20);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn response(req: &Json, body: Result<Json, String>) -> Json {
    let mut out = vec![
        ("type".to_string(), Json::from("response")),
        ("request_seq".to_string(), req.get("seq").clone()),
        ("command".to_string(), req.get("command").clone()),
        ("success".to_string(), Json::from(body.is_ok())),
    ];
    match body {
        Ok(Json::Null) => {}
        Ok(b) => out.push(("body".to_string(), b)),
        Err(e) => out.push(("message".to_string(), Json::from(e))),
    }
    Json::Obj(out)
}

fn event(name: &str, body: Json) -> Json {
    obj([
        ("type", "event".into()),
        ("event", name.into()),
        ("body", body),
    ])
}

fn output(category: &str, text: &str) -> Json {
    event(
        "output",
        obj([("category", category.into()), ("output", text.into())]),
    )
}

/// Messages to one side, numbered in the order they go out.
struct Out<W: Write> {
    to: W,
    seq: u32,
}

impl<W: Write> Out<W> {
    fn send(&mut self, m: Json) {
        let Json::Obj(mut fields) = m else { return };
        self.seq += 1;
        fields.retain(|(k, _)| k != "seq");
        fields.insert(0, ("seq".to_string(), self.seq.into()));
        // The other side is gone: its reader ends this process.
        let _ = write_message(&mut self.to, &Json::Obj(fields).to_string());
    }
}

// ---------------------------------------------------------------------------
// The adapter: what the editor starts.

type ToEditor = Arc<Mutex<Out<std::io::Stdout>>>;

pub fn run(args: &[&str]) -> ExitCode {
    if let [flag, ..] = args {
        return crate::help::unknown_flag("dap", flag, &[]);
    }
    let out: ToEditor = Arc::new(Mutex::new(Out {
        to: std::io::stdout(),
        seq: 0,
    }));
    let mut input = std::io::stdin().lock();
    let mut app: Option<App> = None;
    while let Some(text) = read_message(&mut input) {
        let Some(msg) = twila_lsp::json::parse(&text) else {
            continue;
        };
        let send = |m: Json| lock(&out).send(m);
        match msg.get("command").str().unwrap_or_default() {
            "initialize" => send(response(&msg, Ok(capabilities()))),
            "launch" => match App::launch(msg.get("arguments"), &out) {
                Ok(a) => {
                    app = Some(a);
                    send(response(&msg, Ok(NULL)));
                }
                Err(e) => send(response(&msg, Err(e))),
            },
            "attach" => send(response(
                &msg,
                Err("Twila's debugger starts the app itself: use `\"request\": \"launch\"`".into()),
            )),
            "disconnect" | "terminate" => {
                let last = msg.get("command").str() == Some("disconnect");
                if let Some(a) = &app {
                    let _ = lock(&a.child).kill();
                }
                send(response(&msg, Ok(NULL)));
                if last {
                    break;
                }
            }
            _ => {
                let passed = app.as_mut().is_some_and(|a| {
                    write_message(&mut a.link, &text).is_ok() && !a.ended.load(Ordering::SeqCst)
                });
                if !passed {
                    send(response(&msg, Err("the app isn't running".into())));
                }
            }
        }
    }
    if let Some(a) = &app {
        let mut child = lock(&a.child);
        let _ = child.kill();
        let _ = child.wait();
    }
    ExitCode::SUCCESS
}

fn capabilities() -> Json {
    obj([
        ("supportsConfigurationDoneRequest", true.into()),
        ("supportsEvaluateForHovers", true.into()),
        ("supportsLogPoints", true.into()),
        ("supportsTerminateRequest", true.into()),
        (
            "exceptionBreakpointFilters",
            vec![obj([
                ("filter", "crash".into()),
                ("label", "Crashes and failed tests".into()),
                ("default", true.into()),
            ])]
            .into(),
        ),
    ])
}

/// The program being debugged, in its own process.
struct App {
    child: Arc<Mutex<Child>>,
    link: TcpStream,
    ended: Arc<AtomicBool>,
}

/// `launch`'s arguments as the command they stand for.
fn command(args: &Json) -> Result<Vec<String>, String> {
    let program = args.get("program").str().filter(|p| !p.is_empty());
    let program = program.map(str::to_string);
    let mode = args.get("mode").str().unwrap_or("test");
    let mut cmd: Vec<String> = match mode {
        "test" => vec!["test".into()],
        "web" => vec!["dev".into(), "--web".into()],
        other => {
            return Err(format!(
                "`mode` is \"test\" or \"web\", not \"{other}\": code on a phone can't be paused yet"
            ));
        }
    };
    cmd.extend(program);
    if let Some(f) = args.get("filter").str().filter(|f| !f.is_empty()) {
        if mode != "test" {
            return Err("`filter` picks tests: it needs `\"mode\": \"test\"`".into());
        }
        cmd.extend(["--filter".to_string(), f.to_string()]);
    }
    cmd.extend(
        args.get("args")
            .arr()
            .iter()
            .filter_map(|a| a.str().map(str::to_string)),
    );
    Ok(cmd)
}

/// Text nobody else on this computer can guess: the hasher's keys come from
/// the system's random numbers.
fn token() -> String {
    let part = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u32(std::process::id());
        format!("{:016x}", h.finish())
    };
    part() + &part()
}

impl App {
    fn launch(args: &Json, out: &ToEditor) -> Result<App, String> {
        let cmd = command(args)?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("can't listen for the app: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let token = token();
        let exe = std::env::current_exe().map_err(|e| format!("can't find `twila`: {e}"))?;
        let mut child = Command::new(exe);
        child
            .args(&cmd)
            .env(VAR, format!("{port}:{token}"))
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = args.get("cwd").str().filter(|d| !d.is_empty()) {
            child.current_dir(dir);
        }
        let mut child = child
            .spawn()
            .map_err(|e| format!("can't start `twila {}`: {e}", cmd.join(" ")))?;
        let pipes = [
            child.stdout.take().map(|p| pipe(p, "stdout", out)),
            child.stderr.take().map(|p| pipe(p, "stderr", out)),
        ];
        let link = match accept(&listener, &token, &mut child) {
            Ok(l) => l,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let child = Arc::new(Mutex::new(child));
        let ended = Arc::new(AtomicBool::new(false));
        let reader = link.try_clone().map_err(|e| e.to_string())?;
        let (out, kept, over) = (out.clone(), child.clone(), ended.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(reader);
            while let Some(text) = read_message(&mut r) {
                if let Some(m) = twila_lsp::json::parse(&text) {
                    lock(&out).send(m);
                }
            }
            // It closed the link by ending; what it printed comes first.
            for p in pipes.into_iter().flatten() {
                let _ = p.join();
            }
            over.store(true, Ordering::SeqCst);
            let code = loop {
                match lock(&kept).try_wait() {
                    Ok(Some(s)) => break s.code().unwrap_or(1),
                    Ok(None) => {}
                    Err(_) => break 1,
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            let mut out = lock(&out);
            out.send(event("exited", obj([("exitCode", Json::Num(code.into()))])));
            out.send(event("terminated", obj([])));
        });
        Ok(App { child, link, ended })
    }
}

/// What the app prints, to the editor's console as it comes.
fn pipe(
    from: impl Read + Send + 'static,
    category: &'static str,
    out: &ToEditor,
) -> std::thread::JoinHandle<()> {
    let out = out.clone();
    std::thread::spawn(move || {
        let mut from = BufReader::new(from);
        let mut line = Vec::new();
        while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&line).into_owned();
            lock(&out).send(output(category, &text));
            line.clear();
        }
    })
}

/// Wait for the child to connect with its token. Anyone else is hung up on.
fn accept(listener: &TcpListener, token: &str, child: &mut Child) -> Result<TcpStream, String> {
    let start = std::time::Instant::now();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    loop {
        if let Ok((s, _)) = listener.accept() {
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut said = vec![0u8; token.len()];
            if (&s).read_exact(&mut said).is_ok() && said == token.as_bytes() {
                let _ = s.set_read_timeout(None);
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            continue;
        }
        if let Ok(Some(_)) = child.try_wait() {
            return Err("the app didn't start: the debug console says why".into());
        }
        if start.elapsed() > CONNECT {
            return Err("the app didn't connect to the debugger".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

// ---------------------------------------------------------------------------
// The child: a `twila test` or `twila dev --web` being debugged.

struct Breakpoint {
    id: usize,
    /// The line asked for, and the one it's on: the next with code.
    line: u32,
    at: Option<u32>,
    /// A logpoint's message, with `{task.title}` to fill in.
    log: Option<String>,
}

#[derive(Default)]
struct Shared {
    breaks: HashMap<PathBuf, Vec<Breakpoint>>,
    /// The lines each file built so far can pause at.
    lines: HashMap<PathBuf, BTreeSet<u32>>,
    next_id: usize,
    crashes: bool,
    /// The editor sent its breakpoints and said to start.
    ready: bool,
    /// It was told it can send them.
    asked: bool,
}

struct Link {
    out: Mutex<Out<TcpStream>>,
    shared: Mutex<Shared>,
    started: Condvar,
    version: AtomicU64,
    pausing: AtomicBool,
    paused: AtomicBool,
}

static LINK: OnceLock<Arc<Link>> = OnceLock::new();

/// Is this process being debugged? Then programs are built to pause.
pub fn on() -> bool {
    LINK.get().is_some()
}

/// Called first thing: connect to the debugger that started this process, if
/// one did. What this thread runs can be paused.
pub fn connect() -> Result<(), String> {
    let Ok(at) = std::env::var(VAR) else {
        return Ok(());
    };
    let (port, token) = at.split_once(':').ok_or("a malformed debugger address")?;
    let port: u16 = port.parse().map_err(|_| "a malformed debugger address")?;
    let mut s = TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("can't reach the debugger: {e}"))?;
    let _ = s.set_nodelay(true);
    s.write_all(token.as_bytes()).map_err(|e| e.to_string())?;
    let reader = s.try_clone().map_err(|e| e.to_string())?;
    let link = Arc::new(Link {
        out: Mutex::new(Out { to: s, seq: 0 }),
        shared: Mutex::default(),
        started: Condvar::new(),
        version: AtomicU64::new(0),
        pausing: AtomicBool::new(false),
        paused: AtomicBool::new(false),
    });
    let (tx, rx) = mpsc::channel();
    let l = link.clone();
    std::thread::spawn(move || {
        let mut r = BufReader::new(reader);
        while let Some(text) = read_message(&mut r) {
            if let Some(m) = twila_lsp::json::parse(&text) {
                l.request(m, &tx);
            }
        }
        // The editor is gone: so is the reason to run.
        std::process::exit(1);
    });
    twila_vm::debug::attach(Box::new(Held {
        link: link.clone(),
        requests: rx,
        refs: Vec::new(),
    }));
    let _ = LINK.set(link);
    Ok(())
}

/// A program was built: its lines can hold breakpoints. The first time, wait
/// for the editor's.
pub fn built(m: &Module) {
    let Some(link) = LINK.get() else { return };
    let files: Vec<PathBuf> = m.program.files.iter().map(|f| real(Path::new(f))).collect();
    let mut lines: HashMap<PathBuf, BTreeSet<u32>> =
        files.iter().map(|f| (f.clone(), BTreeSet::new())).collect();
    for (file, line, _) in stops(m) {
        if let Some(l) = lines.get_mut(&files[file as usize]) {
            l.insert(line);
        }
    }
    let mut s = lock(&link.shared);
    s.lines.extend(lines);
    let mut moved = Vec::new();
    let Shared { breaks, lines, .. } = &mut *s;
    for (file, all) in breaks {
        for b in all {
            let at = place(lines.get(file), b.line);
            if at != b.at {
                b.at = at;
                moved.push(b.json());
            }
        }
    }
    let first = !std::mem::replace(&mut s.asked, true);
    link.version.fetch_add(1, Ordering::SeqCst);
    for b in moved {
        let body = obj([("reason", "changed".into()), ("breakpoint", b)]);
        link.send(event("breakpoint", body));
    }
    if first {
        link.send(event("initialized", obj([])));
        while !s.ready {
            s = link.started.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// The path both sides mean, however each writes it.
fn real(p: &Path) -> PathBuf {
    p.canonicalize()
        .or_else(|_| std::path::absolute(p))
        .unwrap_or_else(|_| p.to_path_buf())
}

/// Where a breakpoint on `line` goes: the first line from there with code.
fn place(lines: Option<&BTreeSet<u32>>, line: u32) -> Option<u32> {
    lines?.range(line..).next().copied()
}

impl Breakpoint {
    fn json(&self) -> Json {
        let mut b = vec![
            ("id".to_string(), Json::from(self.id)),
            ("verified".to_string(), self.at.is_some().into()),
            ("line".to_string(), self.at.unwrap_or(self.line).into()),
        ];
        if self.at.is_none() {
            let why = "there's no code to pause at from here to the end of the file, or the app doesn't use this file";
            b.push(("message".to_string(), why.into()));
        }
        Json::Obj(b)
    }
}

impl Link {
    fn send(&self, m: Json) {
        lock(&self.out).send(m);
    }

    /// Requests that don't need the program to be paused are answered here,
    /// on their own thread; the rest go to [`Held`].
    fn request(&self, m: Json, paused: &mpsc::Sender<Json>) {
        let args = m.get("arguments");
        let body = match m.get("command").str().unwrap_or_default() {
            "setBreakpoints" => self.set_breakpoints(args),
            "setExceptionBreakpoints" => {
                let on = args.get("filters").arr();
                lock(&self.shared).crashes = on.iter().any(|f| f.str() == Some("crash"));
                NULL
            }
            "configurationDone" => {
                lock(&self.shared).ready = true;
                self.started.notify_all();
                NULL
            }
            "threads" => obj([(
                "threads",
                vec![obj([("id", 1u32.into()), ("name", "Twila".into())])].into(),
            )]),
            "pause" => {
                self.pausing.store(true, Ordering::SeqCst);
                NULL
            }
            _ if self.paused.load(Ordering::SeqCst) => {
                let _ = paused.send(m);
                return;
            }
            _ => {
                self.send(response(
                    &m,
                    Err("the app is running: pause it first".into()),
                ));
                return;
            }
        };
        self.send(response(&m, Ok(body)));
    }

    fn set_breakpoints(&self, args: &Json) -> Json {
        let file = real(Path::new(
            args.at(&["source", "path"]).str().unwrap_or_default(),
        ));
        let mut s = lock(&self.shared);
        let mut all = Vec::new();
        for b in args.get("breakpoints").arr() {
            let line = b.get("line").u32().unwrap_or(0);
            s.next_id += 1;
            all.push(Breakpoint {
                id: s.next_id,
                line,
                at: place(s.lines.get(&file), line),
                log: b.get("logMessage").str().map(str::to_string),
            });
        }
        let said: Vec<Json> = all.iter().map(Breakpoint::json).collect();
        s.breaks.insert(file, all);
        self.version.fetch_add(1, Ordering::SeqCst);
        obj([("breakpoints", said.into())])
    }
}

/// Something in the editor's variables view that opens.
#[derive(Clone)]
enum Ref {
    Locals(usize),
    Instance(InstanceId),
    Value(Value),
}

/// The program held still on its own thread, answering the editor until it's
/// told to go on.
struct Held {
    link: Arc<Link>,
    requests: mpsc::Receiver<Json>,
    /// What `variablesReference` numbers stand for, from 1, while paused.
    refs: Vec<Ref>,
}

impl Debugger for Held {
    fn version(&self) -> u64 {
        self.link.version.load(Ordering::Relaxed)
    }

    fn breaks(&mut self, files: &[String]) -> Vec<(u32, u32, usize)> {
        let s = lock(&self.link.shared);
        let mut out = Vec::new();
        for (i, f) in files.iter().enumerate() {
            for b in s.breaks.get(&real(Path::new(f))).into_iter().flatten() {
                out.extend(b.at.map(|line| (i as u32, line, b.id)));
            }
        }
        out
    }

    fn pausing(&self) -> bool {
        self.link.pausing.load(Ordering::Relaxed)
    }

    fn paused(&mut self, why: Why, at: &mut Paused) -> Go {
        let mut said = vec![
            ("threadId".to_string(), Json::from(1u32)),
            ("allThreadsStopped".to_string(), true.into()),
        ];
        let reason = match why {
            Why::Breakpoint(n) => {
                let log = {
                    let s = lock(&self.link.shared);
                    let mut all = s.breaks.values().flatten();
                    all.find(|b| b.id == n).and_then(|b| b.log.clone())
                };
                if let Some(log) = log {
                    let text = fill(&log, at) + "\n";
                    self.link.send(output("console", &text));
                    return Go::Keep;
                }
                said.push(("hitBreakpointIds".to_string(), vec![Json::from(n)].into()));
                "breakpoint"
            }
            Why::Step => "step",
            Why::Pause => {
                self.link.pausing.store(false, Ordering::SeqCst);
                "pause"
            }
            Why::Crash(m) => {
                // A test that says it can't run here isn't a failure.
                if !lock(&self.link.shared).crashes || m.contains(twila_runtime::testing::SKIPPED) {
                    return Go::Keep;
                }
                said.push(("description".to_string(), "Paused on a crash".into()));
                said.push(("text".to_string(), m.into()));
                "exception"
            }
        };
        said.push(("reason".to_string(), reason.into()));
        self.refs.clear();
        self.link.paused.store(true, Ordering::SeqCst);
        self.link.send(event("stopped", Json::Obj(said)));
        let go = loop {
            let Ok(m) = self.requests.recv() else {
                break Go::On;
            };
            let args = m.get("arguments");
            let (body, go) = match m.get("command").str().unwrap_or_default() {
                "continue" => (
                    Ok(obj([("allThreadsContinued", true.into())])),
                    Some(Go::On),
                ),
                "next" => (Ok(NULL), Some(Go::Over)),
                "stepIn" => (Ok(NULL), Some(Go::In)),
                "stepOut" => (Ok(NULL), Some(Go::Out)),
                "stackTrace" => (Ok(stack(args, at)), None),
                "scopes" => (self.scopes(args, at), None),
                "variables" => (self.variables(args, at), None),
                "evaluate" => (self.evaluate(args, at), None),
                other => (Err(format!("Twila's debugger has no `{other}`")), None),
            };
            if go.is_some() {
                self.link.paused.store(false, Ordering::SeqCst);
            }
            self.link.send(response(&m, body));
            if let Some(go) = go {
                break go;
            }
        };
        self.refs.clear();
        go
    }
}

/// The functions running, for the call stack.
fn stack(args: &Json, at: &Paused) -> Json {
    let m = &at.vm.module;
    let frames = at.frames();
    let from = args.get("startFrame").u32().unwrap_or(0) as usize;
    let most = match args.get("levels").u32() {
        None | Some(0) => usize::MAX,
        Some(n) => n as usize,
    };
    let shown = frames.iter().enumerate().skip(from).take(most);
    let list: Vec<Json> = shown
        .map(|(i, f)| {
            let mut out = vec![
                ("id".to_string(), Json::from(i + 1)),
                ("name".to_string(), m.code(f.func).name.as_str().into()),
                ("line".to_string(), f.line.into()),
                ("column".to_string(), Json::from(u32::from(f.line > 0))),
            ];
            if f.line > 0 {
                let path = real(Path::new(&m.program.files[f.file as usize]));
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let source = obj([
                    ("name", name.as_ref().into()),
                    ("path", path.to_string_lossy().as_ref().into()),
                ]);
                out.push(("source".to_string(), source));
            }
            Json::Obj(out)
        })
        .collect();
    obj([
        ("stackFrames", list.into()),
        ("totalFrames", frames.len().into()),
    ])
}

/// The most of a value's text a line shows, and items of a long list.
const TEXT: usize = 200;
const ITEMS: usize = 1000;

/// A value on one line.
fn text(at: &mut Paused, v: &Value) -> String {
    let t = match v {
        Value::Str(s) => format!("{s:?}"),
        Value::Closure(_) | Value::Bound(..) | Value::BuiltinFn(..) => "a function".into(),
        Value::Instance(id) => match at.host_name(*id) {
            Some(n) => n,
            None => "a screen".into(),
        },
        v => at.vm.show(v),
    };
    if t.chars().count() > TEXT {
        t.chars().take(TEXT).chain(['…']).collect()
    } else {
        t
    }
}

/// Follow `task.title` or `items[0].name` from the names frame `i` sees.
/// Looking runs none of the app's code, so calls and sums aren't answered.
fn look(path: &str, i: usize, at: &mut Paused) -> Result<Value, String> {
    let path = path.trim();
    let only = || format!("only names and paths, like `task.title` or `items[0]`, not `{path}`");
    let name_end = path
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(path.len());
    let (name, mut rest) = path.split_at(name_end);
    if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return Err(only());
    }
    let mut v = match named(name, i, at)? {
        Some(v) => at.read(v),
        None => return Err(format!("there's no `{name}` here")),
    };
    while !rest.is_empty() {
        let key = if let Some(r) = rest.strip_prefix("?.").or(rest.strip_prefix('.')) {
            let end = r
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(r.len());
            rest = &r[end..];
            r[..end].to_string()
        } else if rest.starts_with('[') {
            let end = rest.find(']').ok_or_else(only)?;
            let key = &rest[..=end];
            rest = &rest[end + 1..];
            // `items[i]`: the place `i` holds.
            let inside = &key[1..key.len() - 1];
            if inside.starts_with(|c: char| c.is_alphabetic()) {
                match look(inside, i, at)? {
                    Value::Str(s) => format!("[{s:?}]"),
                    k => format!("[{}]", at.vm.show(&k)),
                }
            } else {
                key.to_string()
            }
        } else {
            return Err(only());
        };
        if key.is_empty() {
            return Err(only());
        }
        let inside = match &v {
            Value::Instance(id) => {
                let all = at.members(*id).map(|m| m.1).unwrap_or_default();
                let held = all.into_iter().filter_map(|(n, v)| Some((n, v?)));
                held.collect()
            }
            v => children(at.vm, v),
        };
        let count = match &v {
            Value::Str(s) if key == "count" => {
                Some(at.vm.show(&Value::Str(s.clone())).chars().count())
            }
            Value::List(_) | Value::Set(_) | Value::Map(_) if key == "count" => Some(inside.len()),
            _ => None,
        };
        v = match (inside.into_iter().find(|(n, _)| *n == key), count) {
            (Some((_, v)), _) => at.read(v),
            (None, Some(n)) => Value::Int(n as i64),
            (None, None) => return Err(format!("{} has no `{key}` to show", v.kind())),
        };
    }
    Ok(v)
}

/// The value `name` stands for in frame `i`: a local, a member of its
/// screen, `self` or `app`.
fn named(name: &str, i: usize, at: &mut Paused) -> Result<Option<Value>, String> {
    if let Some((_, v)) = at.locals(i).into_iter().find(|(n, _)| n == name) {
        return Ok(Some(v));
    }
    if name == "app" {
        return Ok(at.host.app().ok());
    }
    let Some(id) = at.instance(i) else {
        return Ok(None);
    };
    if name == "self" {
        return Ok(Some(Value::Instance(id)));
    }
    let members = at.members(id).map(|m| m.1).unwrap_or_default();
    match members.into_iter().find(|(n, _)| n == name) {
        Some((_, None)) => Err(format!("`{name}` isn't worked out yet")),
        found => Ok(found.and_then(|f| f.1)),
    }
}

/// A logpoint's text with each `{path}` filled in.
fn fill(log: &str, at: &mut Paused) -> String {
    let mut out = String::new();
    let mut rest = log;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let path = &rest[open + 1..open + close];
        match look(path, 0, at) {
            // As `log("{task.title}")` writes it.
            Ok(v) => out.push_str(&at.vm.show(&v)),
            Err(e) => out.push_str(&format!("{{{path}: {e}}}")),
        }
        rest = &rest[open + close + 1..];
    }
    out + rest
}

impl Held {
    fn refer(&mut self, r: Ref) -> Json {
        self.refs.push(r);
        self.refs.len().into()
    }

    fn scopes(&mut self, args: &Json, at: &mut Paused) -> Result<Json, String> {
        let i = frame(args, at)?;
        let mut out = Vec::new();
        let mut add = |held: &mut Held, name: &str, r: Ref| {
            out.push(obj([
                ("name", name.into()),
                ("variablesReference", held.refer(r)),
                ("expensive", false.into()),
            ]));
        };
        add(self, "Locals", Ref::Locals(i));
        let own = at.instance(i);
        if let Some(id) = own {
            let name = at.host_name(id).unwrap_or_else(|| "Screen".into());
            add(self, &name, Ref::Instance(id));
        }
        if let Ok(Value::Instance(app)) = at.host.app()
            && own != Some(app)
        {
            add(self, "App", Ref::Instance(app));
        }
        Ok(obj([("scopes", out.into())]))
    }

    fn variables(&mut self, args: &Json, at: &mut Paused) -> Result<Json, String> {
        let n = args.get("variablesReference").u32().unwrap_or(0) as usize;
        let r = n.checked_sub(1).and_then(|n| self.refs.get(n)).cloned();
        let all: Vec<(String, Option<Value>)> = match r.ok_or("that's from an earlier pause")? {
            Ref::Locals(i) => {
                let locals = at.locals(i).into_iter();
                locals.map(|(n, v)| (n, Some(v))).collect()
            }
            Ref::Instance(id) => at.members(id).map(|m| m.1).unwrap_or_default(),
            Ref::Value(v) => {
                let inside = children(at.vm, &v).into_iter();
                inside.map(|(n, v)| (n, Some(v))).collect()
            }
        };
        let left = all.len().saturating_sub(ITEMS);
        let mut out = Vec::new();
        for (name, v) in all.into_iter().take(ITEMS) {
            let Some(v) = v else {
                out.push(obj([
                    ("name", name.as_str().into()),
                    ("value", "not worked out yet".into()),
                    ("variablesReference", 0u32.into()),
                ]));
                continue;
            };
            let (value, inside) = self.value(v, at);
            out.push(obj([
                ("name", name.as_str().into()),
                ("value", value),
                ("variablesReference", inside),
            ]));
        }
        if left > 0 {
            out.push(obj([
                ("name", "…".into()),
                ("value", format!("{left} more").into()),
                ("variablesReference", 0u32.into()),
            ]));
        }
        Ok(obj([("variables", out.into())]))
    }

    fn evaluate(&mut self, args: &Json, at: &mut Paused) -> Result<Json, String> {
        let i = frame(args, at).unwrap_or(0);
        let v = look(args.get("expression").str().unwrap_or_default(), i, at)?;
        let (value, inside) = self.value(v, at);
        Ok(obj([("result", value), ("variablesReference", inside)]))
    }

    /// A value's text, and its number if it opens.
    fn value(&mut self, v: Value, at: &mut Paused) -> (Json, Json) {
        let v = at.read(v);
        let shown = text(at, &v).into();
        let inside = match &v {
            Value::Instance(id) => self.refer(Ref::Instance(*id)),
            v if children(at.vm, v).is_empty() => 0u32.into(),
            _ => self.refer(Ref::Value(v)),
        };
        (shown, inside)
    }
}

/// The frame a request is about, by its place in the stack.
fn frame(args: &Json, at: &Paused) -> Result<usize, String> {
    let id = args.get("frameId").u32().unwrap_or(1) as usize;
    let i = id.checked_sub(1).filter(|i| *i < at.frames().len());
    i.ok_or_else(|| "that's from an earlier pause".to_string())
}
