//! `twila bench`: build an app for release, put it on the connected phone
//! and measure what docs/06 §4 asks: cold launch to content, size, memory
//! after load and, for a list, frames while flinging. A real phone wins
//! over an emulator or the simulator; their numbers are marked as such.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const USAGE: &str = "\
Usage: twila bench <app.twl> [--android | --ios [--simulator]] [--runs 10] [--minute] [--no-build] [--out file.md]

  Builds the app for release, installs it on the connected phone and measures:
  cold launch to content (median of --runs launches, each after a force stop),
  install size, memory after load and, when the app shows a List, frame times
  over 40 flings, 20 each way (Android). `--minute` measures memory after 60 s instead of
  10 s. A connected phone is used before an emulator or the iOS simulator.

  Writes the numbers and the raw output to bench/results/<date>-<app>-<device>.md
  (or --out). For the comparison with React Native and Flutter: bench/compare.sh.

  Android: `adb devices` (ANDROID_SERIAL picks one). iPhone: a paired phone
  (`xcrun devicectl list devices`; needs your team: --team in twila.toml or
  TWILA_TEAM), else the booted simulator; `--simulator` picks the simulator.";

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

#[derive(Clone, Copy, PartialEq)]
enum Platform {
    Android,
    Ios,
}

struct Opts {
    file: PathBuf,
    platform: Option<Platform>,
    runs: usize,
    minute: bool,
    build: bool,
    simulator: bool,
    out: Option<PathBuf>,
}

fn parse(args: &[&str]) -> Result<Option<Opts>, String> {
    let mut o = Opts {
        file: PathBuf::new(),
        platform: None,
        runs: 10,
        minute: false,
        build: true,
        simulator: false,
        out: None,
    };
    let mut file = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--help" | "-h" => return Ok(None),
            "--android" => o.platform = Some(Platform::Android),
            "--ios" => o.platform = Some(Platform::Ios),
            "--minute" => o.minute = true,
            "--simulator" => {
                o.simulator = true;
                o.platform = Some(Platform::Ios);
            }
            "--no-build" => o.build = false,
            "--runs" | "--out" => {
                let v = args
                    .get(i + 1)
                    .ok_or(format!("`{}` needs a value\n\n{USAGE}", args[i]))?;
                if args[i] == "--runs" {
                    o.runs = v
                        .parse()
                        .ok()
                        .filter(|n| (1..=100).contains(n))
                        .ok_or("`--runs` takes a number from 1 to 100, like `--runs 10`")?;
                } else {
                    o.out = Some(PathBuf::from(v));
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                return Err(format!("`twila bench` doesn't take `{a}`\n\n{USAGE}"));
            }
            a => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    o.file = crate::project::entry(file.as_deref(), "bench")?;
    Ok(Some(o))
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let o = match parse(args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => return fail(&e),
    };
    let built = match crate::build::build(&o.file, color) {
        Ok(b) => b,
        Err(e) => {
            eprint!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let list = crate::build::makes_view(&built.module, "List");
    let stem = stem(&o.file);
    let config = match crate::config::load(&o.file) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    let id = config.id.clone().unwrap_or(format!("dev.twila.app.{stem}"));
    let android = android_device();
    let iphone = if o.simulator {
        None
    } else {
        crate::run::connected_iphone()
    };
    let platform = match o.platform {
        Some(p) => p,
        // A phone first, then Android (emulator), then the simulator.
        None if android.as_ref().is_some_and(|d| d.phone) => Platform::Android,
        None if iphone.is_some() => Platform::Ios,
        None if android.is_some() => Platform::Android,
        None => Platform::Ios,
    };
    let report = match platform {
        Platform::Android => match android {
            Some(d) => bench_android(&o, &d, &stem, &id, list, color),
            None => {
                Err("no Android device or emulator is connected (`adb devices` lists none)".into())
            }
        },
        Platform::Ios => bench_ios(&o, iphone.as_deref(), &stem, &id, &config, color),
    };
    let report = match report {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    let out = o.out.clone().unwrap_or_else(|| {
        PathBuf::from("bench/results").join(format!(
            "{}-{stem}-{}.md",
            crate::ios::today(),
            report.device_slug
        ))
    });
    if let Some(dir) = out.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = report.markdown(&o.file, o.runs);
    if let Err(e) = std::fs::write(&out, &text) {
        return fail(&format!("can't write `{}`: {e}", out.display()));
    }
    println!("\n{}", report.table());
    println!("Written to {}", out.display());
    ExitCode::SUCCESS
}

fn stem(file: &Path) -> String {
    file.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "")
}

// ------------------------------------------------------------- the report

struct Report {
    device: String,
    device_slug: String,
    /// A phone, not an emulator or the simulator.
    phone: bool,
    rows: Vec<(String, String)>,
    raw: String,
}

impl Report {
    /// `name` names the file: the phone's model.
    fn new(device: String, name: &str, phone: bool) -> Report {
        let device_slug = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        Report {
            device,
            device_slug,
            phone,
            rows: Vec::new(),
            raw: String::new(),
        }
    }

    fn row(&mut self, what: &str, value: String) {
        println!("  {what}: {value}");
        self.rows.push((what.to_string(), value));
    }

    fn raw(&mut self, title: &str, text: &str) {
        self.raw
            .push_str(&format!("\n### {title}\n\n```\n{}\n```\n", text.trim_end()));
    }

    fn table(&self) -> String {
        let mut t = String::from("| Metric | Result |\n|---|---|\n");
        for (k, v) in &self.rows {
            t.push_str(&format!("| {k} | {v} |\n"));
        }
        t
    }

    fn markdown(&self, file: &Path, runs: usize) -> String {
        let caveat = if self.phone {
            ""
        } else {
            "\n**Not a phone.** An emulator or the simulator runs on the Mac's CPU and GPU: these numbers show changes from run to run, not what a phone does (docs/06 §1).\n"
        };
        format!(
            "# `twila bench {}`, {}, {}\n{caveat}\nRelease build. Launches: {runs}, each after a force stop; the median, with the range.\n\n{}\n## Raw output\n{}",
            file.display(),
            self.device,
            crate::ios::today(),
            self.table(),
            self.raw
        )
    }
}

fn median(v: &mut [f64]) -> Option<(f64, f64, f64)> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let m = if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    };
    Some((m, v[0], v[n - 1]))
}

fn range(v: &mut [f64], unit: &str) -> String {
    match median(v) {
        Some((m, lo, hi)) => format!("{m:.0} {unit} ({lo:.0}-{hi:.0}, {} runs)", v.len()),
        None => "not measured".into(),
    }
}

fn mib(bytes: u64) -> String {
    format!("{:.2} MiB", bytes as f64 / 1_048_576.0)
}

fn dir_size(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| dir_size(&e.path())).sum())
            .unwrap_or(0),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

