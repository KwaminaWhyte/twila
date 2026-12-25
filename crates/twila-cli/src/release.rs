//! What `twila build android` and `twila build ios` share: one build at a
//! time, and what a failed tool's message shows.

use std::fmt::Write as _;
use std::fs::File;
use std::path::Path;
use std::process::Command;

use rustix::fs::{FlockOperation, flock};
use rustix::io::Errno;

/// Held while a release build runs. Dropping it, or the process ending in
/// any way, lets the next build start.
pub struct Turn {
    _file: File,
}

/// Wait for any other release build with this install to finish.
///
/// They share Cargo's target folder, where every app's library has the same
/// name, and the Android host's Gradle build folder. Two at once could put
/// one app's code in the other's package, or fail on files the other is
/// writing.
pub fn wait_for_turn(home: &Path) -> Result<Turn, String> {
    let dir = home.join("target");
    let path = dir.join("twila-build.lock");
    let cant = |e: &dyn std::fmt::Display| format!("can't lock `{}`: {e}", path.display());
    std::fs::create_dir_all(&dir).map_err(|e| cant(&e))?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| cant(&e))?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => return Ok(Turn { _file: file }),
        Err(Errno::WOULDBLOCK) => {}
        Err(e) => return Err(cant(&e)),
    }
    println!("Another `twila build` is running: waiting for it to finish...");
    loop {
        match flock(&file, FlockOperation::LockExclusive) {
            Ok(()) => return Ok(Turn { _file: file }),
            Err(Errno::INTR) => {}
            Err(e) => return Err(cant(&e)),
        }
    }
}

/// The command as an error message shows it, to run again by hand. Values
/// of variables that hold secrets are left out: messages end up in logs.
pub fn shown(cmd: &Command) -> String {
    let mut s = String::new();
    if let Some(d) = cmd.get_current_dir() {
        let _ = write!(s, "cd {d:?} && ");
    }
    for (name, value) in cmd.get_envs() {
        let (name, Some(value)) = (name.to_string_lossy(), value) else {
            continue;
        };
        let _ = if is_secret(&name) {
            write!(s, "{name}=<hidden> ")
        } else {
            write!(s, "{name}={value:?} ")
        };
    }
    let _ = write!(s, "{:?}", cmd.get_program());
    for a in cmd.get_args() {
        let _ = write!(s, " {a:?}");
    }
    s
}

fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["PASSWORD", "PASSPHRASE", "SECRET", "TOKEN", "KEY"]
        .iter()
        .any(|w| name.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn a_failed_command_hides_its_secrets() {
        let mut cmd = Command::new("./gradlew");
        cmd.current_dir("/tmp/my app")
            .args([":app:bundleRelease", "-q"])
            .env("TWILA_KEYSTORE_PASSWORD", "hunter2")
            .env("SHOP_API_KEY", "k-123")
            .env("CARGO_TARGET_DIR", "/tmp/t");
        let s = shown(&cmd);
        assert!(!s.contains("hunter2") && !s.contains("k-123"), "{s}");
        assert!(s.contains("TWILA_KEYSTORE_PASSWORD=<hidden>"), "{s}");
        assert!(s.starts_with("cd \"/tmp/my app\" && "), "{s}");
        assert!(s.contains("CARGO_TARGET_DIR=\"/tmp/t\""), "{s}");
        assert!(
            s.ends_with("\"./gradlew\" \":app:bundleRelease\" \"-q\""),
            "{s}"
        );
    }

    #[test]
    fn a_second_build_waits_for_the_first() {
        let home = std::env::temp_dir().join(format!("twila-turn-{}", std::process::id()));
        let first = wait_for_turn(&home).unwrap();
        let (tell, told) = channel();
        let there = home.clone();
        let second = std::thread::spawn(move || {
            let turn = wait_for_turn(&there).unwrap();
            tell.send(()).unwrap();
            drop(turn);
        });
        assert!(
            told.recv_timeout(Duration::from_millis(300)).is_err(),
            "the second started while the first was running"
        );
        drop(first);
        told.recv_timeout(Duration::from_secs(10)).unwrap();
        second.join().unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }
}
