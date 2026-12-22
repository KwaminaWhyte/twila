//! A running app on the headless host, served over HTTP on localhost:
//! the web preview (`twila dev --web`) and the driver (`twila drive`)
//! talk to it. It watches the source files and hot-reloads on save,
//! keeping state.
//!
//! - `GET /` the preview page; `GET /events` mount ops as server-sent events
//! - `POST /tap {"id": 4}`, `POST /change {"id": 5, "value": "milk"}`
//! - `POST /drive ["tap", "Add"]` a driver command; the answer is text

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use twila_runtime::headless::Headless;
use twila_runtime::{MemoryStorage, Mock};
use twila_ui_proto::{Op, Prop};
use twila_vm::Value;

use crate::build::quote;

pub struct Session {
    /// The twila.toml environment it runs with: "dev" unless `--env`.
    env_name: String,
    path: PathBuf,
    files: Vec<(PathBuf, Option<SystemTime>)>,
    pub h: Headless,
    /// The build error after a save that doesn't compile.
    error: Option<String>,
    /// Open `/events` streams.
    clients: Vec<TcpStream>,
    /// Log lines already given to `twila drive logs`.
    log_seen: usize,
    /// Hand-offs (ADR-025) already sent to the previews.
    handed_seen: usize,
    /// The theme's colors last sent to the previews (`name #hex` per line).
    palette_sent: String,
    /// Whether they last heard dark (`Appearance.setMode`).
    dark_sent: bool,
    stop: bool,
    /// Bumped on each successful rebuild; device hosts poll it. It starts
    /// from the clock, so a phone can say which session's code it runs.
    version: u64,
    /// The first version: a phone running an older one runs another
    /// session's code (or its own bundled app).
    pub first_version: u64,
    /// The mocks as JSON, for device hosts.
    mocks_json: String,
    /// `--api` origins sent elsewhere, for device hosts.
    rewrites: Vec<(String, String)>,
    /// Device hosts waiting (`GET /next?v=N`) for a version after N.
    waiting: Vec<(TcpStream, u64)>,
    /// `twila dev --android` or `--ios`: driver commands go to that
    /// platform's dev host (`android`, `ios`), not to another one still
    /// connected.
    pub device: Option<&'static str>,
    /// A real iPhone: this Mac's network address, which replaces
    /// `localhost` in the `--api` targets it's given.
    pub lan: Option<String>,
    /// The id given to the iOS dev host this session started: only it
    /// gets driver commands, not another one that also reaches this Mac
    /// (the simulator's, while an iPhone is driven).
    pub host_id: Option<String>,
    /// A driver command the phone hasn't picked up yet, and since when.
    drive_cmd: Option<(String, Instant)>,
    /// The `twila drive` waiting for the phone's answer, until a deadline.
    drive_client: Option<(TcpStream, Instant)>,
    /// The phone's dev host waiting (`GET /drive-next`) for a command.
    drive_poll: Option<(TcpStream, Instant)>,
    /// When this session's dev host last asked for a command or answered
    /// one; none until it first connects.
    host_seen: Option<Instant>,
    /// The dev host was built from other sources than this `twila`: what
    /// to tell anyone who drives it.
    pub stale_host: Option<String>,
    /// Print a warning when the host is stale (`twila dev`); `twila test`
    /// makes it the run's error instead.
    pub warn_stale: bool,
    /// The web preview: what the app asks the browser for (a file, a code)
    /// and isn't answered yet (ADR-032).
    asks: Rc<RefCell<Asks>>,
    /// Files the browser gave so far, each in its own folder.
    uploaded: usize,
    /// `env.<name>` for dev, sent with the source.
    env: Vec<twila_types::env::EnvValue>,
    /// The sign-in the popup is open for (ADR-033).
    signing_in: Option<u64>,
    /// Served for a browser preview (`twila dev --web`), not only driven.
    web: bool,
    /// What a phone on the network puts first in every path
    /// (`/t/<token>/source`): only one this session started knows it, so
    /// others on the Wi-Fi can't read the app (or its secrets) or drive it.
    pub token: String,
}

/// The camera, pickers and scanner in the web preview: the browser
/// answers them with a file input and a prompt. Sign-in pages open in a
/// popup, which comes back to the dev server's `/auth`. A checkout page
/// opens in a tab and the person says where it came back to; a payment
/// sheet is played by the page (ADR-043).
#[derive(Default)]
pub struct Asks {
    /// Browsers showing the preview: none, and nothing answers.
    pub browsers: usize,
    /// Calls to send to the browser: id, `module.name`, arguments.
    pub out: Vec<(u64, String, String)>,
    /// The browser answers the camera, pickers and scanner (the web
    /// preview, not a driven session).
    pub files: bool,
    /// Sign-in pages to open: the runtime's call id and the address.
    pub sign_ins: Vec<(u64, String)>,
}

struct Browser(Rc<RefCell<Asks>>);

impl twila_runtime::Native for Browser {
    fn call(
        &mut self,
        id: u64,
        module: &str,
        name: &str,
        args: &str,
    ) -> twila_runtime::NativeAnswer {
        use twila_runtime::NativeAnswer as Answer;
        let mut asks = self.0.borrow_mut();
        if (module, name) == ("auth", "browse") {
            let url = match twila_vm::json::parse(args) {
                Some(Value::Map(kv)) => kv
                    .iter()
                    .find(|e| e.0.as_str() == Some("url"))
                    .and_then(|e| e.1.as_str().map(String::from))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            asks.sign_ins.push((id, url));
            return Answer::Later;
        }
        // Checkout pages and payment sheets (ADR-043): the browser shows
        // the page in a tab and asks where it came back to, and plays the
        // wallet's sheet.
        let ours = matches!(
            (module, name),
            ("camera", _)
                | ("photos", "pick")
                | ("files", "pick")
                | ("scanner", "scan")
                | ("browser", "checkout")
                | ("pay", "request")
        );
        if !ours || !asks.files || asks.browsers == 0 {
            return Answer::Missing;
        }
        asks.out
            .push((id, format!("{module}.{name}"), args.to_string()));
        Answer::Later
    }
}

/// Where the web preview keeps files the browser gave.
fn uploads() -> PathBuf {
    std::env::temp_dir().join(format!("twila-preview-{}", std::process::id()))
}

/// How long the phone's `GET /drive-next` is held before an empty answer.
const POLL_HOLD: Duration = Duration::from_secs(25);
/// How long a driver command waits for a dev host that hasn't connected yet.
const HOST_CONNECT: Duration = Duration::from_secs(60);
/// How long it waits for a connected host that stopped asking for commands.
const HOST_SILENT: Duration = Duration::from_secs(10);

/// What a platform's dev host is built from when it matches this `twila`
/// (`hosts/build_stamp.rs`, stamped by `build.rs`).
pub fn host_stamp(platform: &str) -> &'static str {
    match platform {
        // The Mac's is the iOS host, built for it.
        "ios" | "mac" => env!("TWILA_HOST_IOS"),
        _ => env!("TWILA_HOST_ANDROID"),
    }
}

/// What to say about a dev host that reported `build` (none from one too
/// old to report it), or none when it matches this `twila`.
pub fn stale_host(platform: &str, build: Option<&str>, iphone: bool) -> Option<String> {
    let want = host_stamp(platform);
    if build == Some(want) {
        return None;
    }
    let home = crate::home::home();
    let (root, prebuilt) = match &home {
        Some(h) => (h.root.clone(), h.dev_host(platform)),
        None => (PathBuf::from("<Twila source folder>"), None),
    };
    let (place, fix) = rebuild_hint(platform, iphone, &root, prebuilt.as_deref());
    let built = match build {
        Some(b) => {
            format!("was built from other Twila sources (build {b}, this `twila` wants {want})")
        }
        None => "is older than this `twila` (it doesn't say what it was built from)".to_string(),
    };
    Some(format!(
        "the Twila dev host {place} {built}, so it may not run this code as `twila` does. Reinstall it:\n  {fix}"
    ))
}

/// Where a stale dev host is, and the command that replaces it: the
/// prebuilt one a release ships (`home.rs`), or a build from source.
fn rebuild_hint(
    platform: &str,
    iphone: bool,
    root: &std::path::Path,
    prebuilt: Option<&std::path::Path>,
) -> (&'static str, String) {
    let script = |p: &str| root.join(p).display().to_string();
    match (platform, iphone, prebuilt) {
        ("mac", ..) => (
            "for the Mac",
            format!("bash {} --mac", script("hosts/ios/devhost/build.sh")),
        ),
        ("ios", true, _) => (
            "on the iPhone",
            format!(
                "TWILA_TEAM=<team ID> bash {} --device",
                script("hosts/ios/devhost/build.sh")
            ),
        ),
        ("ios", false, Some(app)) => (
            "in the simulator",
            format!("xcrun simctl install booted {}", app.display()),
        ),
        ("ios", false, None) => (
            "in the simulator",
            format!("bash {}", script("hosts/ios/devhost/build.sh")),
        ),
        (_, _, Some(apk)) => ("on the device", format!("adb install -r {}", apk.display())),
        _ => (
            "on the device",
            format!("bash {}", script("hosts/android/devhost/build.sh")),
        ),
    }
}

