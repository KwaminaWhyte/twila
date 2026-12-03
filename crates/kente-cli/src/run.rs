//! `kente run --headless`, `kente dev --web` and `kente drive`.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use kente_runtime::headless::Headless;
use kente_runtime::{MemoryStorage, Mock};

use crate::build::{build, mocks};
use crate::session::{Session, request};

/// The app file and `--mocks file.json` from the arguments.
fn app_args(cmd: &str, args: &[&str], extra: &[&str]) -> Result<(PathBuf, Vec<Mock>), String> {
    let mut file = None;
    let mut ms = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--mocks" => {
                let f = args
                    .get(i + 1)
                    .ok_or("`--mocks` needs a file: `--mocks mocks.json`")?;
                ms = mocks(Path::new(f))?;
                i += 1;
            }
            a if extra.contains(&a) => {}
            a if a.starts_with("--port") => i += 1,
            a if a.starts_with('-') => return Err(format!("`kente {cmd}` doesn't take `{a}`")),
            a => {
                if file.is_some() {
                    return Err(format!("`kente {cmd}` runs one app file at a time"));
                }
                file = Some(PathBuf::from(a));
            }
        }
        i += 1;
    }
    let file = file.ok_or(format!(
        "`kente {cmd}` needs the app's file: `kente {cmd} app.kn`"
    ))?;
    if !file.exists() {
        return Err(format!("`{}` doesn't exist", file.display()));
    }
    Ok((file, ms))
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

