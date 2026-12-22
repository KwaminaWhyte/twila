//! `twila run --headless`, `twila dev --web` and `twila drive`.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use twila_runtime::headless::Headless;
use twila_runtime::{MemoryStorage, Mock};

use crate::build::build;
use crate::session::{Session, request};

/// The app file from the arguments, and its mocks: `--mocks file.json`,
/// else `<app>.mocks.json` beside it.
fn app_args(cmd: &str, args: &[&str], extra: &[&str]) -> Result<(PathBuf, Vec<Mock>), String> {
    let (file, ms, _) = app_args_json(cmd, args, extra)?;
    Ok((file, ms))
}

/// [`app_args`], with the mocks' JSON text for device hosts.
fn app_args_json(
    cmd: &str,
    args: &[&str],
    extra: &[&str],
) -> Result<(PathBuf, Vec<Mock>, String), String> {
    let mut file = None;
    let mut mock_file = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--mocks" => {
                let f = args
                    .get(i + 1)
                    .ok_or("`--mocks` needs a file: `--mocks mocks.json`")?;
                mock_file = Some(PathBuf::from(f));
                i += 1;
            }
            "--api" | "--env" => i += 1,
            a if extra.contains(&a) => {}
            a if a.starts_with("--port") => i += 1,
            a if a.starts_with('-') => {
                let mut known = vec!["--mocks", "--api", "--env", "--port"];
                known.extend(extra);
                let hint = twila_diagnostics::closest(a, known.iter().copied())
                    .map(|k| format!(": did you mean `{k}`?"))
                    .unwrap_or_else(|| format!("; `twila {cmd} --help` lists what it takes"));
                return Err(format!("`twila {cmd}` doesn't take `{a}`{hint}"));
            }
            a => {
                if file.is_some() {
                    return Err(format!("`twila {cmd}` runs one app file at a time"));
                }
                file = Some(PathBuf::from(a));
            }
        }
        i += 1;
    }
    let file = crate::project::entry(file.as_deref(), cmd)?;
    let files = match mock_file {
        Some(f) => vec![f],
        None => crate::build::mock_files(&file),
    };
    let (ms, text) = crate::build::mocks_from(&files)?;
    Ok((file, ms, text))
}

/// `--env NAME`: which of twila.toml's `[env]` settings to build with
/// (default `dev`). Any other than `dev` also means the real servers.
pub fn env_arg(args: &[&str], cmd: &str) -> Result<String, String> {
    match args.iter().position(|a| *a == "--env") {
        Some(i) => match args.get(i + 1) {
            Some(e) if !e.starts_with('-') => Ok(e.to_string()),
            _ => Err(format!(
                "`--env` needs a name: `twila {cmd} --env production`"
            )),
        },
        None => Ok("dev".to_string()),
    }
}

/// `--api https://api.example.com=http://localhost:7701`, any number of
/// times: requests to the first origin go to the second.
pub fn api_args(args: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if *a == "--api" {
            let v = args.get(i + 1).copied().unwrap_or("");
            let Some((from, to)) = v.split_once('=') else {
                return Err(format!(
                    "`--api` needs `origin=url`, like `--api https://api.example.com=http://localhost:7701` (got `{v}`)"
                ));
            };
            out.push((
                from.trim_end_matches('/').to_string(),
                to.trim_end_matches('/').to_string(),
            ));
        }
    }
    Ok(out)
}

/// Real requests for previews: `http://` servers answer; mocks still come first.
pub fn connect(h: &mut Headless, rewrites: Vec<(String, String)>) {
    h.rt.set_net(Box::new(twila_std::http::Worker::new(std::sync::Arc::new(
        twila_std::http::plain,
    ))));
    h.rt.rewrites = rewrites;
    h.rt.start_workers();
}