/// The value of `key` in a request path's query (`/drive-next?v=3`).
fn query<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    path.split(['?', '&'])
        .skip(1)
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

fn stamp(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Session {
    pub fn start(
        path: PathBuf,
        mocks: Vec<Mock>,
        mocks_json: String,
        rewrites: Vec<(String, String)>,
    ) -> Result<Session, String> {
        Session::start_env(path, mocks, mocks_json, rewrites, "dev")
    }

    /// [`Session::start`] with twila.toml's `[env.NAME]` values (ADR-028):
    /// `twila dev --env production` runs against the real servers.
    pub fn start_env(
        path: PathBuf,
        mocks: Vec<Mock>,
        mocks_json: String,
        rewrites: Vec<(String, String)>,
        env_name: &str,
    ) -> Result<Session, String> {
        let b = crate::build::build_env(std::slice::from_ref(&path), false, env_name, false)?;
        let mut h = Headless::new(b.module, Box::new(MemoryStorage::default()), mocks);
        h.rt.assets = Some(crate::run::assets_for(&path));
        let asks = Rc::new(RefCell::new(Asks::default()));
        h.rt.native = Some(Box::new(Browser(asks.clone())));
        crate::run::connect(&mut h, rewrites.clone());
        h.launch();
        h.take_applied();
        let version = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u64);
        Ok(Session {
            env_name: env_name.to_string(),
            env: b.env,
            files: b
                .files
                .into_iter()
                .map(|f| (f.clone(), stamp(&f)))
                .collect(),
            path,
            h,
            error: None,
            clients: Vec::new(),
            log_seen: 0,
            handed_seen: 0,
            palette_sent: String::new(),
            dark_sent: false,
            stop: false,
            version,
            first_version: version,
            mocks_json,
            rewrites,
            waiting: Vec::new(),
            device: None,
            lan: None,
            host_id: None,
            drive_cmd: None,
            drive_client: None,
            drive_poll: None,
            host_seen: None,
            stale_host: None,
            warn_stale: true,
            asks,
            uploaded: 0,
            signing_in: None,
            web: false,
            token: random_token(),
        })
    }

    /// Rebuild if a file changed; gives the time it took.
    pub fn watch(&mut self) -> Option<Duration> {
        let changed = self.files.iter().any(|(p, s)| stamp(p) != *s);
        if !changed {
            return None;
        }
        let t = Instant::now();
        match crate::build::build_env(
            std::slice::from_ref(&self.path),
            false,
            &self.env_name,
            false,
        ) {
            Ok(b) => {
                self.env = b.env;
                self.files = b
                    .files
                    .into_iter()
                    .map(|f| (f.clone(), stamp(&f)))
                    .collect();
                self.h.reload(b.module);
                self.version += 1;
                self.answer_waiting();
                if self.error.take().is_some() {
                    self.broadcast("{\"error\":null}");
                }
            }
            Err(e) => {
                for (p, s) in &mut self.files {
                    *s = stamp(p);
                }
                let msg = format!("{{\"error\":{}}}", quote(&e));
                eprintln!("{e}");
                eprintln!("The app keeps running the last code that built.");
                self.error = Some(e);
                self.broadcast(&msg);
                // Phones build it too, so their error box shows the same
                // error over the app still running the last good code.
                self.version += 1;
                self.answer_waiting();
                self.push_ops();
                return None;
            }
        }
        self.push_ops();
        Some(t.elapsed())
    }

    /// What a phone's dev host builds: the app's file, or with imports a
    /// bundle of every file of the program, entry first
    /// ([`twila_types::bundle`]).
    /// The `env` values go with it, as `.twila/env` (ADR-028), and the
    /// names of the files in `assets`, for the checks that look for one
    /// (a theme's font); the phone fetches the files from `/asset/`.
    fn source(&self) -> std::io::Result<String> {
        let assets = self.assets();
        if self.files.is_empty()
            || (self.files.len() < 2 && self.env.is_empty() && assets.is_empty())
        {
            return std::fs::read_to_string(&self.path);
        }
        let mut files = Vec::with_capacity(self.files.len() + 1);
        // A package's files travel under `.packages/<name>/` (ADR-035).
        let packages = twila_types::packages_of(&self.path);
        let dir = twila_types::project_dir(&self.path);
        for (p, _) in &self.files {
            let at = twila_types::bundle::place(dir, &packages, p);
            files.push((at, std::fs::read_to_string(p)?));
        }
        if !self.env.is_empty() {
            let dir = twila_types::project_dir(&self.path);
            files.push((
                dir.join(twila_types::env::BUNDLE_PATH),
                twila_types::env::encode(&self.env),
            ));
        }
        let assets: Vec<std::path::PathBuf> = assets
            .into_iter()
            .map(|(name, _)| self.asset_dir().join(name))
            .collect();
        Ok(twila_types::bundle::encode_with_assets(&files, &assets))
    }

    /// Give device hosts waiting for a newer version the new source:
    /// `<version>\n<source>`.
    fn answer_waiting(&mut self) {
        let Ok(src) = self.source() else {
            return;
        };
        let body = format!("{}\n{src}", self.version);
        let version = self.version;
        for (mut s, _) in self.waiting.drain(..).filter(|(_, v)| *v < version) {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(body.as_bytes());
        }
    }

    fn broadcast(&mut self, data: &str) {
        let msg = format!("data: {data}\n\n");
        self.clients
            .retain_mut(|c| c.write_all(msg.as_bytes()).and_then(|_| c.flush()).is_ok());
        self.asks.borrow_mut().browsers = self.clients.len();
    }

    /// Send what changed to every preview.
    fn push_ops(&mut self) {
        let ops = self.h.take_applied();
        if !ops.is_empty() {
            let msg = format!("{{\"ops\":{}}}", ops_json(&ops));
            self.broadcast(&msg);
        }
        // The theme's colors, when they change (an edit, dark mode).
        let palette = self.h.rt.palette();
        let dark = self.h.rt.dark();
        if palette != self.palette_sent || dark != self.dark_sent {
            self.broadcast(&format!(
                "{{\"dark\":{dark},\"palette\":{}}}",
                quote(&palette)
            ));
            self.palette_sent = palette;
            self.dark_sent = dark;
        }
        self.push_hand_offs();
        // A sign-in page to open: the preview opens it in a popup.
        let asked = std::mem::take(&mut self.asks.borrow_mut().sign_ins);
        for (id, url) in asked {
            if let Some(old) = self.signing_in.replace(id) {
                self.h.rt.native_reply(old, "null");
            }
            self.broadcast(&format!("{{\"signIn\":{}}}", quote(&url)));
        }
    }

    /// What the app handed to the phone since last time, for the browser
    /// to do: copy the text, or open the address (a page, `tel:`, `sms:`).
    /// The camera, pickers and scanner the app asked for: the browser
    /// answers (`POST /native-reply`).
    fn push_hand_offs(&mut self) {
        use twila_runtime::standin::HandOff;
        let asks = std::mem::take(&mut self.asks.borrow_mut().out);
        for (id, what, args) in asks {
            let msg = format!(
                "{{\"ask\":{{\"id\":{id},\"what\":{},\"args\":{args}}}}}",
                quote(&what)
            );
            self.broadcast(&msg);
        }
        let Some(s) = &self.h.rt.stand_in else {
            return;
        };
        let new: Vec<HandOff> = s.handed_off[self.handed_seen.min(s.handed_off.len())..].to_vec();
        self.handed_seen = s.handed_off.len();
        for h in new {
            let msg = match (&h, h.url()) {
                // The browser follows the computer's location from now on.
                (HandOff::Asked(p), _) if p == "location" => "{\"locate\":true}".to_string(),
                (HandOff::Copied(t), _) => format!("{{\"copy\":{}}}", quote(t)),
                (_, Some(url)) => format!("{{\"open\":{}}}", quote(&url)),
                _ => format!("{{\"note\":{}}}", quote(&h.to_string())),
            };
            self.broadcast(&msg);
        }
    }

    /// Serve until `twila drive stop`. `tick` runs the virtual clock at
    /// the wall clock's pace (the web preview), else time only moves when
    /// the driver waits.
    pub fn serve(&mut self, listener: TcpListener, tick: bool) {
        let _ = listener.set_nonblocking(true);
        // Sign-in in the preview comes back here (register it with the
        // provider for dev).
        if let Ok(a) = listener.local_addr() {
            self.h.rt.auth.web_redirect = Some(format!("http://localhost:{}/auth", a.port()));
        }
        // The web preview: the browser answers the camera, pickers and
        // scanner, while one shows the app.
        self.web = tick;
        if tick {
            if let Some(s) = self.h.rt.stand_in.as_mut() {
                s.browser = true;
            }
            self.asks.borrow_mut().files = true;
        }
        let mut last = Instant::now();
        let mut last_watch = Instant::now();
        while !self.stop {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    self.handle(stream);
                    self.push_ops();
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
            if tick {
                let dt = last.elapsed().as_secs_f64();
                last = Instant::now();
                if self.h.rt.busy() {
                    self.h.rt.advance(dt);
                    self.h.sync();
                    self.push_ops();
                }
            }
            self.expire_drive();
            if last_watch.elapsed() >= Duration::from_millis(50) {
                last_watch = Instant::now();
                if let Some(took) = self.watch() {
                    eprintln!("reloaded in {} ms", took.as_millis());
                }
            }
        }
    }

    fn handle(&mut self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let Some((method, path, headers, raw)) = read_request(&mut stream) else {
            return;
        };
        let local = stream.peer_addr().is_ok_and(|a| a.ip().is_loopback());
        let port = stream.local_addr().map_or(0, |a| a.port());
        let ask = Ask {
            method: &method,
            path: &path,
            headers: &headers,
            local,
            port,
        };
        let path = match ask.allowed(&self.token, self.lan.as_deref()) {
            Ok(p) => p,
            Err(why) => {
                answer(stream, "403 Forbidden", why);
                return;
            }
        };
        let body = String::from_utf8_lossy(&raw).to_string();
        let reply = |stream: &mut TcpStream, status: &str, kind: &str, body: &str| {
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        };
        // `GET /next?v=N`: answered at once if newer code exists, else held
        // until the next successful rebuild.
        if method == "GET"
            && let Some(v) = path.strip_prefix("/next?v=")
        {
            let v = v.parse().unwrap_or(0);
            self.waiting.push((stream, v));
            if v < self.version {
                self.answer_waiting();
            }
            return;
        }
        match (method.as_str(), path.as_str()) {
            ("GET", "/") => {
                let name = self
                    .path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let page = include_str!("web.html")
                    .replace("{{name}}", &name)
                    .replace("{{mapStyle}}", &self.map_style().replace('"', ""));
                reply(&mut stream, "200 OK", "text/html; charset=utf-8", &page);
            }
            // The provider sent the popup back: the address goes to the
            // runtime, which checks it and asks for the tokens.
            ("GET", p) if p == "/auth" || p.starts_with("/auth?") => {
                let back = match &self.h.rt.auth.web_redirect {
                    Some(r) => format!("{r}{}", &p["/auth".len()..]),
                    None => p.to_string(),
                };
                if let Some(id) = self.signing_in.take() {
                    self.h.rt.native_reply(id, &quote(&back));
                }
                let page = "<!doctype html><meta charset=utf-8><title>Signed in</title><p style=\"font:16px system-ui;margin:2em\">Back to the app. You can close this window.</p><script>window.close()</script>";
                reply(&mut stream, "200 OK", "text/html; charset=utf-8", page);
            }
            // The popup closed without coming back: the person cancelled.
            ("POST", "/auth-cancel") => {
                if let Some(id) = self.signing_in.take() {
                    self.h.rt.native_reply(id, "null");
                }
                reply(&mut stream, "200 OK", "text/plain", "");
            }
            ("GET", "/events") => {
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n";
                let mut first = format!(
                    "data: {{\"reset\":true,\"dark\":{},\"palette\":{},\"ops\":{}}}\n\n",
                    self.h.rt.dark(),
                    quote(&self.h.rt.palette()),
                    ops_json(&self.h.snapshot())
                );
                if let Some(e) = &self.error {
                    first.push_str(&format!("data: {{\"error\":{}}}\n\n", quote(e)));
                }
                if stream.write_all(head.as_bytes()).is_ok()
                    && stream.write_all(first.as_bytes()).is_ok()
                {
                    self.clients.push(stream);
                    self.asks.borrow_mut().browsers = self.clients.len();
                }
            }
            // The web preview answers the camera, pickers and scanner
            // (ADR-032): each file the person chose, then the answer.
            ("POST", p) if p.starts_with("/upload?name=") => {
                let name = unescape(&p["/upload?name=".len()..]);
                let name = std::path::Path::new(&name)
                    .file_name()
                    .map_or("file".into(), |n| n.to_string_lossy().to_string());
                self.uploaded += 1;
                let dir = uploads().join(self.uploaded.to_string());
                let to = dir.join(&name);
                match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&to, &raw)) {
                    Ok(()) => reply(
                        &mut stream,
                        "200 OK",
                        "text/plain; charset=utf-8",
                        &to.display().to_string(),
                    ),
                    Err(e) => reply(
                        &mut stream,
                        "500 Internal Server Error",
                        "text/plain",
                        &e.to_string(),
                    ),
                }
            }
            ("POST", p) if p.starts_with("/native-reply?id=") => {
                let id = p["/native-reply?id=".len()..].parse().unwrap_or(0);
                self.h.rt.native_reply(id, &body);
                self.h.sync();
                reply(&mut stream, "200 OK", "text/plain", "ok");
            }
            // A file the browser gave, for `Image` and `Video`.
            ("GET", p) if p.starts_with("/file?path=") => {
                let path = PathBuf::from(unescape(&p["/file?path=".len()..]));
                let inside = path
                    .canonicalize()
                    .ok()
                    .zip(uploads().canonicalize().ok())
                    .is_some_and(|(f, d)| f.starts_with(d));
                match std::fs::read(&path) {
                    Ok(bytes) if inside => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            content_type(&path),
                            bytes.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&bytes);
                    }
                    _ => reply(&mut stream, "404 Not Found", "text/plain", "no such file"),
                }
            }
            ("POST", "/tap" | "/change" | "/submit" | "/event") => {
                let v = twila_vm::json::parse(&body);
                let get = |k: &str| match &v {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .map(|e| e.1.clone()),
                    _ => None,
                };
                let id = get("id").and_then(|v| v.as_int()).unwrap_or(-1) as u32;
                let r = if path == "/tap" {
                    self.h.rt.tap(id)
                } else if path == "/submit" {
                    // Return on a field's last field: its `submit:`.
                    self.h.rt.native_event(id, "submit", "")
                } else if path == "/event" {
                    // A map panned or a pin tapped:
                    // `{"id": 7, "event": "pick", "args": [2]}`.
                    let event = get("event")
                        .and_then(|e| e.as_str().map(str::to_string))
                        .unwrap_or_default();
                    let args = match get("args") {
                        Some(Value::List(l)) => {
                            // Numbers, and words (a `RichText` link's address).
                            let nums: Vec<String> = l
                                .iter()
                                .filter_map(|a| match a.as_str() {
                                    Some(s) => Some(format!(
                                        "\"{}\"",
                                        s.replace('\\', "\\\\").replace('"', "\\\"")
                                    )),
                                    None => a.as_f64().map(|x| x.to_string()),
                                })
                                .collect();
                            format!("[{}]", nums.join(","))
                        }
                        _ => String::new(),
                    };
                    self.h.rt.native_event(id, &event, &args)
                } else {
                    let value = match get("value") {
                        Some(Value::Str(s)) => Prop::Str(s.to_string()),
                        Some(Value::Bool(b)) => Prop::Bool(b),
                        Some(v) => Prop::Num(v.as_f64().unwrap_or(0.0)),
                        None => Prop::Str(String::new()),
                    };
                    self.h.rt.change(id, value)
                };
                self.h.sync();
                match r {
                    Ok(()) => reply(&mut stream, "200 OK", "text/plain", "ok"),
                    Err(e) => reply(&mut stream, "400 Bad Request", "text/plain", &e),
                }
            }
            // The browser's language (`"fr-FR"`), at start and when it
            // changes: the app shows itself in it (ADR-024).
            ("POST", "/locale") => {
                if let Some(Value::Str(code)) = twila_vm::json::parse(&body) {
                    self.h.rt.set_locale(&code);
                    self.h.sync();
                }
                reply(&mut stream, "200 OK", "text/plain", "ok")
            }
            // Light or dark: the browser's, or the preview's switch. An
            // `Image`'s asset shows its `~dark` twin in dark (ADR-047).
            ("POST", "/dark") => {
                if let Some(Value::Bool(dark)) = twila_vm::json::parse(&body) {
                    self.h.rt.set_dark(dark);
                    self.h.sync();
                }
                reply(&mut stream, "200 OK", "text/plain", "ok")
            }
            // The browser's connection came or went (`navigator.onLine`).
            ("POST", "/online") => {
                if let Some(Value::Bool(on)) = twila_vm::json::parse(&body) {
                    self.h.rt.set_connected(on);
                    self.h.sync();
                }
                reply(&mut stream, "200 OK", "text/plain", "ok")
            }
            // The preview's window changed: `{"width": 760, "height": 390}`.
            ("POST", "/resize") => {
                let v = twila_vm::json::parse(&body);
                let get = |k: &str| match &v {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .and_then(|e| e.1.as_f64()),
                    _ => None,
                };
                if let (Some(w), Some(h)) = (get("width"), get("height")) {
                    self.h.resize(w as f32, h as f32);
                }
                reply(&mut stream, "200 OK", "text/plain", "ok")
            }
            // A gesture on a component: `{"id": 4, "kind": 4, "v": [6 numbers]}`
            // (kinds as `Gesture::from_host`).
            ("POST", "/gesture") => {
                let v = twila_vm::json::parse(&body);
                let get = |k: &str| match &v {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .map(|e| e.1.clone()),
                    _ => None,
                };
                let id = get("id").and_then(|v| v.as_int()).unwrap_or(-1) as u32;
                let kind = get("kind").and_then(|v| v.as_int()).unwrap_or(0) as u32;
                let mut nums = [0f32; 6];
                if let Some(Value::List(l)) = get("v") {
                    for (n, x) in nums.iter_mut().zip(l.iter()) {
                        *n = x.as_f64().unwrap_or(0.0) as f32;
                    }
                }
                let r = match twila_runtime::Gesture::from_host(kind, nums) {
                    Some(g) => self.h.rt.gesture(id, g),
                    None => Err(format!("no gesture {kind}")),
                };
                self.h.sync();
                match r {
                    Ok(()) => reply(&mut stream, "200 OK", "text/plain", "ok"),
                    Err(e) => reply(&mut stream, "400 Bad Request", "text/plain", &e),
                }
            }
            // List(refresh:) and swipe actions (ADR-018).
            ("POST", "/refresh" | "/more" | "/actions" | "/action") => {
                let v = twila_vm::json::parse(&body);
                let get = |k: &str| match &v {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .and_then(|e| e.1.as_int()),
                    _ => None,
                };
                let id = get("id").unwrap_or(-1) as u32;
                let index = get("index").unwrap_or(0).max(0) as usize;
                let r = match path.as_str() {
                    "/refresh" => self.h.rt.pull_refresh(id).map(|()| String::new()),
                    "/more" => self.h.rt.load_more(id).map(|()| String::new()),
                    "/actions" => self.h.rt.row_actions(id, index).map(|a| {
                        a.iter()
                            .map(|(l, s)| format!("{}\t{s}", l.replace(['\t', '\n'], " ")))
                            .collect::<Vec<_>>()
                            .join("\n")
                    }),
                    _ => {
                        let k = get("k").unwrap_or(0).max(0) as usize;
                        self.h.rt.row_action(id, index, k).map(|()| String::new())
                    }
                };
                self.h.sync();
                match r {
                    Ok(out) => reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &out),
                    Err(e) => reply(&mut stream, "400 Bad Request", "text/plain", &e),
                }
            }
            // A tab picked in the preview's bar: the driver sees that tab.
            ("POST", "/tab") => {
                let v = twila_vm::json::parse(&body);
                let get = |k: &str| match &v {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .and_then(|e| e.1.as_int()),
                    _ => None,
                };
                let id = get("id").unwrap_or(-1) as u32;
                let index = get("index").unwrap_or(0).max(0) as usize;
                // `Tabs(selection: $tab)` hears of it; with `stacks: true`
                // the tab's stack shows, and the tab showing tapped again
                // goes back to its first screen.
                if let Err(e) = self.h.tap_tab(id, index) {
                    self.h.rt.log.push(format!("event: {e}"));
                }
                reply(&mut stream, "200 OK", "text/plain", "ok");
            }
            ("POST", "/back") => {
                self.h.rt.back();
                self.h.sync();
                reply(&mut stream, "200 OK", "text/plain", "ok");
            }
            ("POST", "/drive") => {
                let args: Vec<String> = match twila_vm::json::parse(&body) {
                    Some(Value::List(items)) => items.iter().map(|v| v.to_string()).collect(),
                    _ => Vec::new(),
                };
                if self.device.is_some() && args.first().is_some_and(|a| a != "stop") {
                    self.forward(stream, body, &args);
                    return;
                }
                match self.drive(&args) {
                    Ok(out) => reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &out),
                    Err(e) => reply(
                        &mut stream,
                        "400 Bad Request",
                        "text/plain; charset=utf-8",
                        &e,
                    ),
                }
            }
            // Device dev hosts run the VM themselves: they fetch the source
            // and refetch it when the version changes.
            // Where the app runs, for `twila mcp`'s screenshots.
            ("GET", "/kind") => {
                let kind = self.kind();
                reply(&mut stream, "200 OK", "text/plain", kind);
            }
            // Whether this session's dev host is there yet, for `twila
            // test` on a phone: `waiting`, `connected`, or `stale` and what
            // to do about it.
            ("GET", "/host") => {
                let state = match (&self.stale_host, self.host_seen) {
                    (Some(msg), _) => format!("stale\n{msg}"),
                    (None, Some(_)) => "connected".to_string(),
                    (None, None) => "waiting".to_string(),
                };
                reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &state);
            }
            ("GET", "/version") => {
                let v = self.version.to_string();
                reply(&mut stream, "200 OK", "text/plain", &v);
            }
            ("GET", "/rewrites") => {
                let r: String = self
                    .rewrites
                    .iter()
                    .map(|(a, b)| {
                        let b = match &self.lan {
                            Some(ip) => b
                                .replace("//localhost:", &format!("//{ip}:"))
                                .replace("//127.0.0.1:", &format!("//{ip}:")),
                            None => b.clone(),
                        };
                        format!("{a} {b}\n")
                    })
                    .collect();
                reply(&mut stream, "200 OK", "text/plain", &r);
            }
            // What a `Map` draws with on Android (twila.toml `[maps] style`).
            ("GET", "/maps") => {
                let style = self.map_style();
                reply(&mut stream, "200 OK", "text/plain", &style);
            }
            ("GET", "/mocks") => {
                let m = self.mocks_json.clone();
                reply(&mut stream, "200 OK", "application/json", &m);
            }
            // A game's images and sounds: "name size" per line, then each.
            ("GET", "/assets") => {
                let list: String = self
                    .assets()
                    .iter()
                    .map(|(name, size)| format!("{name} {size}\n"))
                    .collect();
                reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &list);
            }
            ("GET", p) if p.starts_with("/asset/") => {
                let name = &unescape(&p["/asset/".len()..]);
                let known = self.assets().iter().any(|(n, _)| n == name);
                match self.asset_dir().join(name) {
                    f if known => match std::fs::read(&f) {
                        Ok(bytes) => {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                bytes.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&bytes);
                        }
                        Err(e) => reply(
                            &mut stream,
                            "500 Internal Server Error",
                            "text/plain",
                            &e.to_string(),
                        ),
                    },
                    _ => reply(&mut stream, "404 Not Found", "text/plain", "no such asset"),
                }
            }
            ("GET", p) if p == "/source" || p.starts_with("/source?") => match self.source() {
                Ok(src) => {
                    // Only device dev hosts fetch the source: one too old
                    // to say what it was built from is stale too.
                    self.host_built(query(p, "build"));
                    reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &src)
                }
                Err(e) => reply(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/plain",
                    &e.to_string(),
                ),
            },
            // The phone's dev host asks for driver commands and answers them.
            ("GET", p) if p.starts_with("/drive-next") => {
                let param = |k: &str| query(p, k);
                let old_code = param("v")
                    .and_then(|v| v.parse::<u64>().ok())
                    .is_some_and(|v| v < self.first_version);
                let other_host = self
                    .host_id
                    .as_deref()
                    .is_some_and(|id| param("id") != Some(id));
                if old_code || other_host {
                    reply(
                        &mut stream,
                        "409 Conflict",
                        "text/plain",
                        "this session drives another device",
                    );
                    return;
                }
                if param("host") != self.device {
                    reply(
                        &mut stream,
                        "404 Not Found",
                        "text/plain",
                        "not this device",
                    );
                    return;
                }
                self.host_built(param("build"));
                self.host_seen = Some(Instant::now());
                if let Some((old, _)) = self.drive_poll.take() {
                    answer(old, "200 OK", "");
                }
                self.drive_poll = Some((stream, Instant::now()));
                self.send_drive();
            }
            ("POST", "/drive-result") => {
                self.host_seen = Some(Instant::now());
                if let Some((client, _)) = self.drive_client.take() {
                    match body.split_once('\n') {
                        Some(("ok", text)) => answer(client, "200 OK", text),
                        Some((_, text)) => answer(client, "400 Bad Request", text),
                        None => answer(client, "400 Bad Request", &body),
                    }
                }
                reply(&mut stream, "200 OK", "text/plain", "ok");
            }
            ("GET", "/favicon.ico") => reply(&mut stream, "204 No Content", "text/plain", ""),
            _ => reply(&mut stream, "404 Not Found", "text/plain", "not found"),
        }
    }

    /// The dev host said what it was built from (`build=` on `/source`
    /// and `/drive-next`; none from a host older than that). One built from
    /// other sources than this `twila` runs code its own way: blank lists,
    /// crashes, old bugs. Say so once, and refuse to drive it.
    fn host_built(&mut self, build: Option<&str>) {
        let Some(platform) = self.device else { return };
        let Some(msg) = stale_host(platform, build, self.lan.is_some()) else {
            self.stale_host = None;
            return;
        };
        if self.stale_host.is_none() && self.warn_stale {
            eprintln!("\nwarning: {msg}\n");
        }
        self.stale_host = Some(msg);
    }

    /// Send a driver command to the phone; `client` gets its answer.
    fn forward(&mut self, client: TcpStream, body: String, args: &[String]) {
        if let Some(msg) = &self.stale_host {
            answer(client, "409 Conflict", msg);
            return;
        }
        if self.drive_client.is_some() {
            answer(
                client,
                "409 Conflict",
                "another `twila drive` command is still running on the device",
            );
            return;
        }
        // `wait` takes as long as it was given, on the phone's own clock.
        let secs = match args {
            [w, _, s, ..] if w == "wait" => s.trim_end_matches('s').parse().unwrap_or(5.0),
            [w, ..] if w == "wait" => 5.0,
            _ => 0.0,
        };
        let deadline = Instant::now() + Duration::from_secs_f64(secs + 15.0);
        self.drive_client = Some((client, deadline));
        self.drive_cmd = Some((body, Instant::now()));
        self.send_drive();
    }

    /// Give the waiting phone the queued command.
    fn send_drive(&mut self) {
        if self.drive_cmd.is_some()
            && let Some((poll, _)) = self.drive_poll.take()
            && let Some((cmd, _)) = self.drive_cmd.take()
        {
            answer(poll, "200 OK", &cmd);
        }
    }

    /// Answer a `twila drive` the phone isn't answering, and let the
    /// phone's held poll go before its own timeout.
    fn expire_drive(&mut self) {
        let now = Instant::now();
        // A host that hasn't connected yet may be starting cold (an
        // emulator just booted, a first launch): it gets longer. One that
        // was connected asks again at once after each answer, so a long
        // silence since means it's gone.
        let unsent = self
            .drive_cmd
            .as_ref()
            .is_some_and(|(_, at)| match self.host_seen {
                None => now - *at > HOST_CONNECT,
                Some(seen) => now - (*at).max(seen) > HOST_SILENT,
            });
        let late = self.drive_client.as_ref().is_some_and(|(_, d)| now > *d);
        if (unsent || late)
            && let Some((client, _)) = self.drive_client.take()
        {
            let msg = match (unsent, self.device, &self.lan) {
                (true, Some("ios"), Some(_)) => {
                    "the iPhone isn't connected: open Twila Dev on it, keep it on this Mac's Wi-Fi, and allow it in Settings > Privacy & Security > Local Network"
                }
                (true, Some("ios"), None) => {
                    "the simulator isn't connected: open Twila Dev in it (`twila dev --ios` starts it)"
                }
                (true, Some("mac"), _) => {
                    "the window isn't connected: is Twila Dev still open? (`twila dev --mac` opens it)"
                }
                (true, ..) => {
                    "the phone isn't connected: open the Twila dev host on it (`twila dev --android` starts it) and keep USB plugged in"
                }
                _ => "the phone didn't answer in time: is the app still open on it?",
            };
            self.drive_cmd = None;
            answer(client, "504 Gateway Timeout", msg);
        }
        if self
            .drive_poll
            .as_ref()
            .is_some_and(|(_, at)| now - *at > POLL_HOLD)
            && let Some((poll, _)) = self.drive_poll.take()
        {
            answer(poll, "200 OK", "");
        }
    }

    /// One `twila drive` command.
    pub fn drive(&mut self, args: &[String]) -> Result<String, String> {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Some(e) = &self.error
            && !matches!(a.as_slice(), ["stop"] | ["logs"])
        {
            return Err(format!("the app doesn't build:\n{e}"));
        }
        match a.as_slice() {
            ["tree"] => Ok(self.h.dump()),
            ["tree", "--frames"] => Ok(self.h.dump_frames()),
            // What a test's `tap` finds: a button, a row, a checkbox, a tab.
            ["tap", q] => {
                use twila_runtime::headless::Tap;
                let target = self.h.screen().tap_target(q)?;
                let what = match target {
                    Tap::Tap(id) | Tap::Flip(id, _) => self.h.describe(id),
                    Tap::Tab(..) => format!("the tab \"{q}\""),
                    Tap::Link(ref url) => return self.h.tap(q).map(|()| format!("opened {url}\n")),
                    Tap::Pin(..) => format!("the pin \"{q}\""),
                    Tap::Pick(..) => format!("\"{q}\" on the chart"),
                    Tap::Open(_, ref url) => format!("the link {url}"),
                };
                self.h.tap(q)?;
                // The tab bar is the preview's own: it shows the tab too.
                if let Tap::Tab(id, i) = target {
                    let op = twila_ui_proto::Op::Set {
                        id,
                        name: twila_runtime::headless::SHOWN_TAB.into(),
                        value: Prop::Num(i as f64),
                    };
                    self.broadcast(&format!("{{\"ops\":{}}}", ops_json(&[op])));
                }
                Ok(format!("tapped {what}\n"))
            }
            ["type", q, text] => {
                let id = self.h.find(q, "change")?;
                let what = self.h.describe(id);
                self.h.set(q, Prop::Str(text.to_string()))?;
                Ok(format!("typed into {what}\n"))
            }
            ["back"] => self.h.back().map(|()| "went back\n".into()),
            ["refresh"] => self.h.refresh().map(|()| "refreshed\n".into()),
            ["scrollToEnd"] => self
                .h
                .scroll_to_end()
                .map(|()| "scrolled to the end\n".into()),
            ["scrollTo", row] => row
                .parse::<i64>()
                .map_err(|_| format!("\"{row}\" isn't an item's number"))
                .and_then(|i| self.h.scroll_to(i))
                .map(|()| format!("scrolled to {row}\n")),
            ["swipe", q, dir @ ("left" | "right" | "up" | "down")]
                if self.h.screen().gesture_target(q, "swipe").is_ok() =>
            {
                self.h
                    .gesture(q, "swipe", &[dir])
                    .map(|()| format!("swiped \"{q}\" {dir}\n"))
            }
            ["swipe", row, action] => self
                .h
                .swipe(row, action)
                .map(|()| format!("swiped \"{row}\": {action}\n")),
            ["menu", q, action] => self
                .h
                .menu(q, action)
                .map(|()| format!("chose \"{action}\" in the menu of \"{q}\"\n")),
            [
                verb @ ("longPress" | "doubleTap" | "drag" | "pinch" | "rotate"),
                q,
                rest @ ..,
            ] => self
                .h
                .gesture(q, verb, rest)
                .map(|()| format!("{verb} \"{q}\"\n")),
            ["dismiss"] => self.h.dismiss().map(|()| "dismissed\n".into()),
            ["open", url] => self.h.open(url).map(|()| format!("opened {url}\n")),
            // What the app handed to the phone, and a permission's status
            // as if the person had answered (ADR-025).
            ["handedOff"] => Ok(self.h.rt.handed_off_lines()),
            // A widget's words as the app last drew it (`small` unless
            // asked), and the Live Activities showing (ADR-045).
            ["widget", name, rest @ ..] => {
                self.h.pass(0.0);
                let size = rest.first().map_or("small", |s| s.trim_start_matches('.'));
                Ok(format!("{}\n", self.h.rt.widget_words(name, size)))
            }
            ["liveActivities"] => {
                self.h.pass(0.0);
                Ok(self
                    .h
                    .rt
                    .live_activities()
                    .iter()
                    .map(|s| format!("{s}\n"))
                    .collect())
            }
            // How sign-ins with a provider turn out, without a browser:
            // `willSignIn google pass ama@example.com` (ADR-033).
            ["willSignIn", provider, rest @ ..] => {
                let at = |i: usize| rest.get(i).copied().unwrap_or("");
                self.h.rt.will_sign_in(provider, at(0), at(1), at(2))?;
                self.h.pass(0.0);
                Ok(format!("willSignIn {provider}\n"))
            }
            // How payment sheets and checkout pages turn out, without a
            // wallet or a browser: `willPay pass tok_1`, `willCheckout
            // shop://payment/success` (ADR-043).
            ["willPay", outcome, rest @ ..] => {
                self.h
                    .rt
                    .will_pay(outcome, rest.first().copied().unwrap_or(""))?;
                self.h.pass(0.0);
                Ok(format!("willPay {outcome}\n"))
            }
            ["willCheckout", rest @ ..] => {
                let to = rest.first().map(|s| s.to_string());
                let said = format!(
                    "checkout comes back to {}\n",
                    to.as_deref().unwrap_or("nothing")
                );
                self.h.rt.will_checkout(to)?;
                Ok(said)
            }
            // A push message as the phone gives it, with the app open or
            // tapped by the person; a background refresh run to the end
            // (ADR-034).
            ["push", how @ ("open" | "tap"), json] => {
                let m = twila_runtime::Push::parse(json)?;
                self.h.rt.push(&m, *how == "tap")?;
                self.h.pass(0.0);
                Ok(format!("pushed \"{}\"\n", m.title))
            }
            // The phone crossed a watched region (ADR-037).
            ["region", how @ ("enter" | "leave"), id] => {
                self.h.rt.cross(id, *how == "enter")?;
                self.h.pass(0.0);
                Ok(format!("{how} {id}\n"))
            }
            ["backgroundRefresh"] => {
                self.h.rt.background_refresh();
                let mut waited = 0.0;
                while self.h.rt.refreshing() && waited < twila_runtime::testing::REFRESH_TIME {
                    self.h.pass(0.05);
                    waited += 0.05;
                }
                self.h.pass(0.0);
                if self.h.rt.refreshing() {
                    return Err("`on backgroundRefresh` didn't finish within 30 s".into());
                }
                Ok("refreshed\n".into())
            }
            ["refreshing"] => Ok(if self.h.rt.refreshing() {
                "yes\n"
            } else {
                "no\n"
            }
            .into()),
            // What the app gave `track(...)`, and flags as if its server
            // had set them (ADR-030): `name=on` or `name=off` each.
            ["tracked"] => Ok(self
                .h
                .rt
                .tracked()
                .iter()
                .map(|s| format!("{s}\n"))
                .collect()),
            ["flags", values @ ..] if !values.is_empty() => {
                let mut set = Vec::new();
                for v in values {
                    match v.rsplit_once('=') {
                        Some((k, on @ ("on" | "off"))) if !k.is_empty() => {
                            set.push((k.to_string(), on == "on"));
                        }
                        _ => return Err(format!("`{v}` isn't `name=on` or `name=off`")),
                    }
                }
                self.h.rt.set_flags(&set);
                self.h.pass(0.0);
                Ok(format!("flags {}\n", set.len()))
            }
            ["permission", kind, status] => {
                self.h.rt.set_permission(kind, status)?;
                self.h.pass(0.0);
                Ok(format!("{kind} is {status}\n"))
            }
            // The store, as a test's `app.products`, `willBuy` and
            // `completePurchase` set it, and the contact picker's next
            // pick (ADR-036).
            ["products", ids @ ..] => {
                self.h
                    .rt
                    .set_products(ids.iter().map(|s| s.to_string()).collect());
                Ok(format!("the store sells {}\n", ids.join(", ")))
            }
            ["willBuy", outcome] => {
                self.h.rt.set_will_buy(outcome)?;
                Ok(format!("buying is {outcome}\n"))
            }
            ["completePurchase", product] => {
                self.h.rt.complete_purchase(product)?;
                self.h.pass(0.0);
                Ok(format!("bought {product}\n"))
            }
            words @ ["addEvent" | "setPlace", ..] => self.h.rt.stand_in_word(words),
            ["willPickContact", name, phone] => {
                self.h.rt.set_will_pick(name, phone);
                Ok(format!("picks {name}\n"))
            }
            // Bluetooth devices nearby, their values, the radio (ADR-056).
            words @ [
                "willFind" | "setCharacteristic" | "setBluetooth" | "loseDevice",
                ..,
            ] => {
                let r = twila_runtime::bluetooth::drive(&mut self.h.rt, words)
                    .unwrap_or_else(|| Err(format!("`{}` needs its arguments", words[0])))?;
                self.h.pass(0.0);
                Ok(r)
            }
            // How eSIM installs turn out, and the phone arriving somewhere
            // (ADR-044): `visit Lisbon Portugal PT`; `""` for no city.
            ["willInstallESim", outcome] => {
                self.h.rt.will_install_esim(outcome)?;
                self.h.pass(0.0);
                Ok(format!("eSIM installs are {outcome}\n"))
            }
            ["visit", city, country, code @ ..] => {
                let city = city.trim_matches('"');
                self.h
                    .rt
                    .visit(city, country, code.first().copied().unwrap_or(""));
                self.h.pass(0.0);
                Ok(format!("at {city}, {country}\n"))
            }
            // The phone stops where it is, for so many minutes, and leaves
            // (ADR-059).
            ["stopHere", minutes @ ..] => {
                let m = minutes.first().and_then(|m| m.parse().ok()).unwrap_or(10.0);
                self.h.rt.stop_here(m);
                self.h.pass(0.0);
                Ok(format!("here for {m} min\n"))
            }
            ["leaveHere"] => {
                self.h.rt.leave_here();
                self.h.pass(0.0);
                Ok("left\n".into())
            }
            // Where the phone is, what pickers give, what the scanner reads
            // (ADR-032). The web preview sends the browser's location here.
            ["location", lat, lng, rest @ ..] => {
                let (a, b, c) = twila_runtime::standin::place(lat, lng, rest)?;
                self.h.rt.set_location(a, b, c);
                self.h.pass(0.0);
                Ok(format!("at {a}, {b}\n"))
            }
            ["pick", files @ ..] => {
                self.h
                    .rt
                    .will_pick(files.iter().map(|f| f.to_string()).collect());
                Ok(format!("picks {}\n", files.len()))
            }
            ["scan", code @ ..] => {
                let code = code.first().map(|c| c.to_string());
                let said = format!("scans {}\n", code.as_deref().unwrap_or("nothing"));
                self.h.rt.will_scan(code);
                Ok(said)
            }
            ["wait", text] => self.wait(text, 5.0),
            ["wait", text, secs] => {
                let s: f64 = secs
                    .trim_end_matches('s')
                    .parse()
                    .map_err(|_| format!("`{secs}` isn't a number of seconds"))?;
                self.wait(text, s)
            }
            ["state"] => Ok(twila_runtime::headless::state(&mut self.h.rt)),
            // Requests get no answer, as with no connection, until `off`.
            ["offline", on @ ("on" | "off")] => {
                self.h.rt.set_offline(*on == "on");
                self.h.sync();
                Ok(format!("offline {on}\n"))
            }
            // Move the clock on, as if this long went by (a test's `wait`).
            ["pass", secs] => {
                let s: f64 = secs
                    .trim_end_matches('s')
                    .parse()
                    .ok()
                    .filter(|s: &f64| *s >= 0.0)
                    .ok_or_else(|| format!("`{secs}` isn't a number of seconds"))?;
                self.h.rt.skip(s);
                self.h.pass(s);
                Ok(format!("passed {s} s\n"))
            }
            // The server sends a message on an open socket or event stream.
            ["receive", from, text, event @ ..] => {
                let event = event.first().copied().unwrap_or("message");
                self.h.rt.receive(text, from, event)?;
                self.h.sync();
                Ok(format!("{from} sent {text}\n"))
            }
            // Show the app in another language, as if the phone's changed.
            ["locale"] => Ok(format!(
                "{}{}\n",
                self.h.rt.locale().code,
                if self.h.layout.rtl() {
                    " (right to left)"
                } else {
                    ""
                }
            )),
            ["locale", code] => {
                self.h.rt.set_locale(code);
                self.h.sync();
                Ok(format!("now in {}\n", self.h.rt.locale().code))
            }
            ["logs"] => {
                let lines = &self.h.rt.log[self.log_seen.min(self.h.rt.log.len())..];
                let out: String = lines.iter().map(|l| format!("{l}\n")).collect();
                self.log_seen = self.h.rt.log.len();
                Ok(out)
            }
            ["stop"] => {
                self.stop = true;
                Ok("stopped\n".into())
            }
            [] => Err("no command".into()),
            [cmd, ..] => Err(crate::run::drive_misuse(cmd)),
        }
    }

    fn wait(&mut self, text: &str, secs: f64) -> Result<String, String> {
        if self.h.wait_for(text, secs) {
            Ok(format!("saw \"{text}\"\n"))
        } else {
            Err(format!(
                "\"{text}\" didn't show within {secs} s. The screen shows:\n{}",
                self.h.dump()
            ))
        }
    }
}

