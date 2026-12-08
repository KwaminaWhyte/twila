//! `twila doctor`: checks the tools Twila needs to build for Android and iOS.

use std::path::{Path, PathBuf};

use crate::probe::{Os, Probe};

/// Rust targets for Android phones: 64-bit and 32-bit ARM (ADR-010).
pub const ANDROID_TARGETS: &[&str] = &["aarch64-linux-android", "armv7-linux-androideabi"];
/// Rust targets for iPhones and the simulator on Apple silicon.
pub const IOS_TARGETS: &[&str] = &["aarch64-apple-ios", "aarch64-apple-ios-sim"];
/// Oldest JDK the Android Gradle plugin accepts.
pub const MIN_JDK: u32 = 17;
/// NDK suggested in fix hints when none is installed (r27, a long-term support release).
pub const SUGGESTED_NDK: &str = "27.1.12297006";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Rust,
    Android,
    Ios,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Rust => "Rust",
            Group::Android => "Android",
            Group::Ios => "iOS",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Group::Rust => "rust",
            Group::Android => "android",
            Group::Ios => "ios",
        }
    }
}

#[derive(Debug)]
pub struct Check {
    pub group: Group,
    /// Short name of the tool, shown on the ✓/✗ line.
    pub label: &'static str,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub enum Outcome {
    Ok { detail: String },
    Fail(Problem),
    Skipped { reason: String },
}

/// A failed check, shaped like every Twila error (docs/04 §1).
#[derive(Debug)]
pub struct Problem {
    pub code: &'static str,
    /// What went wrong, in plain words.
    pub headline: String,
    /// One sentence, only when the headline isn't enough.
    pub why: Option<String>,
    /// What to do, in words.
    pub help: String,
    /// The exact commands to run, in order.
    pub commands: Vec<String>,
}

impl Check {
    fn ok(group: Group, label: &'static str, detail: impl Into<String>) -> Check {
        Check {
            group,
            label,
            outcome: Outcome::Ok {
                detail: detail.into(),
            },
        }
    }

    fn fail(group: Group, label: &'static str, problem: Problem) -> Check {
        Check {
            group,
            label,
            outcome: Outcome::Fail(problem),
        }
    }

    fn skipped(group: Group, label: &'static str, reason: impl Into<String>) -> Check {
        Check {
            group,
            label,
            outcome: Outcome::Skipped {
                reason: reason.into(),
            },
        }
    }

    pub fn is_fail(&self) -> bool {
        matches!(self.outcome, Outcome::Fail(_))
    }
}

/// Runs every check, in the order they're shown.
pub fn run_checks(p: &dyn Probe) -> Vec<Check> {
    let mut checks = Vec::new();

    // Rust. When a tool is missing, checks that need it are skipped rather than
    // failed, so one root cause gives one error (docs/04 §2).
    let rustc = tool_version(p, "rustc", 1);
    let cargo = tool_version(p, "cargo", 1);
    let rustup = tool_version(p, "rustup", 1);
    if rustc.is_none() && cargo.is_none() && rustup.is_none() {
        checks.push(Check::fail(Group::Rust, "Rust", rust_missing("Rust")));
    } else {
        for (label, version) in [("rustc", &rustc), ("cargo", &cargo), ("rustup", &rustup)] {
            checks.push(match version {
                Some(v) => Check::ok(Group::Rust, label, v),
                None => Check::fail(Group::Rust, label, rust_missing(&format!("`{label}`"))),
            });
        }
    }
    let mut target_groups = vec![(
        "Android targets",
        ANDROID_TARGETS,
        "Android phones",
        "the targets for 64-bit and 32-bit ARM phones",
    )];
    if p.os() == Os::Mac {
        target_groups.push((
            "iOS targets",
            IOS_TARGETS,
            "iPhones",
            "the targets for iPhones and the iOS simulator",
        ));
    }
    for (label, wanted, devices, what) in target_groups {
        checks.push(match rustup {
            Some(_) => targets_check(
                label,
                wanted,
                installed_targets(p).as_deref(),
                devices,
                what,
            ),
            None => Check::skipped(Group::Rust, label, "needs rustup"),
        });
    }

    // Android
    checks.push(check_jdk(p));
    let sdk = find_sdk(p);
    checks.push(check_sdk(p, sdk.as_ref()));
    checks.push(check_ndk(p, sdk.as_ref()));
    // cargo-ndk 4 answers only as a cargo subcommand.
    let ndk_version = p
        .run("cargo", &["ndk", "--version"])
        .filter(|o| o.success)
        .and_then(|o| {
            Some(
                o.stdout
                    .lines()
                    .next()?
                    .split_whitespace()
                    .nth(1)?
                    .to_string(),
            )
        });
    checks.push(match (&cargo, ndk_version) {
        (None, _) => Check::skipped(Group::Android, "cargo-ndk", "needs cargo"),
        (Some(_), Some(v)) => Check::ok(Group::Android, "cargo-ndk", v),
        (Some(_), None) => Check::fail(
            Group::Android,
            "cargo-ndk",
            Problem {
                code: "E0703",
                headline: "cargo-ndk isn't installed".into(),
                why: Some("Twila uses it to build your app's native code for Android.".into()),
                help: "install it with cargo".into(),
                commands: vec!["cargo install cargo-ndk".into()],
            },
        ),
    });

    // iOS
    let xcode = check_xcode(p);
    let xcode_ok = matches!(xcode.outcome, Outcome::Ok { .. });
    checks.push(xcode);
    checks.push(check_signing(p, xcode_ok));
    checks
}