// ---------------------------------------------------------------- Android

struct AndroidDevice {
    serial: String,
    phone: bool,
}

/// `ANDROID_SERIAL`, else a connected phone, else an emulator.
fn android_device() -> Option<AndroidDevice> {
    let out = Command::new("adb").arg("devices").output().ok()?;
    let serials: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let s = w.next()?;
            (w.next() == Some("device")).then(|| s.to_string())
        })
        .collect();
    let pick = match std::env::var("ANDROID_SERIAL")
        .ok()
        .filter(|s| !s.is_empty())
    {
        Some(s) => serials.into_iter().find(|x| *x == s)?,
        None => serials
            .iter()
            .find(|s| !s.starts_with("emulator-"))
            .or(serials.first())?
            .clone(),
    };
    Some(AndroidDevice {
        phone: !pick.starts_with("emulator-"),
        serial: pick,
    })
}

fn adb(serial: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(args)
        .output()
        .map_err(|_| "`adb` isn't installed or on PATH (`twila doctor` checks)".to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).replace('\r', ""))
}

fn bench_android(
    o: &Opts,
    d: &AndroidDevice,
    stem: &str,
    id: &str,
    list: bool,
    color: bool,
) -> Result<Report, String> {
    let s = d.serial.as_str();
    let model = adb(s, &["shell", "getprop", "ro.product.model"])?;
    let release = adb(s, &["shell", "getprop", "ro.build.version.release"])?;
    let abi = adb(s, &["shell", "getprop", "ro.product.cpu.abi"])?;
    let (model, abi) = (model.trim(), abi.trim());
    let kind = if d.phone { "phone" } else { "emulator" };
    let mut r = Report::new(
        format!("{model}, Android {} ({kind}, {s})", release.trim()),
        model,
        d.phone,
    );
    println!("Benchmarking on {}", r.device);
    if o.build {
        let file = o.file.to_string_lossy().to_string();
        if crate::android::run(&[&file], color) != ExitCode::SUCCESS {
            return Err("the release build failed (above)".into());
        }
    }
    let abi = if abi.starts_with("armeabi") {
        "armeabi-v7a"
    } else {
        "arm64-v8a"
    };
    let dir = PathBuf::from("build/android")
        .join(stem)
        .join("app/build/outputs/apk/release");
    let apk = std::fs::read_dir(&dir)
        .ok()
        .and_then(|d| {
            d.filter_map(|e| Some(e.ok()?.path())).find(|p| {
                p.extension().is_some_and(|x| x == "apk") && p.to_string_lossy().contains(abi)
            })
        })
        .ok_or(format!(
            "no {abi} APK in {}: build it first (drop `--no-build`)",
            dir.display()
        ))?;
    r.row(&format!("APK size ({abi})"), mib(dir_size(&apk)));
    println!("Installing {}...", apk.display());
    let out = adb(s, &["install", "-r", &apk.to_string_lossy()])?;
    if !out.contains("Success") {
        return Err(format!("`adb install` failed: {}", out.trim()));
    }
    let activity = format!("{id}/.MainActivity");

    // Cold launches: `am start -W`'s TotalTime is the first frame; the
    // host's reportFullyDrawn is the first frame with content.
    let mut first = Vec::new();
    let mut content = Vec::new();
    let mut raw = String::new();
    adb(s, &["shell", "am", "force-stop", id])?;
    adb(s, &["shell", "am", "start", "-W", "-n", &activity])?; // warm-up
    std::thread::sleep(Duration::from_secs(3));
    for run in 1..=o.runs {
        adb(s, &["shell", "am", "force-stop", id])?;
        std::thread::sleep(Duration::from_secs(1));
        adb(s, &["logcat", "-c"])?;
        let am = adb(s, &["shell", "am", "start", "-W", "-n", &activity])?;
        let drawn = wait_for(Duration::from_secs(10), || {
            let log = adb(s, &["logcat", "-d", "-s", "ActivityTaskManager:I"]).ok()?;
            log.lines()
                .find(|l| l.contains("Fully drawn") && l.contains(id))
                .map(str::to_string)
        });
        if let Some(t) = am
            .lines()
            .find_map(|l| l.strip_prefix("TotalTime: "))
            .and_then(|t| t.trim().parse().ok())
        {
            first.push(t);
        }
        if let Some(ms) = drawn.as_deref().and_then(fully_drawn_ms) {
            content.push(ms);
        }
        raw.push_str(&format!(
            "run {run}\n{}\n{}\n",
            am.trim(),
            drawn.unwrap_or_default()
        ));
    }
    r.raw("Launches", &raw);
    r.row("Cold launch, first frame", range(&mut first, "ms"));
    r.row(
        "Cold launch, content (`Fully drawn`)",
        range(&mut content, "ms"),
    );

    // Memory after load.
    adb(s, &["shell", "am", "force-stop", id])?;
    adb(s, &["shell", "am", "start", "-W", "-n", &activity])?;
    let wait = if o.minute { 60 } else { 10 };
    println!("Waiting {wait} s for memory...");
    std::thread::sleep(Duration::from_secs(wait));
    let mem = adb(s, &["shell", "dumpsys", "meminfo", id])?;
    if let Some(kb) = total_pss_kb(&mem) {
        r.row(
            &format!("Memory (PSS) after {wait} s"),
            format!("{:.1} MiB", kb as f64 / 1024.0),
        );
    }
    r.raw("dumpsys meminfo", &mem);

    // Frames over 40 flings, for a list.
    if list {
        let size = adb(s, &["shell", "wm", "size"])?;
        let (w, h) = size
            .lines()
            .last()
            .and_then(|l| l.rsplit(' ').next())
            .and_then(|wh| wh.split_once('x'))
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
            .unwrap_or((1080, 2400));
        adb(s, &["shell", "dumpsys", "gfxinfo", id, "reset"])?;
        // 20 flings one way, 20 back: a list that opens at its end
        // (`anchor: .bottom`) scrolls on the way back.
        let swipe = format!(
            "for i in $(seq 1 20); do input swipe {x} {a} {x} {b} 80; done; for i in $(seq 1 20); do input swipe {x} {b} {x} {a} 80; done",
            x = w / 2,
            a = h * 8 / 10,
            b = h * 3 / 10
        );
        println!("Flinging 40 times...");
        adb(s, &["shell", &swipe])?;
        std::thread::sleep(Duration::from_secs(2));
        let gfx = adb(s, &["shell", "dumpsys", "gfxinfo", id])?;
        let field = |name: &str| {
            gfx.lines()
                .find_map(|l| l.strip_prefix(name))
                .map(|v| v.trim().to_string())
        };
        if let (Some(frames), Some(janky)) =
            (field("Total frames rendered:"), field("Janky frames:"))
        {
            r.row(
                "Flinging: frames, janky",
                format!("{frames} frames, janky {janky}"),
            );
        }
        if let (Some(p50), Some(p90), Some(p99)) = (
            field("50th percentile:"),
            field("90th percentile:"),
            field("99th percentile:"),
        ) {
            r.row(
                "Flinging: frame time p50 / p90 / p99",
                format!("{p50} / {p90} / {p99}"),
            );
        }
        r.raw("dumpsys gfxinfo", &gfx);
    }
    adb(s, &["shell", "am", "force-stop", id])?;
    Ok(r)
}