impl Session {
    /// Where the app runs: `android`, `ios` (the simulator), `iphone`,
    /// `web` (the browser preview) or `headless`.
    fn kind(&self) -> &'static str {
        match self.device {
            Some("ios") if self.lan.is_some() => "iphone",
            Some(d) => d,
            None if self.web => "web",
            None => "headless",
        }
    }

    /// twila.toml `[maps] style`, or OpenFreeMap's.
    fn map_style(&self) -> String {
        crate::config::load(&self.path)
            .map(|c| c.map_style().to_string())
            .unwrap_or_else(|_| crate::config::DEFAULT_MAP_STYLE.to_string())
    }

    fn asset_dir(&self) -> PathBuf {
        twila_types::project_dir(&self.path).join("assets")
    }

    /// The files in the app's `assets` folder (not in subfolders), by name.
    fn assets(&self) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = std::fs::read_dir(self.asset_dir())
            .map(|d| {
                d.flatten()
                    .filter_map(|e| {
                        let m = e.metadata().ok()?;
                        let name = e.file_name().into_string().ok()?;
                        (m.is_file()
                            && !name.starts_with('.')
                            && !name.contains(char::is_whitespace))
                        .then_some((name, m.len()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }
}

/// Answer a held request and close it.
fn answer(mut stream: TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

/// A random token, as hex: 128 bits from the system's random source.
fn random_token() -> String {
    use std::io::Read;
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        // No random source: a phone on the network can't connect at all.
        return String::new();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One request to the dev server, before it's answered: who may ask.
struct Ask<'a> {
    method: &'a str,
    path: &'a str,
    headers: &'a [(String, String)],
    /// From this computer.
    local: bool,
    /// The server's own port.
    port: u16,
}

impl Ask<'_> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The path to serve, or why not (ADR-049). The server reads the app
    /// with its secrets and drives it, so:
    ///
    /// - **A phone on the network** gives the session's token first in
    ///   the path (`/t/<token>/source`); nothing else from off this
    ///   computer is answered.
    /// - **A web page** can't reach it: the `Host` must be this
    ///   computer's own name (no DNS rebinding), a request a page makes
    ///   from another origin is refused (`Origin`), and so is a
    ///   cross-site one (`Sec-Fetch-Site`) but for opening the preview
    ///   and a sign-in coming back.
    fn allowed(&self, token: &str, lan: Option<&str>) -> Result<String, &'static str> {
        let path = if self.local {
            self.path.to_string()
        } else {
            let rest = self
                .path
                .strip_prefix("/t/")
                .and_then(|p| p.strip_prefix(token))
                .filter(|_| !token.is_empty())
                .ok_or("this dev server answers this computer and the phone it started")?;
            if !(rest.is_empty() || rest.starts_with('/') || rest.starts_with('?')) {
                return Err("this dev server answers this computer and the phone it started");
            }
            if rest.is_empty() {
                "/".into()
            } else {
                rest.to_string()
            }
        };
        let ours = |host: &str| {
            let host = host.trim().to_ascii_lowercase();
            let name = match host.strip_prefix('[') {
                Some(v6) => v6.split(']').next().unwrap_or("").to_string(),
                None => host
                    .rsplit_once(':')
                    .map_or(host.clone(), |(h, _)| h.to_string()),
            };
            matches!(name.as_str(), "localhost" | "127.0.0.1" | "::1")
                || lan.is_some_and(|ip| name == ip)
        };
        if let Some(host) = self.header("host")
            && !ours(host)
        {
            return Err("this dev server only answers to localhost");
        }
        if let Some(origin) = self.header("origin") {
            let same = origin
                .strip_prefix("http://")
                .is_some_and(|h| ours(h) && h.ends_with(&format!(":{}", self.port)));
            if !same {
                return Err("pages from other sites can't use this dev server");
            }
        }
        let navigation = self.method == "GET"
            && (path == "/"
                || path == "/auth"
                || path.starts_with("/auth?")
                || path == "/favicon.ico");
        if matches!(
            self.header("sec-fetch-site"),
            Some("cross-site" | "same-site")
        ) && !navigation
        {
            return Err("pages from other sites can't use this dev server");
        }
        Ok(path)
    }
}

/// Method, path, headers and body of one HTTP request.
#[allow(clippy::type_complexity)]
fn read_request(
    stream: &mut TcpStream,
) -> Option<(String, String, Vec<(String, String)>, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let len: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0)
        // A file the browser gave can be large (a video): 64 MiB at most.
        .min(64 << 20);
    let mut body = buf[head_end..].to_vec();
    while body.len() < len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    Some((method, path, headers, body))
}

/// The type a browser needs to show a file.
fn content_type(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("m4a") => "audio/mp4",
        Some("mp3") => "audio/mpeg",
        Some("pdf") => "application/pdf",
        Some("txt" | "csv") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Ops as JSON for the web preview.
pub fn ops_json(ops: &[Op]) -> String {
    let prop = |p: &Prop| match p {
        Prop::Str(s) => quote(s),
        Prop::Num(n) => {
            if n.is_finite() {
                format!("{n}")
            } else {
                "0".into()
            }
        }
        Prop::Bool(b) => b.to_string(),
        Prop::Color(c) => format!("{{\"color\":{}}}", quote(c)),
        Prop::Token(t) => format!("{{\"token\":{}}}", quote(t)),
        Prop::Point(x, y) => format!("{{\"point\":[{x},{y}]}}"),
    };
    let parts: Vec<String> = ops
        .iter()
        .map(|op| match op {
            Op::Create { id, kind } => {
                format!("{{\"op\":\"create\",\"id\":{id},\"kind\":{}}}", quote(kind))
            }
            Op::Set { id, name, value } => format!(
                "{{\"op\":\"set\",\"id\":{id},\"name\":{},\"value\":{}}}",
                quote(name),
                prop(value)
            ),
            Op::Unset { id, name } => {
                format!("{{\"op\":\"unset\",\"id\":{id},\"name\":{}}}", quote(name))
            }
            Op::Insert {
                parent,
                index,
                child,
            } => format!(
                "{{\"op\":\"insert\",\"parent\":{parent},\"index\":{index},\"child\":{child}}}"
            ),
            Op::Remove { parent, child } => {
                format!("{{\"op\":\"remove\",\"parent\":{parent},\"child\":{child}}}")
            }
            Op::Move {
                parent,
                child,
                index,
            } => format!(
                "{{\"op\":\"move\",\"parent\":{parent},\"child\":{child},\"index\":{index}}}"
            ),
            Op::Root { id } => format!("{{\"op\":\"root\",\"id\":{id}}}"),
            // The browser lays out with CSS.
            Op::Frame { .. } => String::new(),
            Op::Animate { curve, duration } => format!(
                "{{\"op\":\"animate\",\"curve\":{},\"duration\":{duration}}}",
                quote(curve)
            ),
        })
        .filter(|s: &String| !s.is_empty())
        .collect();
    format!("[{}]", parts.join(","))
}

/// Send one driver command to a running session; gives (ok, text).
pub fn request(port: u16, args: &[&str]) -> Result<(bool, String), String> {
    let body = format!(
        "[{}]",
        args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(",")
    );
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|_| {
        "no app is running: start one with `twila drive launch` in the project folder".to_string()
    })?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(120)));
    let req = format!(
        "POST /drive HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let ok = head.starts_with("HTTP/1.1 200");
    Ok((ok, body.to_string()))
}

/// What a running session answers to `GET path` (`/kind`).
pub fn get(port: u16, path: &str) -> Result<String, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|_| {
        "no app is running: start one with `twila drive launch` in the project folder".to_string()
    })?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out).to_string();
    match text.split_once("\r\n\r\n") {
        Some((head, body)) if head.starts_with("HTTP/1.1 200") => Ok(body.to_string()),
        _ => Err(format!("the session didn't answer `{path}`")),
    }
}