/// Runs `<program> --version` and returns the whitespace-separated word at `index`
/// of the first line (`rustc 1.99.0 (...)` → `1.99.0`).
fn tool_version(p: &dyn Probe, program: &str, index: usize) -> Option<String> {
    let out = p.run(program, &["--version"])?;
    if !out.success {
        return None;
    }
    let line = out.stdout.lines().next()?;
    let word = line.split_whitespace().nth(index)?;
    Some(word.to_string())
}

fn rust_missing(tool: &str) -> Problem {
    Problem {
        code: "E0701",
        headline: format!("{tool} isn't installed"),
        why: Some("Twila compiles your app to native code with Rust.".into()),
        help: "install Rust with rustup, then open a new terminal".into(),
        commands: vec!["curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh".into()],
    }
}

fn installed_targets(p: &dyn Probe) -> Option<Vec<String>> {
    let out = p.run("rustup", &["target", "list", "--installed"])?;
    if !out.success {
        return None;
    }
    Some(out.stdout.lines().map(|l| l.trim().to_string()).collect())
}

fn targets_check(
    label: &'static str,
    wanted: &[&str],
    installed: Option<&[String]>,
    devices: &str,
    what: &str,
) -> Check {
    let missing: Vec<&str> = match installed {
        Some(list) => wanted
            .iter()
            .copied()
            .filter(|t| !list.iter().any(|i| i == t))
            .collect(),
        None => wanted.to_vec(),
    };
    if missing.is_empty() {
        return Check::ok(Group::Rust, label, wanted.join(", "));
    }
    let why = match installed {
        Some(_) => format!("Missing: {}.", missing.join(", ")),
        None => "Twila couldn't list the installed targets because rustup isn't working.".into(),
    };
    Check::fail(
        Group::Rust,
        label,
        Problem {
            code: "E0702",
            headline: format!("Rust can't build for {devices} yet"),
            why: Some(why),
            help: format!("add {what}"),
            commands: vec![format!("rustup target add {}", missing.join(" "))],
        },
    )
}

