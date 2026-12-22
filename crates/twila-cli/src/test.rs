//! `twila test`: runs the `test` blocks in `.twl` files on the headless host,
//! or with `--ios` / `--android` on a phone: the test code runs here and
//! drives the app on the phone's dev host, as `twila drive` would.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use twila_runtime::Mock;
use twila_runtime::testing::{Device, TestResult, run_tests, run_tests_on};
use twila_vm::bytecode::Module;

use crate::build::build_all;
use crate::check::normalize;
use crate::run::Target;
use crate::session::request;

/// A file's whole path, to tell it by: an app's files are found relative to
/// this folder, and an editor names one by its full path.
fn whole(p: &Path) -> PathBuf {
    normalize(&std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()))
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut roots = Vec::new();
    let mut mock_file = None;
    let mut only = None;
    let mut target = None;
    let update = args.contains(&"--update");
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--mocks" | "--filter" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("error: `{}` needs a value", args[i]);
                    return ExitCode::FAILURE;
                };
                if args[i] == "--mocks" {
                    mock_file = Some(PathBuf::from(v));
                } else {
                    only = Some(v.to_string());
                }
                i += 1;
            }
            "--ios" => {
                target = Some(Target::Ios {
                    simulator: args.contains(&"--simulator"),
                })
            }
            "--android" => target = Some(Target::Android),
            "--update" => {}
            "--simulator" if args.contains(&"--ios") => {}
            a if a.starts_with('-') => {
                return crate::help::unknown_flag(
                    "test",
                    a,
                    &[
                        "--filter",
                        "--mocks",
                        "--update",
                        "--ios",
                        "--simulator",
                        "--android",
                    ],
                );
            }
            a => roots.push(a),
        }
        i += 1;
    }
    if roots.is_empty() {
        roots.push(".");
    }
    let files = match crate::check::gather(&roots) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    if files.all.is_empty() {
        eprintln!("{}", crate::check::no_files(&roots));
        return ExitCode::FAILURE;
    }
    let named: std::collections::HashSet<PathBuf> = files.named.iter().map(|f| whole(f)).collect();

    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    // Each app with the files it imports: a screen's tests run in its app.
    let programs = crate::check::programs(&files.all);
    let apps = crate::check::app_folders(&programs);
    for program in programs {
        let file = &program[0];
        let mut b = match build_all(&program, color) {
            Ok(b) => b,
            // The app's own tests don't wait for a file it doesn't use,
            // unless that file was asked for by name.
            Err(_)
                if crate::check::is_left_over(&program, &apps)
                    && !program
                        .iter()
                        .any(|f| roots.iter().any(|r| whole(Path::new(r)) == whole(f))) =>
            {
                eprintln!(
                    "skipped {}: it doesn't check, and the app doesn't use it (`twila check` says more)",
                    file.display()
                );
                continue;
            }
            Err(e) => {
                eprint!("{e}");
                return ExitCode::FAILURE;
            }
        };
        // Only the tests in the files asked for; all of them for an app
        // asked for by its entry file.
        if !program.iter().any(|f| named.contains(&whole(f))) {
            b.module
                .program
                .tests
                .retain(|t| named.contains(&whole(Path::new(&t.file))));
        }
        if b.module.program.tests.is_empty() {
            continue;
        }
        // Tests grouped by file: the entry's first, then by path (a stable
        // sort keeps each file's own order).
        let entry = normalize(file);
        b.module
            .program
            .tests
            .sort_by_key(|t| (normalize(Path::new(&t.file)) != entry, t.file.clone()));
        let file = &entry;
        // Canned HTTP: `--mocks`, else `<app>.mocks.json` beside the file
        // and every file in `mocks/`.
        let files = match mock_file.as_deref() {
            Some(f) => vec![f.to_path_buf()],
            None => crate::build::mock_files(file),
        };
        let (ms, mock_json) = match crate::build::mocks_from(&files) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        // Name the files when any test isn't in the entry.
        let several = b
            .module
            .program
            .tests
            .iter()
            .any(|t| normalize(Path::new(&t.file)) != entry);
        let results = match target {
            None => {
                println!("{}", file.display());
                run_tests(Rc::new(b.module), &ms, only.as_deref())
            }
            Some(t) => {
                let json = mock_json;
                let place = match t {
                    Target::Android => "Android",
                    _ => "iOS",
                };
                println!("{} on {place}", file.display());
                match on_device(file, b.module, ms, json, t, only.as_deref()) {
                    Ok(r) => r,
                    Err(e) => {
                        eprint!("{e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
        };
        let dir = file.parent().unwrap_or(Path::new(""));
        let mut last = None;
        let platform = match target {
            None => "",
            Some(Target::Android) => ".android",
            Some(_) => ".ios",
        };
        for mut r in results {
            if r.failure.is_none() {
                r.failure = snapshots(&r, platform, update);
            }
            // With tests in several files, say which file each group is in.
            let pad = if several { "    " } else { "  " };
            if several && last.as_ref() != Some(&r.file) {
                let f = Path::new(&r.file);
                println!("  {}", f.strip_prefix(dir).unwrap_or(f).display());
                last = Some(r.file.clone());
            }
            match r.failure {
                None => {
                    passed += 1;
                    println!("{pad}✓ {} ({} ms)", r.name, r.ms);
                }
                Some(why) if why.contains(twila_runtime::testing::SKIPPED) => {
                    skipped += 1;
                    let why = why[why.find(twila_runtime::testing::SKIPPED).unwrap_or(0)..]
                        .lines()
                        .next()
                        .unwrap_or_default();
                    println!("{pad}○ {} ({why})", r.name);
                }
                Some(why) => {
                    failed += 1;
                    println!("{pad}✗ {}", r.name);
                    println!("{}", indent_failure(&why, &format!("{pad}  ")));
                }
            }
        }
    }
    let total = passed + failed + skipped;
    let skips = if skipped > 0 {
        format!(", {skipped} skipped")
    } else {
        String::new()
    };
    if total == 0 {
        // A filter that matches nothing is most likely a typo: say so,
        // and fail, so a script doesn't take it for a pass.
        if let Some(text) = &only {
            eprintln!("error: no test's name contains `{text}`");
            return ExitCode::FAILURE;
        }
        println!(
            "No tests yet. A test is a `test \"what it shows\" {{ ... }}` block in any .twl file: `twila docs --llm` has examples."
        );
        return ExitCode::SUCCESS;
    }
    if failed == 0 {
        println!("✓ {passed} passed{skips}");
        ExitCode::SUCCESS
    } else {
        println!("✗ {failed} failed, {passed} passed{skips}");
        ExitCode::FAILURE
    }
}

/// A failure's lines under its test, all at `pad`: what went wrong, "the
/// screen shows:" and "in test ..." lines, with the screen's tree two
/// columns further in, keeping its own nesting.
fn indent_failure(why: &str, pad: &str) -> String {
    let heading = |l: &str| {
        let t = l.trim();
        t.ends_with(':') || t.starts_with("in ")
    };
    let mut lines = why.lines();
    let first = lines.next().unwrap_or_default();
    let rest: Vec<&str> = lines.collect();
    let tree = rest
        .iter()
        .filter(|l| !l.trim().is_empty() && !heading(l))
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out = format!("{pad}{first}");
    for l in rest {
        out.push('\n');
        if l.trim().is_empty() {
            continue;
        }
        out.push_str(pad);
        if heading(l) {
            out.push_str(l.trim());
        } else {
            out.push_str("  ");
            out.push_str(&l[tree.min(l.len())..]);
        }
    }
    out
}

/// The dev host on a phone, reached through a `twila dev` session.
struct Phone {
    port: u16,
}

impl Device for Phone {
    fn drive(&mut self, args: &[&str]) -> Result<String, String> {
        match request(self.port, args)? {
            (true, text) => Ok(text),
            (false, text) => Err(text.trim_end().to_string()),
        }
    }
}

/// Run `module`'s tests on the phone: a session serves `file` to its dev
/// host, and each `launch(...)` starts the app over there.
fn on_device(
    file: &Path,
    module: Module,
    ms: Vec<Mock>,
    ms_json: String,
    target: Target,
    only: Option<&str>,
) -> Result<Vec<TestResult>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let path = file.to_path_buf();
    let server = std::thread::spawn(move || {
        match crate::run::open(path, ms, ms_json, Vec::new(), target, 7700, "dev") {
            Ok((mut s, listener, port)) => {
                // A stale host is this run's error, said once below.
                s.warn_stale = false;
                let _ = tx.send(Ok(port));
                s.serve(listener, false);
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        }
    });
    let port = rx
        .recv()
        .map_err(|_| "error: the dev session didn't start\n".to_string())??;
    let results =
        ready(port, target).map(|()| run_tests_on(Rc::new(module), &mut Phone { port }, only));
    let _ = request(port, &["stop"]);
    let _ = server.join();
    results.map_err(|e| format!("error: {}\n", e.trim_end()))
}

/// Wait for the session's dev host to connect and show the first screen.
fn ready(port: u16, target: Target) -> Result<(), String> {
    wait_for_host(port, target)?;
    // Connected: the first screen may still be coming.
    let start = Instant::now();
    loop {
        match request(port, &["tree"]) {
            Ok((true, _)) => return Ok(()),
            Ok((false, e)) if start.elapsed() > Duration::from_secs(30) => return Err(e),
            Err(e) => return Err(e),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

/// How long `twila test` waits for the dev host to start and connect: a
/// cold emulator or simulator can take a while.
const HOST_WAIT: Duration = Duration::from_secs(180);

/// Wait until the session's dev host connects, saying so while it takes
/// a while. A host built from other sources than this `twila` is an error.
fn wait_for_host(port: u16, target: Target) -> Result<(), String> {
    let start = Instant::now();
    let mut said = 0;
    loop {
        let state = crate::session::get(port, "/host")?;
        match state.split_once('\n') {
            Some(("stale", msg)) => return Err(msg.to_string()),
            _ if state == "connected" => {
                if said > 0 {
                    eprintln!("  connected after {} s", start.elapsed().as_secs());
                }
                return Ok(());
            }
            _ => {}
        }
        let waited = start.elapsed().as_secs();
        if waited >= HOST_WAIT.as_secs() {
            let fix = match target {
                Target::Android => {
                    "is the emulator or phone awake, with the Twila dev host installed (`adb shell am start -n dev.twila.devhost/.DevActivity` opens it)?"
                }
                _ => {
                    "is the simulator booted, with the Twila dev host installed (`xcrun simctl launch booted dev.twila.devhost` opens it)?"
                }
            };
            return Err(format!(
                "the dev host didn't connect within {} s: {fix}",
                HOST_WAIT.as_secs()
            ));
        }
        // Every 10 s after the first 5: the phone is starting, not stuck.
        if waited >= 5 && waited / 10 >= said {
            eprintln!("  waiting for the dev host to start and connect ({waited} s)");
            said = waited / 10 + 1;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Compare a passing test's `app.snapshot(name)`s with the files saved
/// beside its file, in `snapshots/<file>/<test> - <name>.txt` (`.ios.txt`,
/// `.android.txt` on a phone, whose lists show only the rows on screen).
/// A missing file, or `--update`, saves it. The first difference fails the
/// test.
fn snapshots(r: &TestResult, platform: &str, update: bool) -> Option<String> {
    let file = Path::new(&r.file);
    let stem = file.file_stem()?.to_string_lossy().into_owned();
    let folder = file.parent()?.join("snapshots").join(stem);
    let test: String = r
        .name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    for (name, screen) in &r.snapshots {
        let path = folder.join(format!("{test} - {name}{platform}.txt"));
        match std::fs::read_to_string(&path) {
            Ok(saved) if !update => {
                if saved != *screen {
                    return Some(format!(
                        "the screen isn't the snapshot \"{name}\" ({}):\n{}\n      (if this change is meant: `twila test --update`)",
                        path.display(),
                        first_difference(&saved, screen)
                    ));
                }
            }
            _ => {
                if let Err(e) =
                    std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, screen))
                {
                    return Some(format!("couldn't save the snapshot \"{name}\": {e}"));
                }
                println!("    saved snapshot {}", path.display());
            }
        }
    }
    None
}

/// The first line that differs, as it was and as it is.
fn first_difference(saved: &str, now: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (saved.lines().collect(), now.lines().collect());
    let at = (0..a.len().max(b.len()))
        .find(|i| a.get(*i) != b.get(*i))
        .unwrap_or(0);
    format!(
        "      line {}:\n      - {}\n      + {}",
        at + 1,
        a.get(at).map_or("(nothing)", |l| l.trim()),
        b.get(at).map_or("(nothing)", |l| l.trim())
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_failure_sits_under_its_test() {
        let why = "\"Done\" didn't show within 5 s\n    the screen shows:\n      App #1\n        Text #2\n  in test \"t\" (a.twl:3)";
        assert_eq!(
            super::indent_failure(why, "    "),
            "    \"Done\" didn't show within 5 s\n    the screen shows:\n      App #1\n        Text #2\n    in test \"t\" (a.twl:3)"
        );
    }
}