/// "... Fully drawn dev.twila.app.chat/.MainActivity: +1s675ms" -> 1675.
fn fully_drawn_ms(line: &str) -> Option<f64> {
    let t = line.rsplit('+').next()?.trim().strip_suffix("ms")?;
    let (s, ms) = match t.split_once('s') {
        Some((s, ms)) => (s.parse::<f64>().ok()?, ms.parse::<f64>().ok()?),
        None => (0.0, t.parse::<f64>().ok()?),
    };
    Some(s * 1000.0 + ms)
}

/// `dumpsys meminfo`'s total PSS, in kB.
fn total_pss_kb(text: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix("TOTAL PSS:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
        let rest = l.strip_prefix("TOTAL ")?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

fn wait_for<T>(limit: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

// -------------------------------------------------------------------- iOS

fn bench_ios(
    o: &Opts,
    iphone: Option<&str>,
    stem: &str,
    id: &str,
    config: &crate::config::AppConfig,
    color: bool,
) -> Result<Report, String> {
    let file = o.file.to_string_lossy().to_string();
    let dir = PathBuf::from("build/ios").join(stem);
    let (mut r, app) = match iphone {
        Some(dev) => {
            let r = Report::new(format!("iPhone ({dev})"), "iphone", true);
            println!("Benchmarking on {}", r.device);
            if o.build {
                let team = std::env::var("TWILA_TEAM").ok().or(config.team.clone());
                if team.is_none() {
                    return Err("an iPhone build is signed by your team: set TWILA_TEAM or `team` under `[ios]` in twila.toml".into());
                }
                if crate::ios::run(&[&file], color) != ExitCode::SUCCESS {
                    return Err("the release build failed (above)".into());
                }
            }
            let app = dir.join("App.xcarchive/Products/Applications/App.app");
            let out = Command::new("xcrun")
                .args(["devicectl", "device", "install", "app", "--device", dev])
                .arg(&app)
                .output()
                .map_err(|_| "`xcrun` isn't there: install Xcode".to_string())?;
            if !out.status.success() {
                return Err(format!(
                    "installing on the iPhone failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            (r, app)
        }
        None => {
            let booted = Command::new("xcrun")
                .args(["simctl", "list", "devices", "booted"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default();
            let Some(name) = booted
                .lines()
                .find(|l| l.contains("(Booted)"))
                .map(|l| l.split(" (").next().unwrap_or("").trim().to_string())
            else {
                return Err("no iPhone is connected and no simulator is running: start one with `open -a Simulator`".into());
            };
            let r = Report::new(
                format!("{name} simulator"),
                &format!("{name} simulator"),
                false,
            );
            println!("Benchmarking on {}", r.device);
            if o.build && crate::ios::run(&[&file, "--simulator"], color) != ExitCode::SUCCESS {
                return Err("the release build failed (above)".into());
            }
            let app = dir.join("dd/Build/Products/Release-iphonesimulator/App.app");
            let out = Command::new("xcrun")
                .args(["simctl", "install", "booted"])
                .arg(&app)
                .output()
                .map_err(|_| "`xcrun` isn't there: install Xcode".to_string())?;
            if !out.status.success() {
                return Err(format!(
                    "installing on the simulator failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            (r, app)
        }
    };
    r.row(".app size", mib(dir_size(&app)));

    // Cold launches: the host prints "Twila: content in N ms" (from process
    // start to the first frame with content) and, with TWILA_BENCH=1, its
    // memory footprint 5 s after launch and after 65 s.
    let mut content = Vec::new();
    let mut raw = String::new();
    for run in 0..=o.runs {
        let lines = launch_ios(iphone, id, &["content in"], Duration::from_secs(15))?;
        if run == 0 {
            continue; // warm-up
        }
        if let Some(l) = lines.iter().find(|l| l.contains("content in")) {
            raw.push_str(&format!("run {run}: {l}\n"));
            if let Some(ms) = l
                .split("content in ")
                .nth(1)
                .and_then(|t| t.split(' ').next())
                .and_then(|t| t.parse().ok())
            {
                content.push(ms);
            }
        }
    }
    r.raw("Launches", &raw);
    r.row(
        "Cold launch, content (from process start)",
        range(&mut content, "ms"),
    );
    let (want, wait) = if o.minute {
        ("bench cpu", 75)
    } else {
        ("memory after load", 15)
    };
    println!("Measuring memory...");
    let lines = launch_ios(iphone, id, &[want], Duration::from_secs(wait))?;
    for l in &lines {
        if let Some(v) = l.split("memory after load ").nth(1) {
            r.row("Memory (footprint) 5 s after launch", v.trim().to_string());
        }
        if let Some(v) = l.split("bench ").nth(1).filter(|_| l.contains("bench cpu")) {
            r.row("CPU and memory over 60 s", v.trim().to_string());
        }
    }
    r.raw("Console with TWILA_BENCH=1", &lines.join("\n"));
    Ok(r)
}

/// Launch the app fresh with TWILA_BENCH=1 and collect its console lines
/// until one contains any of `until`, or `limit` passes; then stop it.
fn launch_ios(
    iphone: Option<&str>,
    id: &str,
    until: &[&str],
    limit: Duration,
) -> Result<Vec<String>, String> {
    let mut cmd = Command::new("xcrun");
    match iphone {
        Some(dev) => {
            cmd.args([
                "devicectl",
                "device",
                "process",
                "launch",
                "--console",
                "--terminate-existing",
                "--environment-variables",
                "{\"TWILA_BENCH\":\"1\"}",
                "--device",
                dev,
                id,
            ]);
        }
        None => {
            let _ = Command::new("xcrun")
                .args(["simctl", "terminate", "booted", id])
                .output();
            std::thread::sleep(Duration::from_millis(500));
            cmd.args(["simctl", "launch", "--console-pty", "booted", id])
                .env("SIMCTL_CHILD_TWILA_BENCH", "1");
        }
    }
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "`xcrun` isn't there: install Xcode".to_string())?;
    let stdout = child.stdout.take().expect("piped");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let start = Instant::now();
    let mut lines = Vec::new();
    while let Some(left) = limit.checked_sub(start.elapsed()) {
        match rx.recv_timeout(left) {
            Ok(l) => {
                let done = until.iter().any(|u| l.contains(u));
                lines.push(l.trim_end().to_string());
                if done {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if iphone.is_none() {
        let _ = Command::new("xcrun")
            .args(["simctl", "terminate", "booted", id])
            .output();
    }
    std::thread::sleep(Duration::from_secs(1));
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fully_drawn() {
        let l = "12-08 22:46:58.388 537 553 I ActivityTaskManager: Fully drawn dev.twila.app.chat/.MainActivity: +1s675ms";
        assert_eq!(fully_drawn_ms(l), Some(1675.0));
        assert_eq!(fully_drawn_ms("Fully drawn x/.A: +142ms"), Some(142.0));
        assert_eq!(fully_drawn_ms("nothing"), None);
    }

    #[test]
    fn reads_total_pss() {
        assert_eq!(
            total_pss_kb("  TOTAL PSS:    29700            TOTAL RSS:   120000"),
            Some(29700)
        );
        assert_eq!(total_pss_kb("        TOTAL    29701    20000"), Some(29701));
    }

    #[test]
    fn medians() {
        assert_eq!(range(&mut [3.0, 1.0, 2.0], "ms"), "2 ms (1-3, 3 runs)");
        assert_eq!(range(&mut [], "ms"), "not measured");
    }
}