/// Major version from `java -version` output: `"17.0.2"` → 17, `"1.8.0_392"` → 8.
pub fn java_major(text: &str) -> Option<u32> {
    let start = text.find("version \"")? + "version \"".len();
    let rest = &text[start..];
    let version = &rest[..rest.find('"')?];
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn jdk_install_commands(os: Os) -> Vec<String> {
    match os {
        Os::Mac => vec![
            format!("brew install --cask zulu@{MIN_JDK}"),
            format!("export JAVA_HOME=$(/usr/libexec/java_home -v {MIN_JDK})"),
        ],
        Os::Linux => vec![format!("sudo apt install openjdk-{MIN_JDK}-jdk")],
        Os::Windows => vec![format!(
            "winget install EclipseAdoptium.Temurin.{MIN_JDK}.JDK"
        )],
    }
}

fn check_jdk(p: &dyn Probe) -> Check {
    let label = "JDK";
    let (java, source) = match p.env("JAVA_HOME") {
        Some(home) => {
            let bin = Path::new(&home).join("bin").join(exe(p, "java"));
            if !p.is_file(&bin) {
                return Check::fail(
                    Group::Android,
                    label,
                    Problem {
                        code: "E0704",
                        headline: "`JAVA_HOME` points to a folder with no Java in it".into(),
                        why: Some(format!(
                            "`JAVA_HOME` is `{home}`, but `{}` doesn't exist.",
                            show(p, &bin)
                        )),
                        help: format!(
                            "point `JAVA_HOME` at a JDK {MIN_JDK} or newer, or install one"
                        ),
                        commands: jdk_install_commands(p.os()),
                    },
                );
            }
            (bin.to_string_lossy().into_owned(), "JAVA_HOME")
        }
        None => ("java".to_string(), "PATH"),
    };
    let major = p
        .run(&java, &["-version"])
        .filter(|o| o.success)
        .and_then(|o| java_major(&o.text()));
    match major {
        Some(v) if v >= MIN_JDK => Check::ok(Group::Android, label, format!("{v} (from {source})")),
        Some(v) => Check::fail(
            Group::Android,
            label,
            Problem {
                code: "E0704",
                headline: format!("Java {v} is too old to build Android apps"),
                why: Some(format!(
                    "The Android build tools need JDK {MIN_JDK} or newer."
                )),
                help: format!("install JDK {MIN_JDK} and point `JAVA_HOME` at it"),
                commands: jdk_install_commands(p.os()),
            },
        ),
        None => Check::fail(
            Group::Android,
            label,
            Problem {
                code: "E0704",
                headline: "Twila can't find a Java JDK".into(),
                why: Some("The Android build tools (Gradle) run on Java.".into()),
                help: format!("install JDK {MIN_JDK} and point `JAVA_HOME` at it"),
                commands: jdk_install_commands(p.os()),
            },
        ),
    }
}

/// Where the Android SDK is, and how Twila found it.
pub struct Sdk {
    pub path: PathBuf,
    pub source: &'static str,
}

fn default_sdk_path(p: &dyn Probe) -> Option<PathBuf> {
    match p.os() {
        Os::Mac => p.home().map(|h| h.join("Library/Android/sdk")),
        Os::Linux => p.home().map(|h| h.join("Android/Sdk")),
        Os::Windows => p
            .env("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("Android").join("Sdk")),
    }
}

fn find_sdk(p: &dyn Probe) -> Option<Sdk> {
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = p.env(var) {
            let path = PathBuf::from(v);
            if p.is_dir(&path) {
                return Some(Sdk { path, source: var });
            }
        }
    }
    let path = default_sdk_path(p)?;
    p.is_dir(&path).then_some(Sdk {
        path,
        source: "default location",
    })
}

fn sdkmanager(p: &dyn Probe, sdk: Option<&Sdk>) -> String {
    match sdk {
        Some(sdk) => {
            let bin = sdk
                .path
                .join("cmdline-tools/latest/bin")
                .join(exe(p, "sdkmanager"));
            show(p, &bin)
        }
        None => "sdkmanager".into(),
    }
}

fn check_sdk(p: &dyn Probe, sdk: Option<&Sdk>) -> Check {
    let label = "Android SDK";
    let Some(sdk) = sdk else {
        let default = default_sdk_path(p);
        let expected = default
            .as_ref()
            .map(|d| show(p, d))
            .unwrap_or_else(|| "the default location".into());
        let export = default
            .as_ref()
            .map(|d| shell_path(p, d))
            .unwrap_or_else(|| "/path/to/Android/sdk".into());
        let why = match p.env("ANDROID_HOME") {
            Some(v) => format!("`ANDROID_HOME` is `{v}`, but that folder doesn't exist."),
            None => format!("`ANDROID_HOME` isn't set and there's no SDK in {expected}."),
        };
        return Check::fail(
            Group::Android,
            label,
            Problem {
                code: "E0705",
                headline: "Twila can't find the Android SDK".into(),
                why: Some(why),
                help: "install Android Studio (https://developer.android.com/studio), open it once so it downloads the SDK, then set `ANDROID_HOME`".into(),
                commands: vec![format!("export ANDROID_HOME=\"{export}\"")],
            },
        );
    };
    let adb = sdk.path.join("platform-tools").join(exe(p, "adb"));
    if !p.is_file(&adb) {
        return Check::fail(
            Group::Android,
            label,
            Problem {
                code: "E0705",
                headline: "the Android SDK is missing platform-tools".into(),
                why: Some(
                    "Twila needs `adb` from platform-tools to install apps on a phone.".into(),
                ),
                help: "install platform-tools with the SDK manager".into(),
                commands: vec![format!(
                    "{} --install platform-tools",
                    sdkmanager(p, Some(sdk))
                )],
            },
        );
    }
    let note = if sdk.source == "default location" {
        " (default location; `ANDROID_HOME` isn't set)".to_string()
    } else {
        format!(" (from {})", sdk.source)
    };
    Check::ok(
        Group::Android,
        label,
        format!("{}{note}", show(p, &sdk.path)),
    )
}

/// `Pkg.Revision` from an NDK's `source.properties`.
fn ndk_version(p: &dyn Probe, dir: &Path) -> Option<String> {
    let props = p.read_to_string(&dir.join("source.properties"))?;
    props.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        (key.trim() == "Pkg.Revision").then(|| value.trim().to_string())
    })
}

