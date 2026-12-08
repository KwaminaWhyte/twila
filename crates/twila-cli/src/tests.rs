//! `twila doctor` on fake machines. Output is compared with snapshots in
//! `tests/diagnostics/doctor/`. To accept new output: `UPDATE_SNAPSHOTS=1 cargo test`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Snapshots stay put across releases: they don't show the real version.
const VERSION: &str = "0.0.0";
use crate::doctor::{self, Outcome};
use crate::probe::{Os, Output, Probe};
use crate::render::{self, Style};
use twila_diagnostics::explain;

const HOME: &str = "/Users/ama";
const SDK: &str = "/Users/ama/Library/Android/sdk";

#[derive(Default)]
struct Fake {
    os: Option<Os>,
    commands: HashMap<String, Output>,
    env: HashMap<String, String>,
    files: HashMap<PathBuf, String>,
    dirs: HashSet<PathBuf>,
}

impl Fake {
    fn new(os: Os) -> Fake {
        Fake {
            os: Some(os),
            ..Fake::default()
        }
    }

    fn cmd(mut self, line: &str, success: bool, stdout: &str, stderr: &str) -> Fake {
        self.commands.insert(
            line.to_string(),
            Output {
                success,
                stdout: stdout.into(),
                stderr: stderr.into(),
            },
        );
        self
    }

    fn env(mut self, key: &str, value: &str) -> Fake {
        self.env.insert(key.into(), value.into());
        self
    }

    fn file(mut self, path: &str, contents: &str) -> Fake {
        let path = PathBuf::from(path);
        let mut parent = path.parent();
        while let Some(dir) = parent {
            self.dirs.insert(dir.to_path_buf());
            parent = dir.parent();
        }
        self.files.insert(path, contents.into());
        self
    }

    fn rust(self, targets: &str) -> Fake {
        self.cmd(
            "rustc --version",
            true,
            "rustc 1.99.0 (b940084d7 2026-09-28)\n",
            "",
        )
        .cmd(
            "cargo --version",
            true,
            "cargo 1.99.0 (5f94df478 2026-08-27)\n",
            "",
        )
        .cmd(
            "rustup --version",
            true,
            "rustup 1.29.1 (d95a37b6a 2026-08-13)\n",
            "",
        )
        .cmd("rustup target list --installed", true, targets, "")
    }

    fn jdk(self, home: &str, version: &str) -> Fake {
        let java = format!("{home}/bin/java");
        let out = format!("openjdk version \"{version}\" 2026-11-17 LTS\n");
        self.env("JAVA_HOME", home)
            .file(&java, "")
            .cmd(&format!("{java} -version"), true, "", &out)
    }

    fn sdk(self) -> Fake {
        self.file(&format!("{SDK}/platform-tools/adb"), "")
    }

    fn ndk(self, version: &str) -> Fake {
        self.file(
            &format!("{SDK}/ndk/{version}/source.properties"),
            &format!("Pkg.Desc = Android NDK\nPkg.Revision = {version}\n"),
        )
    }

    fn cargo_ndk(self) -> Fake {
        self.cmd("cargo ndk --version", true, "cargo-ndk 4.1.2\n", "")
    }

    fn signing(self, identities: &str) -> Fake {
        self.cmd(
            "security find-identity -v -p codesigning",
            true,
            identities,
            "",
        )
    }

    fn xcode(self) -> Fake {
        self.cmd(
            "xcodebuild -version",
            true,
            "Xcode 27.2\nBuild version 27B52\n",
            "",
        )
    }
}

impl Probe for Fake {
    fn run(&self, program: &str, args: &[&str]) -> Option<Output> {
        let line = std::iter::once(program)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        self.commands.get(&line).cloned()
    }
    fn env(&self, key: &str) -> Option<String> {
        self.env.get(key).cloned()
    }
    fn is_file(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.contains(path)
    }
    fn read_to_string(&self, path: &Path) -> Option<String> {
        self.files.get(path).cloned()
    }
    fn list_dir(&self, path: &Path) -> Vec<String> {
        let children = self.dirs.iter().chain(self.files.keys());
        let mut names: Vec<String> = children
            .filter(|p| p.parent() == Some(path))
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        names.sort();
        names.dedup();
        names
    }
    fn os(&self) -> Os {
        self.os.unwrap_or(Os::Mac)
    }
    fn home(&self) -> Option<PathBuf> {
        Some(PathBuf::from(HOME))
    }
}

const ALL_TARGETS: &str = "aarch64-apple-darwin\naarch64-linux-android\narmv7-linux-androideabi\naarch64-apple-ios\naarch64-apple-ios-sim\n";

fn snapshot(name: &str, ext: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/diagnostics/doctor")
        .join(format!("{name}.{ext}"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "no snapshot at {}; run `UPDATE_SNAPSHOTS=1 cargo test` to create it",
            path.display()
        )
    });
    assert_eq!(
        expected, actual,
        "doctor output changed for `{name}.{ext}`; if that's intended, run `UPDATE_SNAPSHOTS=1 cargo test`"
    );
}