/// `kente run --headless app.kn`: run the app and print its screen.
pub fn run(args: &[&str], color: bool) -> ExitCode {
    if !args.contains(&"--headless") {
        return fail(
            "`kente run` needs `--headless` until the Android host lands (Phase 3); try `kente run --headless app.kn` or `kente dev --web app.kn`",
        );
    }
    if args.contains(&"--serve") {
        return serve_drive(args);
    }
    let (file, ms) = match app_args("run", args, &["--headless", "--frames"]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let b = match build(&file, color) {
        Ok(b) => b,
        Err(e) => {
            eprint!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut h = Headless::new(b.module, Box::new(MemoryStorage::default()), ms);
    h.launch();
    // Let startup work (`on appear` requests) finish.
    let mut waited = 0.0;
    while h.rt.busy() && waited < 10.0 {
        h.rt.advance(0.1);
        h.sync();
        waited += 0.1;
    }
    if args.contains(&"--frames") {
        print!("{}", h.dump_frames());
    } else {
        print!("{}", h.dump());
    }
    if let Some(c) = &h.rt.crash {
        eprintln!("crash: {c}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// `kente dev --web app.kn`: a browser preview that reloads on save.
pub fn dev(args: &[&str]) -> ExitCode {
    if !args.contains(&"--web") {
        return fail(
            "`kente dev` needs `--web` until the device hosts land (Phase 3); try `kente dev --web app.kn`",
        );
    }
    let (file, ms) = match app_args("dev", args, &["--web"]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let port = match port_arg(args) {
        Ok(p) => p.unwrap_or(7700),
        Err(e) => return fail(&e),
    };
    let mut s = match Session::start(file.clone(), ms) {
        Ok(s) => s,
        Err(e) => {
            eprint!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(listener) = (port..port + 20).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok())
    else {
        return fail(&format!("ports {port}-{} are all busy", port + 19));
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    // `kente drive` commands go to this session too, so an agent can
    // drive what the browser shows.
    let _ = std::fs::create_dir_all(".kente");
    let _ = std::fs::write(session_file(), port.to_string());
    println!("Previewing {} at http://localhost:{port}", file.display());
    println!("Edits show on save, state kept. `kente drive` drives it too. Ctrl-C to stop.");
    s.serve(listener, true);
    let _ = std::fs::remove_file(session_file());
    ExitCode::SUCCESS
}

fn port_arg(args: &[&str]) -> Result<Option<u16>, String> {
    match args.iter().position(|a| *a == "--port") {
        Some(i) => args
            .get(i + 1)
            .and_then(|p| p.parse().ok())
            .map(Some)
            .ok_or_else(|| "`--port` needs a number: `--port 7700`".to_string()),
        None => Ok(None),
    }
}

/// Where a driven session records its port.
fn session_file() -> PathBuf {
    PathBuf::from(".kente").join("drive-port")
}

/// The background half of `kente drive launch`.
fn serve_drive(args: &[&str]) -> ExitCode {
    let (file, ms) = match app_args("run", args, &["--headless", "--serve"]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let Ok(mut s) = Session::start(file, ms) else {
        return ExitCode::FAILURE;
    };
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else {
        return ExitCode::FAILURE;
    };
    let Ok(addr) = listener.local_addr() else {
        return ExitCode::FAILURE;
    };
    let _ = std::fs::create_dir_all(".kente");
    if std::fs::write(session_file(), addr.port().to_string()).is_err() {
        return ExitCode::FAILURE;
    }
    s.serve(listener, false);
    let _ = std::fs::remove_file(session_file());
    ExitCode::SUCCESS
}

const DRIVE_USAGE: &str = "\
Usage: kente drive <command>

  launch app.kn [--mocks m.json]  Start the app headless (stops any running one)
  tree [--frames]                 The screen as a tree of views (with where each is)
  tap <text|#id>                  Tap what shows this text (a button, a row, a checkbox)
  type <text|#id> <value>         Type into the field with this placeholder
  wait <text> [seconds]           Wait until this text shows (default 5 s)
  state                           The showing screen's state
  logs                            Requests, crashes and reloads since the last call
  stop                            Stop the app";

/// `kente drive ...`
pub fn drive(args: &[&str], color: bool) -> ExitCode {
    match args {
        [] | ["help" | "--help"] => {
            println!("{DRIVE_USAGE}");
            ExitCode::SUCCESS
        }
        ["launch", rest @ ..] => launch(rest, color),
        _ => {
            let Some(port) = std::fs::read_to_string(session_file())
                .ok()
                .and_then(|p| p.trim().parse::<u16>().ok())
            else {
                return fail("no app is running here: start one with `kente drive launch app.kn`");
            };
            match request(port, args) {
                Ok((ok, text)) => {
                    if ok {
                        print!("{text}");
                        ExitCode::SUCCESS
                    } else {
                        eprintln!("error: {text}");
                        ExitCode::FAILURE
                    }
                }
                Err(e) => {
                    let _ = std::fs::remove_file(session_file());
                    fail(&e)
                }
            }
        }
    }
}

fn launch(args: &[&str], color: bool) -> ExitCode {
    let (file, _) = match app_args("drive launch", args, &[]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    // Report build errors here, where the user can see them.
    if let Err(e) = build(&file, color) {
        eprint!("{e}");
        return ExitCode::FAILURE;
    }
    if let Ok(p) = std::fs::read_to_string(session_file())
        && let Ok(port) = p.trim().parse::<u16>()
    {
        let _ = request(port, &["stop"]);
    }
    let _ = std::fs::remove_file(session_file());
    let Ok(exe) = std::env::current_exe() else {
        return fail("can't find the `kente` program to start the app");
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("run").arg("--headless").arg("--serve").args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Err(e) = cmd.spawn() {
        return fail(&format!("can't start the app: {e}"));
    }
    let start = Instant::now();
    let port = loop {
        if let Some(p) = std::fs::read_to_string(session_file())
            .ok()
            .and_then(|p| p.trim().parse::<u16>().ok())
        {
            break p;
        }
        if start.elapsed() > Duration::from_secs(15) {
            return fail("the app didn't start within 15 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    match request(port, &["tree"]) {
        Ok((_, tree)) => {
            print!("{tree}");
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e),
    }
}