/// A URL path segment with its `%XX` escapes decoded (`ship%20big.png`).
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (
                b.get(i + 1).copied().and_then(hex),
                b.get(i + 2).copied().and_then(hex),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod unescape_tests {
    #[test]
    fn only_this_computer_and_its_phone_are_answered() {
        let h = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let ask = |method: &'static str,
                   path: &'static str,
                   headers: &[(String, String)],
                   local: bool| {
            super::Ask {
                method,
                path,
                headers,
                local,
                port: 7700,
            }
            .allowed("abc123", Some("192.168.1.20"))
            .map_err(|_| ())
        };
        // The preview in a browser on this Mac, and `twila drive`.
        let page = h(&[
            ("Host", "localhost:7700"),
            ("Origin", "http://localhost:7700"),
            ("Sec-Fetch-Site", "same-origin"),
        ]);
        assert_eq!(ask("POST", "/tap", &page, true), Ok("/tap".into()));
        assert_eq!(
            ask("GET", "/source", &h(&[("Host", "127.0.0.1:7700")]), true),
            Ok("/source".into())
        );
        // DNS rebinding: a page's own name for this computer.
        assert!(ask("GET", "/source", &h(&[("Host", "evil.example:7700")]), true).is_err());
        // Another site's page posting here.
        let evil = h(&[
            ("Host", "localhost:7700"),
            ("Origin", "https://evil.example"),
            ("Sec-Fetch-Site", "cross-site"),
        ]);
        assert!(ask("POST", "/drive", &evil, true).is_err());
        assert!(
            ask(
                "POST",
                "/drive",
                &h(&[
                    ("Host", "localhost:7700"),
                    ("Origin", "http://localhost:3000")
                ]),
                true
            )
            .is_err()
        );
        assert!(
            ask(
                "GET",
                "/drive-next?host=ios",
                &h(&[("Host", "localhost:7700"), ("Sec-Fetch-Site", "same-site")]),
                true
            )
            .is_err()
        );
        // A sign-in coming back from the provider is a cross-site navigation.
        let back = h(&[("Host", "localhost:7700"), ("Sec-Fetch-Site", "cross-site")]);
        assert_eq!(
            ask("GET", "/auth?code=1", &back, true),
            Ok("/auth?code=1".into())
        );
        // The iPhone on the Wi-Fi, with the token; anyone else there, without.
        let phone = h(&[("Host", "192.168.1.20:7700")]);
        assert_eq!(
            ask("GET", "/t/abc123/source?build=x", &phone, false),
            Ok("/source?build=x".into())
        );
        assert!(ask("GET", "/source", &phone, false).is_err());
        assert!(ask("GET", "/t/abc12/source", &phone, false).is_err());
        assert!(ask("GET", "/t/abc1234/source", &phone, false).is_err());
        let no_token = super::Ask {
            method: "GET",
            path: "/t//source",
            headers: &phone,
            local: false,
            port: 7700,
        };
        assert!(no_token.allowed("", None).is_err());
    }

    #[test]
    fn decodes_escapes() {
        assert_eq!(super::unescape("ship%20big.png"), "ship big.png");
        assert_eq!(super::unescape("a%2"), "a%2");
        assert_eq!(super::unescape("plain.png"), "plain.png");
    }

    #[test]
    fn reads_query_values() {
        let p = "/drive-next?host=ios&v=3&build=ab12";
        assert_eq!(super::query(p, "v"), Some("3"));
        assert_eq!(super::query(p, "build"), Some("ab12"));
        assert_eq!(super::query(p, "id"), None);
        assert_eq!(super::query("/source", "build"), None);
    }

    #[test]
    fn a_host_from_other_sources_is_stale() {
        for platform in ["ios", "android"] {
            let want = super::host_stamp(platform);
            assert_eq!(want.len(), 16);
            assert_eq!(super::stale_host(platform, Some(want), false), None);
            let old = super::stale_host(platform, Some("0000000000000000"), false).unwrap();
            assert!(
                old.contains("other Twila sources") && old.contains("build.sh"),
                "{old}"
            );
            let unstamped = super::stale_host(platform, None, false).unwrap();
            assert!(unstamped.contains("older than this `twila`"), "{unstamped}");
        }
        let phone = super::stale_host("ios", None, true).unwrap();
        assert!(
            phone.contains("--device") && phone.contains("iPhone"),
            "{phone}"
        );
    }

    #[test]
    fn an_installed_twila_offers_its_prebuilt_dev_host() {
        let root = std::path::Path::new("/opt/twila/share/twila");
        let app = root.join("devhost/TwilaDev.app");
        let apk = root.join("devhost/twila-devhost.apk");
        let (_, fix) = super::rebuild_hint("ios", false, root, Some(&app));
        assert_eq!(
            fix,
            format!("xcrun simctl install booted {}", app.display())
        );
        let (_, fix) = super::rebuild_hint("android", false, root, Some(&apk));
        assert_eq!(fix, format!("adb install -r {}", apk.display()));
        // No prebuilt one (a checkout), or an iPhone: build from source.
        let (_, fix) = super::rebuild_hint("ios", false, root, None);
        assert!(
            fix.ends_with("/opt/twila/share/twila/hosts/ios/devhost/build.sh"),
            "{fix}"
        );
        let (place, fix) = super::rebuild_hint("ios", true, root, Some(&app));
        assert_eq!(place, "on the iPhone");
        assert!(fix.ends_with("build.sh --device"), "{fix}");
    }
}

#[cfg(test)]
mod drive_tests {
    use super::Session;

    fn drive(s: &mut Session, line: &str) -> Result<String, String> {
        let args: Vec<String> = line.split(' ').map(String::from).collect();
        s.drive(&args)
    }

    #[test]
    fn drive_sets_flags_and_reads_tracked() {
        let dir = std::env::temp_dir().join(format!("twila-drive-flags-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.twl");
        std::fs::write(
            &app,
            "use flags\n\napp Flagged {\n  on appear {\n    track(\"opened\")\n  }\n\n  view {\n    Screen(title: \"Home\") {\n      if flags.enabled(\"beta\") {\n        Text(\"Beta on\")\n      } else {\n        Text(\"Beta off\")\n      }\n    }\n  }\n}\n",
        )
        .unwrap();
        let mut s = Session::start(app, Vec::new(), "[]".into(), Vec::new()).unwrap();
        assert_eq!(drive(&mut s, "tracked").unwrap(), "opened\n");
        assert!(s.h.dump().contains("Beta off"));
        assert_eq!(drive(&mut s, "flags beta=on").unwrap(), "flags 1\n");
        assert!(s.h.dump().contains("Beta on"), "{}", s.h.dump());
        assert!(drive(&mut s, "flags beta=yes").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sign_in_opens_a_popup_or_answers_as_driven() {
        let dir = std::env::temp_dir().join(format!("twila-drive-auth-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.twl");
        std::fs::write(
            dir.join("twila.toml"),
            "[auth.google]\nclient = \"1-a.apps.googleusercontent.com\"\n",
        )
        .unwrap();
        std::fs::write(
            &app,
            "app A {\n  state who = \"nobody\"\n\n  view {\n    Text(who)\n    Button(\"Google\") {\n      let c = await Auth.signIn(\"google\") catch {\n        return\n      }\n      who = c?.email ?? \"cancelled\"\n    }\n  }\n}\n",
        )
        .unwrap();
        let mut s = Session::start(app, Vec::new(), "[]".into(), Vec::new()).unwrap();
        s.h.rt.auth.web_redirect = Some("http://localhost:7700/auth".into());
        // The preview: the page opens in a popup, which is closed.
        drive(&mut s, "tap Google").unwrap();
        let asked = s.asks.borrow().sign_ins.clone();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].1.starts_with("https://accounts.google.com/"),
            "{asked:?}"
        );
        s.push_ops();
        let id = s.signing_in.take().unwrap();
        s.h.rt.native_reply(id, "null");
        s.h.pass(0.1);
        assert!(s.h.dump().contains("cancelled"), "{}", s.h.dump());
        // Driven: no popup.
        assert_eq!(
            drive(&mut s, "willSignIn google pass kofi@example.com").unwrap(),
            "willSignIn google\n"
        );
        drive(&mut s, "tap Google").unwrap();
        s.h.pass(0.1);
        assert!(s.h.dump().contains("kofi@example.com"), "{}", s.h.dump());
        assert!(drive(&mut s, "willSignIn google maybe").is_err());
        assert!(drive(&mut s, "willSignIn okta").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drive_pushes_and_refreshes() {
        let dir = std::env::temp_dir().join(format!("twila-drive-push-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.twl");
        std::fs::write(
            &app,
            "use time\n\napp Alerts {\n  state said = \"nothing\"\n  state runs = 0\n\n  on push(m) { said = m.title }\n  on open(link) { said = \"opened {link.path}\" }\n  on backgroundRefresh {\n    await time.sleep(2)\n    runs += 1\n  }\n\n  view {\n    Screen(title: \"Home\") {\n      Text(\"said {said}, {runs} runs\")\n    }\n  }\n}\n",
        )
        .unwrap();
        let mut s = Session::start(app, Vec::new(), "[]".into(), Vec::new()).unwrap();
        let push = |how: &str, json: &str| vec!["push".to_string(), how.into(), json.into()];
        s.drive(&push("open", r#"{"title":"Money in"}"#)).unwrap();
        assert!(s.h.dump().contains("said Money in"), "{}", s.h.dump());
        s.drive(&push(
            "tap",
            r#"{"title":"Money in","data":{"link":"demo://receipt/7"}}"#,
        ))
        .unwrap();
        assert!(
            s.h.dump().contains("said opened receipt/7"),
            "{}",
            s.h.dump()
        );
        assert!(s.drive(&push("open", "[]")).is_err());
        assert_eq!(drive(&mut s, "backgroundRefresh").unwrap(), "refreshed\n");
        assert!(s.h.dump().contains("1 runs"), "{}", s.h.dump());
        assert_eq!(drive(&mut s, "refreshing").unwrap(), "no\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drive_plays_the_store_and_the_contact_picker() {
        let dir = std::env::temp_dir().join(format!("twila-drive-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.twl");
        std::fs::write(
            &app,
            "app Shop {\n  state said = \"\"\n\n  on purchase(t) {\n    said = \"Later {t.product}\"\n  }\n\n  view {\n    Screen(title: \"Shop\") {\n      Text(said)\n    }\n  }\n}\n",
        )
        .unwrap();
        let mut s = Session::start(app, Vec::new(), "[]".into(), Vec::new()).unwrap();
        assert_eq!(
            drive(&mut s, "willBuy pending").unwrap(),
            "buying is pending\n"
        );
        assert!(drive(&mut s, "willBuy maybe").is_err());
        assert_eq!(
            drive(&mut s, "products gold silver").unwrap(),
            "the store sells gold, silver\n"
        );
        assert_eq!(
            drive(&mut s, "completePurchase gold").unwrap(),
            "bought gold\n"
        );
        assert!(s.h.dump().contains("Later gold"), "{}", s.h.dump());
        assert_eq!(drive(&mut s, "handedOff").unwrap(), "bought gold\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod web_page_tests {
    const PAGE: &str = include_str!("web.html");

    fn rule(selector: &str) -> &'static str {
        let at = PAGE
            .find(&format!("  {selector} {{"))
            .unwrap_or_else(|| panic!("no CSS rule {selector}"));
        let body = &PAGE[at..];
        &body[..body.find('}').unwrap()]
    }

    #[test]
    fn an_image_drops_its_surface_once_loaded() {
        // As on iOS and Android: the surface only while loading or failed.
        assert!(!rule(".k-Image").contains("background"));
        assert!(rule(".k-Image.loading, .k-Image.failed").contains("var(--surface)"));
    }

    #[test]
    fn a_sized_web_view_keeps_its_size() {
        assert!(rule(".k-WebView").contains("flex: 1"));
        assert!(rule(".k-WebView.sized").contains("flex: none"));
        assert!(PAGE.contains("case \"height\": s.height = px(v); sized(n);"));
        assert!(PAGE.contains("String(v) : \"\"; sized(n);"));
    }
}