fn check_machine(name: &str, machine: &Fake) {
    let checks = doctor::run_checks(machine);
    snapshot(
        name,
        "txt",
        &render::text(&checks, VERSION, Style { color: false }),
    );
    snapshot(name, "json", &render::json(&checks, VERSION));
    // Every code doctor can print has an explanation.
    for check in &checks {
        if let Outcome::Fail(p) = &check.outcome {
            assert!(
                explain::lookup(p.code).is_some(),
                "{} has no explain entry",
                p.code
            );
            assert!(!p.commands.is_empty(), "{} has no fix command", p.code);
        }
    }
}

#[test]
fn mac_with_everything() {
    let m = Fake::new(Os::Mac)
        .rust(ALL_TARGETS)
        .jdk(
            "/Library/Java/JavaVirtualMachines/zulu-17.jdk/Contents/Home",
            "17.0.21.1",
        )
        .env("ANDROID_HOME", SDK)
        .sdk()
        .ndk("27.0.12077973")
        .ndk("27.1.12297006")
        .cargo_ndk()
        .xcode()
        .signing(
            "  1) 0A1B2C3D4E5F60718293A4B5C6D7E8F901234567 \"Apple Development: Ama Mensah (AB12CD34EF)\"\n     1 valid identities found\n",
        );
    check_machine("mac_with_everything", &m);
}

#[test]
fn mac_with_revoked_signing_certificate() {
    let m = Fake::new(Os::Mac)
        .rust(ALL_TARGETS)
        .jdk(
            "/Library/Java/JavaVirtualMachines/zulu-17.jdk/Contents/Home",
            "17.0.21.1",
        )
        .env("ANDROID_HOME", SDK)
        .sdk()
        .ndk("27.1.12297006")
        .cargo_ndk()
        .xcode()
        .signing(
            "  1) 0A1B2C3D4E5F60718293A4B5C6D7E8F901234567 \"Apple Development: Ama Mensah (AB12CD34EF)\" (CSSMERR_TP_CERT_REVOKED)\n     1 valid identities found\n",
        );
    check_machine("mac_with_revoked_signing_certificate", &m);
}

#[test]
fn mac_missing_phone_targets_and_cargo_ndk() {
    let m = Fake::new(Os::Mac)
        .rust("aarch64-apple-darwin\n")
        .jdk(
            "/Library/Java/JavaVirtualMachines/zulu-17.jdk/Contents/Home",
            "17.0.21.1",
        )
        .env("ANDROID_HOME", SDK)
        .sdk()
        .ndk("27.1.12297006")
        .xcode();
    check_machine("mac_missing_phone_targets_and_cargo_ndk", &m);
}

#[test]
fn fresh_mac() {
    let m = Fake::new(Os::Mac).cmd(
        "xcodebuild -version",
        false,
        "",
        "xcode-select: error: tool 'xcodebuild' requires Xcode, but active developer directory '/Library/Developer/CommandLineTools' is a command line tools instance\n",
    );
    check_machine("fresh_mac", &m);
}

#[test]
fn linux_old_java_and_broken_env() {
    let m = Fake::new(Os::Linux)
        .rust("x86_64-unknown-linux-gnu\naarch64-linux-android\n")
        .jdk("/usr/lib/jvm/java-11", "11.0.22")
        .env("ANDROID_HOME", "/opt/android")
        .file("/opt/android/platform-tools/adb", "")
        .env("ANDROID_NDK_HOME", "/opt/ndk-missing")
        .cargo_ndk();
    check_machine("linux_old_java_and_broken_env", &m);
}

#[test]
fn mac_sdk_without_platform_tools_and_bad_java_home() {
    let m = Fake::new(Os::Mac)
        .rust(ALL_TARGETS)
        .env("JAVA_HOME", "/Library/Java/gone")
        .file(&format!("{SDK}/platforms/android-36/android.jar"), "")
        .cargo_ndk()
        .cmd(
            "xcodebuild -version",
            false,
            "",
            "You have not agreed to the Xcode license agreements.\n",
        );
    check_machine("mac_sdk_without_platform_tools_and_bad_java_home", &m);
}

#[test]
fn java_versions() {
    assert_eq!(
        doctor::java_major("openjdk version \"17.0.21.1\" 2026"),
        Some(17)
    );
    assert_eq!(doctor::java_major("java version \"1.8.0_392\""), Some(8));
    assert_eq!(
        doctor::java_major("openjdk version \"21\" 2023-09-19"),
        Some(21)
    );
    assert_eq!(doctor::java_major("openjdk version \"25-ea\""), Some(25));
    assert_eq!(doctor::java_major("Unable to locate a Java Runtime."), None);
}

#[test]
fn json_strings_are_escaped() {
    assert_eq!(render::q("a \"b\"\n\\"), r#""a \"b\"\n\\""#);
}