/// Compares dotted version strings numerically (`27.10` > `27.9`).
fn version_key(v: &str) -> Vec<u64> {
    v.split(['.', '-']).filter_map(|s| s.parse().ok()).collect()
}

fn check_ndk(p: &dyn Probe, sdk: Option<&Sdk>) -> Check {
    let label = "Android NDK";
    for var in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"] {
        if let Some(v) = p.env(var) {
            let dir = PathBuf::from(&v);
            return match ndk_version(p, &dir) {
                Some(ver) => Check::ok(Group::Android, label, format!("{ver} (from {var})")),
                None => Check::fail(
                    Group::Android,
                    label,
                    Problem {
                        code: "E0706",
                        headline: format!("`{var}` doesn't point to an Android NDK"),
                        why: Some(format!("`{var}` is `{v}`, but there's no NDK there.")),
                        help: format!(
                            "unset `{var}` so Twila uses the newest NDK in your SDK, or point it at one"
                        ),
                        commands: vec![format!("unset {var}")],
                    },
                ),
            };
        }
    }
    if let Some(sdk) = sdk {
        let ndk_dir = sdk.path.join("ndk");
        let newest = p
            .list_dir(&ndk_dir)
            .into_iter()
            .filter_map(|name| ndk_version(p, &ndk_dir.join(&name)))
            .max_by_key(|v| version_key(v));
        if let Some(ver) = newest {
            return Check::ok(
                Group::Android,
                label,
                format!(
                    "{ver} (newest in {}; `ANDROID_NDK_HOME` isn't set)",
                    show(p, &ndk_dir)
                ),
            );
        }
    }
    Check::fail(
        Group::Android,
        label,
        Problem {
            code: "E0706",
            headline: "Twila can't find the Android NDK".into(),
            why: Some("It compiles your app's native code for Android phones.".into()),
            help: "install it with the SDK manager".into(),
            commands: vec![format!(
                "{} --install \"ndk;{SUGGESTED_NDK}\"",
                sdkmanager(p, sdk)
            )],
        },
    )
}

const XCODE_APP: &str = "/Applications/Xcode.app/Contents/Developer";