/// A flag in `args` that looks like a typo of one of `wanted`
/// (`--headles`), as the error to show.
fn typo_of(args: &[&str], cmd: &str, wanted: &[&str]) -> Option<String> {
    args.iter().filter(|a| a.starts_with('-')).find_map(|a| {
        twila_diagnostics::closest(a, wanted.iter().copied())
            .map(|w| format!("`twila {cmd}` doesn't take `{a}`: did you mean `{w}`?"))
    })
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

/// A game's images and sounds: the project's `assets` folder.
pub fn assets_for(file: &std::path::Path) -> std::rc::Rc<dyn twila_runtime::canvas::Assets> {
    let dir = twila_types::project_dir(file);
    std::rc::Rc::new(twila_runtime::canvas::Folder(dir.join("assets")))
}

/// `twila run --headless app.twl`: run the app and print its screen.
pub fn run(args: &[&str], color: bool) -> ExitCode {
    if !args.contains(&"--headless") {
        if let Some(e) = typo_of(args, "run", &["--headless"]) {
            return fail(&e);
        }
        return fail(
            "`twila run` only runs headless: `twila run --headless`. To see the app, `twila dev --web` (browser), `--android` or `--ios`",
        );
    }
    if args.contains(&"--serve") {
        return serve_drive(args);
    }
    let (file, ms) = match app_args("run", args, &["--headless", "--frames"]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let env = match env_arg(args, "run --headless") {
        Ok(e) => e,
        Err(e) => return fail(&e),
    };
    // As `dev`: another env means the real servers, unless `--mocks` asks.
    let ms = if env != "dev" && !args.contains(&"--mocks") {
        Vec::new()
    } else {
        ms
    };
    if env != "dev" {
        eprintln!(
            "note: headless runs reach only http:// servers; for https ones run it on a phone: `twila dev --ios --simulator --env {env}`"
        );
    }
    let b = match crate::build::build_env(std::slice::from_ref(&file), color, &env, false) {
        Ok(b) => b,
        Err(e) => {
            eprint!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut h = Headless::new(b.module, Box::new(MemoryStorage::default()), ms);
    h.rt.assets = Some(assets_for(&file));
    match api_args(args) {
        Ok(r) => connect(&mut h, r),
        Err(e) => return fail(&e),
    }
    h.launch();
    // A game draws its first frame.
    h.pass(0.0);
    // Let startup work (`on appear` requests) finish.
    // Mocks and timers finish in virtual time; network and background
    // work in real time.
    let mut waited = 0.0;
    let start = Instant::now();
    while h.rt.settling() && start.elapsed() < Duration::from_secs(10) {
        if waited < 10.0 {
            h.rt.advance(0.1);
            waited += 0.1;
        } else {
            h.rt.advance(0.0);
        }
        h.sync();
        std::thread::sleep(Duration::from_millis(1));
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

/// `twila dev --web app.twl`: a browser preview that reloads on save.
pub fn dev(args: &[&str]) -> ExitCode {
    let android = args.contains(&"--android");
    let ios = args.contains(&"--ios");
    let mac = args.contains(&"--mac");
    if !args.contains(&"--web") && !android && !ios && !mac {
        if let Some(e) = typo_of(args, "dev", &["--web", "--android", "--ios", "--mac"]) {
            return fail(&e);
        }
        return fail(
            "`twila dev` needs a target: `--web` (the browser), `--android` (a phone or emulator), `--ios` (an iPhone, or `--ios --simulator`) or `--mac` (a window on this Mac), like `twila dev --web`",
        );
    }
    let (file, ms, ms_json) = match app_args_json(
        "dev",
        args,
        &["--web", "--android", "--ios", "--simulator", "--mac"],
    ) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let port = match port_arg(args) {
        Ok(p) => p.unwrap_or(7700),
        Err(e) => return fail(&e),
    };
    let rewrites = match api_args(args) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    let target = if android {
        Target::Android
    } else if ios {
        Target::Ios {
            simulator: args.contains(&"--simulator"),
        }
    } else if mac {
        Target::Mac
    } else {
        Target::Web
    };
    // `--env production`: twila.toml's `[env]` (or `[env.NAME]`) values,
    // and the real servers: the mocks answer only when `--mocks` asks.
    let env = match env_arg(args, "dev --ios") {
        Ok(e) => e,
        Err(e) => return fail(&e),
    };
    let (ms, ms_json) = if env != "dev" && !args.contains(&"--mocks") {
        (Vec::new(), "[]".to_string())
    } else {
        (ms, ms_json)
    };
    if env == "dev" && !ms.is_empty() {
        // Easy to miss: what shows is the mocks' sample data, not a server's.
        println!(
            "Requests are answered from the mocks (sample data). For the real servers: `--env production`."
        );
    }
    if env != "dev" {
        println!("Using twila.toml's `{env}` settings and the real servers (no mocks).");
        if target == Target::Web {
            println!(
                "note: the browser preview reaches only http:// servers; for https ones run it on a phone: `twila dev --ios --simulator --env {env}`"
            );
        }
    }
    let asked = port;
    let (mut s, listener, port) =
        match open(file.clone(), ms, ms_json, rewrites, target, port, &env) {
            Ok(v) => v,
            Err(e) => {
                eprint!("{e}");
                return ExitCode::FAILURE;
            }
        };
    if port != asked {
        println!("Port {asked} is busy (another `twila dev`?), so this one uses {port}.");
    }
    match target {
        Target::Web => {}
        Target::Mac => println!(
            "Running {} in a window: edits show on save, state kept.",
            file.display()
        ),
        Target::Android => println!(
            "Running {} on the device: edits show on save, state kept.",
            file.display()
        ),
        Target::Ios { .. } => {
            let place = if s.lan.is_some() {
                "on the iPhone"
            } else {
                "in the simulator"
            };
            println!(
                "Running {} {place}: edits show on save, state kept.",
                file.display()
            );
        }
    }
    // `twila drive` commands go to this session too, so an agent can
    // drive what the browser shows.
    let _ = std::fs::create_dir_all(".twila");
    let _ = std::fs::write(session_file(), port.to_string());
    println!("Previewing {} at http://localhost:{port}", file.display());
    let driven = if android || ios {
        "the phone"
    } else if mac {
        "the window"
    } else {
        "it too"
    };
    println!("Edits show on save, state kept. `twila drive` drives {driven}. Ctrl-C to stop.");
    s.serve(listener, true);
    let _ = std::fs::remove_file(session_file());
    ExitCode::SUCCESS
}

/// Where `twila dev` and `twila test` run the app.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Web,
    Android,
    /// A connected iPhone, else (or with `simulator`) the booted simulator.
    Ios {
        simulator: bool,
    },
    /// A window on this Mac: the iOS host built for it (Mac Catalyst).
    Mac,
}

/// A session for `file` on a port from `port` up, with the dev host on
/// the phone started and pointed at it. Build errors come back as they'd
/// print.
pub fn open(
    file: PathBuf,
    ms: Vec<Mock>,
    ms_json: String,
    rewrites: Vec<(String, String)>,
    target: Target,
    port: u16,
    env: &str,
) -> Result<(Session, TcpListener, u16), String> {
    let mut s = Session::start_env(file, ms, ms_json, rewrites.clone(), env)?;
    let err = |e: String| format!("error: {e}\n");
    // A real iPhone reaches this Mac over Wi-Fi (there's no USB port
    // forwarding as with `adb reverse`): only then is the server on the network.
    let iphone = match target {
        Target::Ios { simulator: false } => connected_iphone(),
        _ => None,
    };
    let lan = match &iphone {
        Some(_) => Some(lan_address().ok_or_else(|| {
            err("the iPhone reaches this Mac over Wi-Fi, but this Mac has no Wi-Fi address: join the same network as the phone".into())
        })?),
        None => None,
    };
    let host = if lan.is_some() {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    let listener = (port..port + 20)
        .find_map(|p| TcpListener::bind((host, p)).ok())
        .ok_or_else(|| err(format!("ports {port}-{} are all busy", port + 19)))?;
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    match target {
        Target::Web => {}
        Target::Mac => {
            let host_id = format!("{:x}", s.first_version);
            mac_dev(port, &host_id).map_err(err)?;
            s.device = Some("mac");
            s.host_id = Some(host_id);
        }
        Target::Android => {
            android_dev(port, &rewrites).map_err(err)?;
            s.device = Some("android");
        }
        Target::Ios { .. } => {
            let host_id = format!("{:x}", s.first_version);
            match (&iphone, &lan) {
                (Some(id), Some(ip)) => {
                    s.lan = Some(ip.clone());
                    let server = format!("http://{ip}:{port}/t/{}", s.token);
                    iphone_dev(id, &server, &host_id).map_err(err)?;
                }
                _ => ios_dev(port, &host_id).map_err(err)?,
            }
            s.device = Some("ios");
            s.host_id = Some(host_id);
        }
    }
    Ok((s, listener, port))
}

/// Point the device's dev host at this session and start it.
fn android_dev(port: u16, rewrites: &[(String, String)]) -> Result<(), String> {
    if port != 7700 {
        return Err(format!(
            "the Android dev host connects to port 7700, which is busy (got {port}); stop the other `twila dev`"
        ));
    }
    let adb = |args: &[&str]| {
        std::process::Command::new("adb")
            .args(args)
            .output()
            .map_err(|_| "`adb` isn't installed or on PATH: install Android platform-tools (`twila doctor` checks)".to_string())
    };
    let devices = adb(&["devices"])?;
    let list = String::from_utf8_lossy(&devices.stdout);
    if !list.lines().skip(1).any(|l| l.ends_with("\tdevice")) {
        return Err("no Android device or emulator is connected (`adb devices` lists none)".into());
    }
    adb(&["reverse", "tcp:7700", "tcp:7700"])?;
    // A local server an `--api` points at: reachable from the device too.
    for (_, to) in rewrites {
        let port = to
            .strip_prefix("http://localhost:")
            .or_else(|| to.strip_prefix("http://127.0.0.1:"))
            .and_then(|p| p.split('/').next());
        if let Some(p) = port {
            adb(&["reverse", &format!("tcp:{p}"), &format!("tcp:{p}")])?;
        }
    }
    let start = || {
        let out = adb(&[
            "shell",
            "am",
            "start",
            "-S",
            "-n",
            "dev.twila.devhost/.DevActivity",
        ])?;
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        Ok::<bool, String>(!text.contains("Error"))
    };
    if start()? {
        return Ok(());
    }
    // Not installed: an installed `twila` ships one (`home.rs`).
    let home = crate::home::home();
    match home.as_ref().and_then(|h| h.dev_host("android")) {
        Some(apk) => {
            eprintln!("Installing the Twila dev host on the device...");
            let out = adb(&["install", "-r", &apk.display().to_string()])?;
            if !out.status.success() || !start()? {
                return Err(format!(
                    "couldn't install the Twila dev host: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(())
        }
        None => Err(format!(
            "the Twila dev host isn't installed on the device: build and install it with `bash {}`",
            home.map(|h| h.root)
                .unwrap_or_default()
                .join("hosts/android/devhost/build.sh")
                .display()
        )),
    }
}

/// A paired iPhone that's connected now (its device identifier).
pub(crate) fn connected_iphone() -> Option<String> {
    let out = std::process::Command::new("xcrun")
        .args(["devicectl", "list", "devices"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("physical") && l.contains("iPhone"))
        .filter(|l| l.contains("available") || l.contains("connected"))
        .find_map(|l| {
            l.split_whitespace()
                .find(|w| w.len() >= 25 && w.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
                .map(str::to_string)
        })
}

/// This Mac's address on the local network (Wi-Fi, then Ethernet).
fn lan_address() -> Option<String> {
    ["en0", "en1"].iter().find_map(|i| {
        let out = std::process::Command::new("ipconfig")
            .args(["getifaddr", i])
            .output()
            .ok()?;
        let ip = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!ip.is_empty()).then_some(ip)
    })
}

/// Start the dev host on a connected iPhone, pointed at this Mac over Wi-Fi.
/// iOS won't open an app on a locked phone, so a locked one is waited for:
/// the app starts as soon as it's unlocked.
fn iphone_dev(id: &str, server: &str, host_id: &str) -> Result<(), String> {
    const WAIT: std::time::Duration = std::time::Duration::from_secs(120);
    let started = std::time::Instant::now();
    let mut said = false;
    loop {
        match iphone_launch(id, server, host_id) {
            Err(Locked) if started.elapsed() < WAIT => {
                if !said {
                    eprintln!("Unlock the iPhone: the app starts as soon as it's unlocked.");
                    said = true;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            Err(Locked) => {
                return Err(
                    "the iPhone stayed locked for 2 minutes: unlock it, then run this again".into(),
                );
            }
            Err(Failed(e)) => return Err(e),
            Ok(()) => return Ok(()),
        }
    }
}

enum LaunchError {
    Locked,
    Failed(String),
}
use LaunchError::{Failed, Locked};

/// One try at [`iphone_dev`].
/// `server` carries the session's token (`http://<ip>:<port>/t/<token>`):
/// only this iPhone gets an answer over the network.
fn iphone_launch(id: &str, server: &str, host_id: &str) -> Result<(), LaunchError> {
    let env = format!("{{\"TWILA_DEV_SERVER\":\"{server}\",\"TWILA_DEV_ID\":\"{host_id}\"}}");
    let out = std::process::Command::new("xcrun")
        .args([
            "devicectl",
            "device",
            "process",
            "launch",
            "--terminate-existing",
            "--device",
            id,
            "--environment-variables",
            &env,
            "dev.twila.devhost",
        ])
        .output()
        .map_err(|_| Failed("`xcrun` isn't there: install Xcode (`twila doctor` checks)".into()))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        if text.contains("Locked") || text.contains("could not be, unlocked") {
            return Err(Locked);
        }
        return Err(Failed(
            if text.contains("not installed") || text.contains("No application") {
                "the Twila dev host isn't on the iPhone: build it from hosts/ios/devhost/TwilaDev.xcodeproj (see hosts/ios/README.md)".into()
            } else if text.contains("trusted") {
                "the iPhone doesn't trust the dev host yet: Settings > General > VPN & Device Management > Trust".into()
            } else {
                format!(
                    "the dev host didn't start on the iPhone: {}",
                    text.lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("")
                        .trim()
                )
            },
        ));
    }
    Ok(())
}

/// Start the dev host in the booted iOS simulator, pointed at this session
/// (the simulator shares the Mac's network: no port forwarding).
/// Open the Mac dev host's window on this session's app. It closes with the
/// session.
fn mac_dev(port: u16, host_id: &str) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("`--mac` needs a Mac: `twila dev --web` shows the app in a browser".into());
    }
    let home = crate::home::home();
    let Some(app) = home.as_ref().and_then(|h| h.dev_host("mac")) else {
        return Err(format!(
            "the Twila dev host for the Mac isn't built yet: run `bash {} --mac` in Twila's source (it needs Xcode)",
            home.map(|h| h.root)
                .unwrap_or_default()
                .join("hosts/ios/devhost/build.sh")
                .display()
        ));
    };
    let out = std::process::Command::new("open")
        .args(["-n", "--env"])
        .arg(format!("TWILA_DEV_SERVER=http://127.0.0.1:{port}"))
        .arg("--env")
        .arg(format!("TWILA_DEV_ID={host_id}"))
        .arg(&app)
        .output()
        .map_err(|e| format!("can't run `open`: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "the window didn't open: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

fn ios_dev(port: u16, host_id: &str) -> Result<(), String> {
    let simctl = |args: &[&str]| {
        std::process::Command::new("xcrun")
            .arg("simctl")
            .args(args)
            .env(
                "SIMCTL_CHILD_TWILA_DEV_SERVER",
                format!("http://127.0.0.1:{port}"),
            )
            .env("SIMCTL_CHILD_TWILA_DEV_ID", host_id)
            .output()
            .map_err(|_| "`xcrun` isn't there: install Xcode (`twila doctor` checks)".to_string())
    };
    let booted = simctl(&["list", "devices", "booted"])?;
    if !String::from_utf8_lossy(&booted.stdout).contains("Booted") {
        return Err(
            "no iOS simulator is running: start one with `xcrun simctl boot \"iPhone 17\"` and `open -a Simulator`".into(),
        );
    }
    let app = simctl(&["get_app_container", "booted", "dev.twila.devhost"])?;
    if !app.status.success() {
        // Not installed: an installed `twila` ships one (`home.rs`).
        let home = crate::home::home();
        let Some(prebuilt) = home.as_ref().and_then(|h| h.dev_host("ios")) else {
            return Err(format!(
                "the Twila dev host isn't installed in the simulator: run `bash {}`",
                home.map(|h| h.root)
                    .unwrap_or_default()
                    .join("hosts/ios/devhost/build.sh")
                    .display()
            ));
        };
        eprintln!("Installing the Twila dev host in the simulator...");
        let out = simctl(&["install", "booted", &prebuilt.display().to_string()])?;
        if !out.status.success() {
            return Err(format!(
                "couldn't install the Twila dev host: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    let out = simctl(&[
        "launch",
        "--terminate-running-process",
        "booted",
        "dev.twila.devhost",
    ])?;
    if !out.status.success() {
        return Err(format!(
            "the dev host didn't start: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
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
    PathBuf::from(".twila").join("drive-port")
}

/// The background half of `twila drive launch`.
fn serve_drive(args: &[&str]) -> ExitCode {
    let (file, ms, ms_json) = match app_args_json("run", args, &["--headless", "--serve"]) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let Ok(mut s) = Session::start(file, ms, ms_json, api_args(args).unwrap_or_default()) else {
        return ExitCode::FAILURE;
    };
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else {
        return ExitCode::FAILURE;
    };
    let Ok(addr) = listener.local_addr() else {
        return ExitCode::FAILURE;
    };
    let _ = std::fs::create_dir_all(".twila");
    if std::fs::write(session_file(), addr.port().to_string()).is_err() {
        return ExitCode::FAILURE;
    }
    s.serve(listener, false);
    let _ = std::fs::remove_file(session_file());
    ExitCode::SUCCESS
}

pub const DRIVE_USAGE: &str = "\
Usage: twila drive [--port N] <command>

  --port N picks the session on that port (as TWILA_DRIVE_PORT=N does),
  in place of the one this folder's .twila/drive-port names.

  launch app.twl [--mocks m.json]  Start the app headless (stops any running one)
  tree [--frames]                 The screen as a tree of views (with where each is)
  tap <text|#id>                  Tap what shows this text (a button, a row, a checkbox)
  type <text|#id> <value>         Type into the field with this placeholder
  wait <text> [seconds]           Wait until this text shows (default 5 s)
  back                            Go back as the person would (`confirmLeave:` asks first)
  dismiss                         Close the modal or sheet showing
  open <url>                      Open the app with a link (its `on open(link)`)
  refresh                         Pull the list showing down (its `refresh:`)
  scrollToEnd                     Scroll the list showing to its end (its `more:`)
  scrollTo <n>                    Scroll the list showing to item n (its `at:`)
  swipe <row> <action>            Swipe a list row and tap one of its actions
  swipe <text> <left|right|up|down>  Swipe what shows this text (its `on swipe`)
  longPress <text>                Press and hold (its `on longPress`)
  menu <text> <action>            Press and hold what shows this text, tap a button in its `menu:`
  doubleTap <text>                Tap twice (its `on doubleTap`)
  drag <text> <dx> <dy>           Drag by dx, dy points and let go (`on drag`, `on dragEnd`)
  pinch <text> <scale>            Pinch to this scale (its `on pinch`)
  rotate <text> <degrees>         Turn it with two fingers (its `on rotate`)
  state                           The showing screen's state
  offline <on|off>                Requests get no answer, as with no connection
  pass <seconds>                  Move the clock on: sleeps end, retries and reconnects go
  receive <url> <text> [event]    The server sends text on the open socket or event stream
  locale [code]                   The app's language, or show it in another (fr, ar-EG)
  permission <kind> <status>      Set a permission as the person would: camera granted, notifications denied
  handedOff                       What the app handed to the phone: calls, links, copies, asks
  tracked                         What the app gave `track(...)`
  flags <name=on|off>...          Set feature flags as the app's server would
  location <lat> <lng> [metres]   Put the phone here: `Location.current()`, `on location`, and
                                  `on region` for each watched region it goes into or out of
  region <enter|leave> <id>       The phone crossed a watched region: the app's `on region`
  pick [file ...]                 What the camera and pickers give from now on (none: cancel)
  scan [code]                     The code the scanner reads from now on (none: it's closed)
  push <open|tap> <json>          A push message, as {\"title\": ..., \"data\": {\"link\": ...}}: with the
                                  app open (its `on push`), or tapped (its link opens)
  backgroundRefresh               Run the app's `on backgroundRefresh` to the end
  biometrics <pass|reject|unavailable> [face|fingerprint]  How Face ID or the fingerprint reader answers
  products <id>...                The store sells only these products (a test's stand-in)
  willBuy <purchased|pending|cancelled|failed>  How each `Store.buy` turns out
  completePurchase <id>           Bought outside `Store.buy`: the app's `on purchase(t)` runs
  willPickContact <name> <phone>  Who the person picks in the contact picker next
  addEvent <title> <starts> <ends>  A calendar event (seconds since 1970)
  setPlace <city> <country>       What `Location.name` answers
  willSignIn <provider> [pass|cancel|reject|unavailable] [email] [name]  How a provider's sign-ins turn out
  willPay <pass|cancel|decline|unavailable> [token]  How wallet sheets turn out
  willCheckout [url]              Where checkout pages come back to (none: the person closes them)
  willInstallESim <installed|handedOff|cancelled|failed|unsupported>  How the next eSIM install turns out
  visit <city> <country> [code]   The phone arrived somewhere: the app's `on visit(place)` runs
  stopHere [minutes]              The phone stopped where setLocation put it: the app's `on stop(stop)` runs
  leaveHere                       It goes: `on stop` again
  willFind <id> [name] [rssi] [uuid...]  A Bluetooth device nearby
  setCharacteristic <id> <service> <char> [byte...]  A device's value
  setBluetooth <on|off>           Bluetooth on or off
  loseDevice <id>                 A device goes out of range
  widget <Name> [size]            What a home screen widget shows now (size: small, medium, large, lockScreen...)
  liveActivities                  The Live Activities running, and what each shows
  logs                            Requests, crashes and reloads since the last call
  stop                            Stop the app

With `twila dev --android` running, commands go to the app on the phone.";

/// The commands `twila drive help` lists, each with its usage lines.
fn drive_verbs() -> Vec<(&'static str, &'static str)> {
    DRIVE_USAGE
        .lines()
        .filter_map(|l| {
            let usage = l.strip_prefix("  ")?;
            let verb = usage.split(' ').next()?;
            (!verb.is_empty() && verb.chars().all(|c| c.is_ascii_alphabetic()))
                .then_some((verb, usage))
        })
        .collect()
}

/// The error for a drive command the session can't run: its usage when
/// it's a command used the wrong way, else the command it's likely a typo of.
pub fn drive_misuse(cmd: &str) -> String {
    let verbs = drive_verbs();
    let forms: Vec<String> = verbs
        .iter()
        .filter(|(v, _)| *v == cmd)
        .map(|(_, usage)| {
            // The usage without its description: up to the run of spaces.
            let args = usage.split("  ").next().unwrap_or(usage).trim_end();
            format!("`twila drive {args}`")
        })
        .collect();
    if !forms.is_empty() {
        return format!("`twila drive {cmd}` is used as {}", forms.join(" or "));
    }
    match twila_diagnostics::closest(cmd, verbs.iter().map(|(v, _)| *v)) {
        Some(near) => format!("`twila drive` has no command `{cmd}`: did you mean `{near}`?"),
        None => format!("`twila drive` has no command `{cmd}`: `twila drive help` lists them"),
    }
}

/// `twila drive ...`
pub fn drive(args: &[&str], color: bool) -> ExitCode {
    match args {
        [] | ["help" | "--help"] => {
            println!("{DRIVE_USAGE}");
            ExitCode::SUCCESS
        }
        ["launch", rest @ ..] => match launch(rest, color) {
            Ok(tree) => {
                print!("{tree}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprint!("{e}");
                ExitCode::FAILURE
            }
        },
        // `--port 7702 tap Send`: this session, whichever `.twila/drive-port`
        // names; for two apps driven side by side from one folder.
        ["--port", port, rest @ ..] => match port.parse::<u16>() {
            Ok(port) => match drive_at(port, rest) {
                Ok(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e),
            },
            Err(_) => fail(&format!(
                "`--port` needs a number: `--port 7702`, not `{port}`"
            )),
        },
        _ => match drive_once(args) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
    }
}

/// The port of the session `twila drive` talks to here: one `twila drive
/// launch` or `twila dev` started.
pub fn session_port() -> Option<u16> {
    std::fs::read_to_string(session_file())
        .ok()
        .and_then(|p| p.trim().parse::<u16>().ok())
}

/// One driver command to the running session: its answer, or why it
/// failed.
pub fn drive_once(args: &[&str]) -> Result<String, String> {
    // TWILA_DRIVE_PORT picks a session as `--port` does, for scripts.
    if let Some(port) = std::env::var("TWILA_DRIVE_PORT")
        .ok()
        .and_then(|p| p.trim().parse::<u16>().ok())
    {
        return drive_at(port, args);
    }
    let Some(port) = session_port() else {
        return Err(
            "no app is running here: start one with `twila drive launch` in the project folder"
                .into(),
        );
    };
    match request(port, args) {
        Ok((true, text)) => Ok(text),
        Ok((false, text)) => Err(text),
        Err(e) => {
            let _ = std::fs::remove_file(session_file());
            Err(e)
        }
    }
}

/// One driver command to the session on `port`.
fn drive_at(port: u16, args: &[&str]) -> Result<String, String> {
    match request(port, args) {
        Ok((true, text)) => Ok(text),
        Ok((false, text)) => Err(text),
        Err(_) => Err(format!(
            "no app answers on port {port}: start one with `twila dev ... --port {port}`"
        )),
    }
}

/// `twila drive launch`: start the app headless in the background, in
/// place of any session running here, and give its first screen. A build
/// error comes back as it prints, with a newline at the end.
pub fn launch(args: &[&str], color: bool) -> Result<String, String> {
    let line = |e: String| format!("error: {e}\n");
    let (file, _) = app_args("drive launch", args, &[]).map_err(line)?;
    // Report build errors here, where the user can see them.
    build(&file, color)?;
    if let Some(port) = session_port() {
        let _ = request(port, &["stop"]);
    }
    let _ = std::fs::remove_file(session_file());
    let exe = std::env::current_exe()
        .map_err(|_| line("can't find the `twila` program to start the app".into()))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("run").arg("--headless").arg("--serve").args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| line(format!("can't start the app: {e}")))?;
    let port = wait_for_session(Duration::from_secs(15))
        .ok_or_else(|| line("the app didn't start within 15 s".into()))?;
    match request(port, &["tree"]) {
        Ok((_, tree)) => Ok(tree),
        Err(e) => Err(line(e)),
    }
}

/// Wait until a session writes its port here.
pub fn wait_for_session(limit: Duration) -> Option<u16> {
    let start = Instant::now();
    loop {
        if let Some(p) = session_port() {
            return Some(p);
        }
        if start.elapsed() > limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_command_used_wrongly_shows_how() {
        assert_eq!(
            drive_misuse("tap"),
            "`twila drive tap` is used as `twila drive tap <text|#id>`"
        );
        assert!(drive_misuse("swipe").contains(" or "));
        assert_eq!(
            drive_misuse("tapp"),
            "`twila drive` has no command `tapp`: did you mean `tap`?"
        );
        assert!(drive_misuse("xyzzy").contains("`twila drive help`"));
    }
}