/// A development certificate in the keychain, which `twila build ios` and
/// the dev host on an iPhone sign with. Revoked ones are listed, but don't sign.
fn check_signing(p: &dyn Probe, xcode_ok: bool) -> Check {
    let label = "Signing";
    if p.os() != Os::Mac {
        return Check::skipped(Group::Ios, label, "iOS builds need a Mac");
    }
    if !xcode_ok {
        return Check::skipped(Group::Ios, label, "needs Xcode");
    }
    let text = p
        .run("security", &["find-identity", "-v", "-p", "codesigning"])
        .map(|o| o.stdout)
        .unwrap_or_default();
    let dev: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("\"Apple Development:"))
        .collect();
    let valid = dev.iter().filter(|l| !l.contains("CSSMERR_")).count();
    if valid > 0 {
        let n = if valid == 1 {
            "1 Apple Development certificate".to_string()
        } else {
            format!("{valid} Apple Development certificates")
        };
        return Check::ok(Group::Ios, label, n);
    }
    let headline = if dev.is_empty() {
        "there's no Apple Development certificate to sign iPhone builds with"
    } else {
        "your Apple Development certificates are revoked or expired"
    };
    Check::fail(
        Group::Ios,
        label,
        Problem {
            code: "E0708",
            headline: headline.into(),
            why: Some(
                "An iPhone only runs apps signed by a developer it trusts; the simulator needs no signing."
                    .into(),
            ),
            help: "in Xcode > Settings > Accounts, add your Apple ID, then Manage Certificates > + > Apple Development".into(),
            commands: vec!["open -a Xcode".into()],
        },
    )
}

fn check_xcode(p: &dyn Probe) -> Check {
    let label = "Xcode";
    if p.os() != Os::Mac {
        return Check::skipped(Group::Ios, label, "iOS builds need a Mac");
    }
    let out = p.run("xcodebuild", &["-version"]);
    if let Some(out) = out.as_ref().filter(|o| o.success) {
        let mut lines = out.stdout.lines();
        let version = lines
            .next()
            .unwrap_or("")
            .trim_start_matches("Xcode ")
            .trim();
        let build = lines
            .next()
            .unwrap_or("")
            .trim_start_matches("Build version ")
            .trim();
        let detail = if build.is_empty() {
            version.to_string()
        } else {
            format!("{version} ({build})")
        };
        return Check::ok(Group::Ios, label, detail);
    }
    let text = out.map(|o| o.text()).unwrap_or_default();
    let problem = if text.contains("command line tools instance") {
        Problem {
            code: "E0707",
            headline: "the Command Line Tools are selected instead of Xcode".into(),
            why: Some("Building for iPhone needs the full Xcode app.".into()),
            help: "if Xcode is installed, select it".into(),
            commands: vec![format!("sudo xcode-select --switch {XCODE_APP}")],
        }
    } else if text.contains("license") {
        Problem {
            code: "E0707",
            headline: "the Xcode license hasn't been accepted".into(),
            why: None,
            help: "accept it once".into(),
            commands: vec!["sudo xcodebuild -license accept".into()],
        }
    } else {
        Problem {
            code: "E0707",
            headline: "Xcode isn't installed".into(),
            why: Some("Building for iPhone needs the full Xcode app.".into()),
            help: "install Xcode from the Mac App Store, then select it".into(),
            commands: vec![
                "open \"macappstore://apps.apple.com/app/id497799835\"".into(),
                format!("sudo xcode-select --switch {XCODE_APP}"),
            ],
        }
    };
    Check::fail(Group::Ios, label, problem)
}

fn exe(p: &dyn Probe, name: &str) -> String {
    if p.os() == Os::Windows {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// A path for display, with the home folder shortened to `~`.
fn show(p: &dyn Probe, path: &Path) -> String {
    if let Some(home) = p.home()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return Path::new("~").join(rest).to_string_lossy().into_owned();
    }
    path.to_string_lossy().into_owned()
}

/// A path for a shell command inside double quotes, with the home folder as `$HOME`.
fn shell_path(p: &dyn Probe, path: &Path) -> String {
    if let Some(home) = p.home()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return format!("$HOME/{}", rest.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}
