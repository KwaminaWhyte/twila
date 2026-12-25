//! `twila build ios app.twl`: a release build for iPhone (ADR-003, ADR-009).
//!
//! Generates a native project under `build/ios/<app>/`: a Rust crate holding
//! the program (its module's bytes plus its functions compiled to Rust by
//! `twila-codegen-rust`), built for devices and the simulator into
//! `TwilaApp.xcframework`, and an Xcode project for the app that uses the
//! Twila host's Swift code. Then `xcodebuild` archives and exports an `.ipa`
//! signed by the given team, or builds for the simulator, and a size report
//! shows what each part costs.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use crate::android::{SQLITE_FLAGS, rel, twila_home, valid_id, write};
use crate::build::build_env;

const USAGE: &str = "\
Usage: twila build ios <app.twl> [--team TEAMID] [--simulator | --store | --upload] [--env staging] [--id com.example.app] [--out dir]

  Builds a release .ipa for iPhone, signed for development by your Apple
  Developer team (`--team`, or TWILA_TEAM), and reports its size. Xcode
  registers the app id and your devices the first time.
  `--simulator` builds for the iOS simulator instead (no signing) and
  installs it on the booted one.
  `--store` signs it for the App Store (a paid Developer Program team);
  `--upload` also sends it to App Store Connect for TestFlight, with the
  Apple account signed in to Xcode, or an API key: TWILA_ASC_KEY_ID and
  TWILA_ASC_ISSUER_ID (the .p8 file from ~/.appstoreconnect/private_keys,
  or TWILA_ASC_KEY_PATH).

  `--env` picks the environment from twila.toml's `[env]` tables
  (default: production); secrets come from environment variables or .env.

  `twila.toml` beside the app sets its name, id, version, icon and splash:
    [app]
    name = \"Todos\"
    id = \"com.example.todos\"
    version = \"1.0.0\"
    icon = \"icon.png\"    # square PNG, 1024 x 1024
    background = \"#0E5A43\"   # the launch screen's colour, the icon in its middle";

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut file = None;
    let mut simulator = false;
    let mut store = false;
    let mut upload = false;
    let mut id = None;
    let mut out = None;
    let mut env = "production".to_string();
    let mut team = std::env::var("TWILA_TEAM").ok().filter(|t| !t.is_empty());
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--simulator" => simulator = true,
            "--store" => store = true,
            "--upload" => {
                store = true;
                upload = true;
            }
            "--id" | "--out" | "--team" | "--env" => {
                let Some(v) = args.get(i + 1) else {
                    return fail(&format!("`{}` needs a value\n\n{USAGE}", args[i]));
                };
                match args[i] {
                    "--id" => id = Some(v.to_string()),
                    "--team" => team = Some(v.to_string()),
                    "--env" => env = v.to_string(),
                    _ => out = Some(PathBuf::from(v)),
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                return fail(&format!("`twila build ios` doesn't take `{a}`\n\n{USAGE}"));
            }
            a => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let file = match crate::project::entry(file.as_deref(), "build ios") {
        Ok(f) => f,
        Err(e) => return fail(&e),
    };
    if simulator && store {
        return fail("`--simulator` builds can't go to the App Store: drop one of the two");
    }
    let config = match crate::config::load(&file) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    let icon = match &config.icon {
        Some(path) => match crate::config::check_icon(path) {
            Ok(true) if store => {
                return fail(&format!(
                    "the App Store refuses icons with transparency, and `{}` has some: save it without an alpha channel",
                    path.display()
                ));
            }
            Ok(_) => Some(path.clone()),
            Err(e) => return fail(&e),
        },
        None if store => {
            return fail(
                "the App Store needs an icon: add `icon = \"icon.png\"` (a 1024 x 1024 PNG) under `[app]` in twila.toml beside the app",
            );
        }
        None => None,
    };
    if let Some(logo) = &config.logo
        && let Err(e) = crate::config::check_logo(logo)
    {
        return fail(&e);
    }
    // `--team` or TWILA_TEAM win over twila.toml's `[ios] team`.
    let team = team.or_else(|| config.team.clone());
    if !simulator && team.is_none() {
        return fail(
            "an iPhone build is signed by your Apple Developer team: put `team = \"TEAMID\"` under `[ios]` in twila.toml, pass `--team TEAMID` or set TWILA_TEAM (Xcode > Settings > Accounts shows it); `--simulator` needs no team",
        );
    }
    if let Some(t) = &team
        && !(t.len() == 10
            && t.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
    {
        return fail(&format!(
            "`{t}` isn't a team ID: it's 10 letters and digits, like `ABCDE12345`"
        ));
    }
    let start = Instant::now();
    let b = match build_env(std::slice::from_ref(&file), color, &env, true) {
        Ok(b) => b,
        Err(e) => {
            eprint!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(app) = b
        .module
        .program
        .app
        .map(|a| b.module.program.ui(a).name.clone())
    else {
        return fail("there's no `app` to build: a release build starts at the program's `app`");
    };
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "");
    let id = id
        .or(config.id.clone())
        .unwrap_or(format!("dev.twila.app.{stem}"));
    if !valid_id(&id) {
        return fail(&format!(
            "`{id}` isn't a bundle id: use dotted lowercase words, like `com.example.todos`"
        ));
    }
    if let Err(e) = crate::build::pay_ready(&b.module, "ios") {
        return fail(&e);
    }
    let dir = out.unwrap_or(PathBuf::from("build/ios").join(&stem));
    let home = match twila_home().canonicalize() {
        Ok(h) if h.join("hosts/ios/Sources/Twila").exists() => h,
        _ => {
            return fail(crate::home::MISSING);
        }
    };
    let dir = match std::fs::create_dir_all(&dir).and_then(|()| dir.canonicalize()) {
        Ok(d) => d,
        Err(e) => return fail(&format!("can't create `{}`: {e}", dir.display())),
    };
    let natives = match crate::bindings::native_files(&file, &b.module.program, "ios", "swift") {
        Ok(f) => f,
        Err(e) => return fail(&e),
    };
    // Over-the-air updates (ADR-035): what the app needs to take them.
    let updates = match crate::ota::host_call(&file, &b.module, &config, "twila_ios", &env) {
        Ok(u) => u,
        Err(e) => return fail(&e),
    };
    let p = Project {
        updates,
        dir,
        home,
        name: config.name.clone().unwrap_or(app),
        id,
        team,
        version: config.version.clone().unwrap_or_else(|| "1.0.0".into()),
        build_number: build_number(),
        scheme: config.scheme.clone(),
        domains: config.domains.clone(),
        auth_schemes: crate::android::auth_schemes(&b.module.program, |p| &p.redirect_ios),
        apple_sign_in: b.module.program.auth.iter().any(|p| p.name == "apple"),
        apple_pay: crate::build::pays(&b.module)
            .then(|| b.module.program.pay.as_ref().map(|c| c.merchant.clone()))
            .flatten(),
        orientation: config.orientation.clone(),
        tablets: config.tablets,
        permissions: config.permissions.clone(),
        icon,
        mark: config.mark(),
        background: config.background().to_string(),
        store,
        upload,
        assets: crate::build::assets_dir(&file),
        game: crate::build::has_game(&b.module),
        lottie: crate::build::makes_view(&b.module, "Lottie"),
        picks_contacts: crate::build::calls(&b.module, "contacts", "pick"),
        adds_events: crate::build::calls(&b.module, "calendar", "add"),
        natives,
        push: crate::build::uses_push(&b.module),
        refresh: crate::build::app_handles(&b.module, "backgroundRefresh")
            .then(|| config.refresh_minutes.unwrap_or(30)),
        background_location: config.background_location,
        widgets: crate::widgets::placeholders(&b.module),
        live: crate::widgets::live(&b.module),
    };
    let place = if simulator {
        "the iOS simulator"
    } else if store {
        "the App Store"
    } else {
        "iPhone"
    };
    println!("Building {} ({env}) for {place} in {}", p.name, rel(&p.dir));
    let steps = || -> Result<(), String> {
        let _turn = crate::release::wait_for_turn(&p.home)?;
        p.write(&b.module)?;
        p.compile_rust(simulator)?;
        if simulator {
            p.build_simulator()
        } else {
            p.archive()
        }
    };
    if let Err(e) = steps() {
        return fail(&e);
    }
    println!();
    p.report(simulator);
    println!("\nBuilt in {:.0} s.", start.elapsed().as_secs_f64());
    ExitCode::SUCCESS
}

struct Project {
    /// The line that sets up over-the-air updates, or "" (ADR-035).
    updates: String,
    dir: PathBuf,
    home: PathBuf,
    /// What the home screen shows (twila.toml `name`, else `app`).
    name: String,
    id: String,
    team: Option<String>,
    version: String,
    /// Higher on every build, as App Store Connect wants for each upload.
    build_number: String,
    /// twila.toml `scheme`: `ridge://...` links open the app.
    scheme: Option<String>,
    /// `twila.toml`'s `orientation`: none turns with the phone.
    orientation: Option<String>,
    /// `twila.toml`'s `tablets`: built for iPad too.
    tablets: bool,
    /// `twila.toml`'s `[permissions]`: what the app asks for, and why.
    permissions: Vec<(String, String)>,
    /// twila.toml `domains`: universal links (an associated domain each).
    domains: Vec<String>,
    /// Where sign-in comes back to (`[auth.<name>]`, ADR-033), registered
    /// as the app's URL schemes too.
    auth_schemes: Vec<String>,
    /// `[auth.apple]`: the Sign in with Apple capability.
    apple_sign_in: bool,
    /// The app calls `Pay` (ADR-043): Apple Pay's capability with this
    /// merchant id, and PassKit's code. None leaves both out.
    apple_pay: Option<String>,
    /// A checked 1024 x 1024 PNG.
    icon: Option<PathBuf>,
    /// What the launch screen shows in its middle (the logo or icon).
    mark: Option<crate::config::Mark>,
    /// The launch screen's colour, `#RRGGBB`.
    background: String,
    /// Signed for the App Store, not for development.
    store: bool,
    /// Sent to App Store Connect after export.
    upload: bool,
    /// The `assets` folder beside the app (a game's images and sounds).
    assets: Option<PathBuf>,
    /// The app has a game: the runtime carries the wgpu canvas.
    game: bool,
    /// The app shows a `Lottie`: lottie-ios goes in (ADR-031).
    lottie: bool,
    /// `Contacts.pick` and `Calendar.add` (ADR-036): the host's picker and
    /// event editor go in.
    picks_contacts: bool,
    adds_events: bool,
    /// The app's own native code (native/ios), ADR-017.
    natives: Vec<PathBuf>,
    /// The app takes push (`on push`, `on pushToken`): the push
    /// entitlement goes in (ADR-034).
    push: bool,
    /// The app has `on backgroundRefresh`: the least minutes between
    /// refreshes (twila.toml `[background] refresh`).
    refresh: Option<u32>,
    /// twila.toml `[background] location = true`: location updates go on
    /// with the app behind (ADR-037).
    background_location: bool,
    /// The app's widgets, drawn with their defaults: a widget extension
    /// and an App Group go in when there are any (ADR-045).
    widgets: Vec<twila_runtime::widgets::Drawn>,
    /// The app starts Live Activities.
    live: bool,
}

/// Info.plist keys for work in the background: for `on
/// backgroundRefresh` (ADR-034) the refresh task iOS may run, background
/// fetch, and the least minutes between runs; for `[background] location`
/// (ADR-037) the location mode, so updates go on with the app behind.
fn background_keys(minutes: Option<u32>, location: bool) -> String {
    let mut out = String::new();
    let mut modes = Vec::new();
    if let Some(m) = minutes {
        out += &format!(
            "\n    <key>BGTaskSchedulerPermittedIdentifiers</key><array><string>$(PRODUCT_BUNDLE_IDENTIFIER).refresh</string></array>\n    <key>TwilaRefreshMinutes</key><integer>{m}</integer>"
        );
        modes.push("<string>fetch</string>");
    }
    if location {
        modes.push("<string>location</string>");
    }
    if !modes.is_empty() {
        out += &format!(
            "\n    <key>UIBackgroundModes</key><array>{}</array>",
            modes.concat()
        );
    }
    out
}

/// The app's entitlements: universal links for twila.toml `domains`, and
/// APNs for an app that takes push (production for the App Store).
fn entitlements(
    domains: &[String],
    push: bool,
    store: bool,
    apple_sign_in: bool,
    apple_pay: Option<&str>,
    app_group: Option<&str>,
) -> Option<String> {
    let mut keys = String::new();
    if !domains.is_empty() {
        let list: String = domains
            .iter()
            .map(|d| format!("<string>applinks:{}</string>", plist_escape(d)))
            .collect();
        keys += &format!(
            "    <key>com.apple.developer.associated-domains</key><array>{list}</array>\n"
        );
    }
    if push {
        keys += &format!(
            "    <key>aps-environment</key><string>{}</string>\n",
            if store { "production" } else { "development" }
        );
    }
    if apple_sign_in {
        keys += "    <key>com.apple.developer.applesignin</key><array><string>Default</string></array>\n";
    }
    // Apple Pay with the app's merchant id (ADR-043).
    if let Some(m) = apple_pay {
        keys += &format!(
            "    <key>com.apple.developer.in-app-payments</key><array><string>{}</string></array>\n",
            plist_escape(m)
        );
    }
    // The App Group the app shares with its widgets (ADR-045).
    if let Some(g) = app_group {
        keys += &format!(
            "    <key>com.apple.security.application-groups</key><array><string>{}</string></array>\n",
            plist_escape(g)
        );
    }
    (!keys.is_empty()).then(|| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Generated by `twila build ios`. -->\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{keys}</dict>\n</plist>\n"
        )
    })
}

/// The build number: the time, `YYYYMMDDHHMM` (UTC), so each build's is
/// higher.
fn build_number() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    let days = (now / 86_400.0).floor() as i64;
    let (y, m, d) = civil(days);
    let secs = now as i64 % 86_400;
    format!(
        "{y:04}{m:02}{d:02}{:02}{:02}",
        secs / 3600,
        secs % 3600 / 60
    )
}

/// Today's date (UTC), `YYYY-MM-DD`.
pub(crate) fn today() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil((now / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Year, month and day of a day count since 1970 (Howard Hinnant's
/// `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

const DEVICE: &str = "aarch64-apple-ios";
const SIMULATOR: &str = "aarch64-apple-ios-sim";

fn run_tool(cmd: &mut Command, what: &str) -> Result<(), String> {
    let shown = crate::release::shown(cmd);
    let status = cmd
        .status()
        .map_err(|e| format!("can't run {what} ({e}): `twila doctor` checks the iOS tools"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed: {shown}"))
    }
}

/// Text for a property list.
/// The Info.plist keys that say why the app asks for each permission in
/// `[permissions]`. The camera always has one: `Camera.takePhoto` needs it.
fn usage_strings(permissions: &[(String, String)]) -> String {
    let mut out = String::new();
    if !permissions.iter().any(|p| p.0 == "camera") {
        out += "    <key>NSCameraUsageDescription</key><string>To take a photo when you ask.</string>\n";
    }
    for (kind, why) in permissions {
        let key = match kind.as_str() {
            "camera" => "NSCameraUsageDescription",
            "photos" => "NSPhotoLibraryUsageDescription",
            "microphone" => "NSMicrophoneUsageDescription",
            "location" => "NSLocationWhenInUseUsageDescription",
            "locationAlways" => "NSLocationAlwaysAndWhenInUseUsageDescription",
            "contacts" => "NSContactsUsageDescription",
            "bluetooth" => "NSBluetoothAlwaysUsageDescription",
            "calendar" => "NSCalendarsFullAccessUsageDescription",
            // Notifications ask with the phone's own words.
            _ => continue,
        };
        out += &format!(
            "    <key>{key}</key><string>{}</string>\n",
            plist_escape(why)
        );
        // iOS asks for "while using" first, and wants its reason too
        // (ADR-037): the same words unless `location` says.
        if kind == "locationAlways" && !permissions.iter().any(|p| p.0 == "location") {
            out += &format!(
                "    <key>NSLocationWhenInUseUsageDescription</key><string>{}</string>\n",
                plist_escape(why)
            );
        }
    }
    out
}

/// The Swift compilation conditions that leave out the host's code for
/// permissions the app doesn't ask for: Apple turns an app away for code
/// that reads the photo library, contacts or location without saying why.
fn left_out(permissions: &[(String, String)], lottie: bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = [
        ("photos", "TWILA_NO_PHOTOS"),
        ("location", "TWILA_NO_LOCATION"),
        ("contacts", "TWILA_NO_CONTACTS"),
        // CoreBluetooth without a reason is turned away too (ADR-056).
        ("bluetooth", "TWILA_NO_BLUETOOTH"),
        // Reading the calendar; adding an event is `pickers_left_out`.
        ("calendar", "TWILA_NO_CALENDAR_READING"),
    ]
    .into_iter()
    .filter(|(kind, _)| {
        !permissions
            .iter()
            .any(|p| p.0 == *kind || (*kind == "location" && p.0 == "locationAlways"))
    })
    .map(|(_, flag)| flag)
    .collect();
    // An app that never shows a `Lottie` leaves lottie-ios out (ADR-031).
    if !lottie {
        out.push("TWILA_NO_LOTTIE");
    }
    out
}

/// The contact picker and the event editor ask for no permission, but
/// App Store checks want a reason in Info.plist for code that touches
/// contacts or the calendar (ADR-036): these say what the person does.
fn picker_usage(permissions: &[(String, String)], contacts: bool, events: bool) -> String {
    let mut out = String::new();
    if contacts && !permissions.iter().any(|p| p.0 == "contacts") {
        out += "    <key>NSContactsUsageDescription</key><string>To fill in a contact you pick.</string>\n";
    }
    if events {
        out += "    <key>NSCalendarsWriteOnlyAccessUsageDescription</key><string>To add an event you choose to your calendar.</string>\n";
    }
    out
}

/// The compilation conditions that leave out the contact picker and the
/// event editor in apps that don't use them (ADR-036).
fn pickers_left_out(contacts: bool, events: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !contacts {
        out.push("TWILA_NO_CONTACT_PICKER");
    }
    if !events {
        out.push("TWILA_NO_CALENDAR");
    }
    out
}

fn plist_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Text for a quoted string in an Xcode project file.
fn pbx(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Project {
    fn rust(&self) -> PathBuf {
        self.dir.join("rust")
    }

    fn target_dir(&self) -> PathBuf {
        // One cache for every app's runtime build.
        self.home.join("target/twila-release")
    }

    fn write(&self, module: &twila_vm::bytecode::Module) -> Result<(), String> {
        let rust = self.rust();
        let toml = format!(
            r#"# Generated by `twila build ios`; rewritten on each build.
[package]
name = "twila-app"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
name = "twila_app"
crate-type = ["staticlib"]
path = "lib.rs"

[dependencies]
twila-ios = {{ path = {ffi:?}, default-features = false{features} }}
twila-vm = {{ path = {vm:?} }}

# Its own workspace: the app's release settings apply.
[workspace]

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = "debuginfo"

# SQLite for stored state (ADR-016) is C; small beats fast for it.
[profile.release.package.libsqlite3-sys]
opt-level = "s"
"#,
            ffi = self.home.join("hosts/ios/ffi").display().to_string(),
            features = if self.game {
                ", features = [\"game\"]"
            } else {
                ""
            },
            vm = self.home.join("crates/twila-vm").display().to_string(),
        );
        write(&rust.join("Cargo.toml"), &toml)?;
        write(
            &rust.join("lib.rs"),
            &format!(
                "//! Generated by `twila build ios`: the program, built in.\n\
                 #![allow(unsafe_code)]\n\n\
                 pub use twila_ios;\n\n\
                 #[allow(warnings, clippy::all)]\n\
                 mod program {{\n    include!(\"program.rs\");\n}}\n\n\
                 static MODULE: &[u8] = include_bytes!(\"program.bin\");\n\n\
                 /// The app calls this at launch: hand the program to the runtime.\n\
                 // SAFETY: the name is declared in twila_app.h; nothing else exports it.\n\
                 #[unsafe(no_mangle)]\n\
                 pub extern \"C\" fn twila_app_embed() {{\n\
                 \x20   twila_ios::embed(MODULE, &program::NATIVES);\n\
                 {}}}\n",
                self.updates
            ),
        )?;
        write(
            &rust.join("program.rs"),
            &twila_codegen_rust::generate(module),
        )?;
        let bytes = module.to_bytes();
        let bin = rust.join("program.bin");
        if std::fs::read(&bin).ok().as_deref() != Some(&bytes[..]) {
            std::fs::write(&bin, bytes)
                .map_err(|e| format!("can't write `{}`: {e}", bin.display()))?;
        }

        // The headers the Swift code imports as `TwilaFFI`.
        let include = self.dir.join("include");
        let header = std::fs::read_to_string(self.home.join("hosts/ios/ffi/include/twila.h"))
            .map_err(|e| format!("can't read the Twila header: {e}"))?;
        write(&include.join("twila.h"), &header)?;
        write(
            &include.join("twila_app.h"),
            "// Generated by `twila build ios`.\n#pragma once\n\n\
             /// Hand the built-in program to the runtime, before it starts.\n\
             void twila_app_embed(void);\n",
        )?;
        write(
            &include.join("module.modulemap"),
            "module TwilaFFI {\n    header \"twila.h\"\n    header \"twila_app.h\"\n    export *\n}\n",
        )?;

        // The app's native declarations as Swift protocols (ADR-017).
        write(
            &self.dir.join("App/TwilaNatives.swift"),
            &crate::bindings::swift(&module.program),
        )?;

        // The app's own Swift: launch, one window, the program's screens.
        write(
            &self.dir.join("App/App.swift"),
            "// Generated by `twila build ios`.\n\
             import TwilaFFI\n\
             import UIKit\n\n\
             @main\n\
             final class AppDelegate: UIResponder, UIApplicationDelegate {\n\
             \x20   func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {\n\
             \x20       TwilaViewController.mark(\"didFinishLaunching\")\n\
             \x20       TwilaNatives.register()\n\
             \x20       twila_app_embed()\n\
             \x20       // Push and background refresh (ADR-034).\n\
             \x20       TwilaWake.setUp()\n\
             \x20       return true\n\
             \x20   }\n\n\
             \x20   func application(_: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {\n\
             \x20       TwilaWake.registered(token)\n\
             \x20   }\n\n\
             \x20   func application(_: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {\n\
             \x20       TwilaWake.failed(error)\n\
             \x20   }\n\n\
             \x20   func application(\n\
             \x20       _: UIApplication, configurationForConnecting session: UISceneSession,\n\
             \x20       options _: UIScene.ConnectionOptions\n\
             \x20   ) -> UISceneConfiguration {\n\
             \x20       let c = UISceneConfiguration(name: nil, sessionRole: session.role)\n\
             \x20       c.delegateClass = SceneDelegate.self\n\
             \x20       return c\n\
             \x20   }\n\
             }\n\n\
             final class SceneDelegate: UIResponder, UIWindowSceneDelegate {\n\
             \x20   var window: UIWindow?\n\n\
             \x20   func scene(_ scene: UIScene, willConnectTo _: UISceneSession, options: UIScene.ConnectionOptions) {\n\
             \x20       guard let scene = scene as? UIWindowScene else { return }\n\
             \x20       // A link that launched the app: opened once it starts.\n\
             \x20       if let url = options.urlContexts.first?.url ?? options.userActivities.first?.webpageURL {\n\
             \x20           TwilaViewController.open(url)\n\
             \x20       }\n\
             \x20       let w = UIWindow(windowScene: scene)\n\
             \x20       w.rootViewController = TwilaViewController()\n\
             \x20       w.makeKeyAndVisible()\n\
             \x20       window = w\n\
             \x20   }\n\n\
             \x20   /// `ridge://card/9967` while the app runs.\n\
             \x20   func scene(_: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {\n\
             \x20       if let url = contexts.first?.url { TwilaViewController.open(url) }\n\
             \x20   }\n\n\
             \x20   /// A universal link (`domains` in twila.toml).\n\
             \x20   func scene(_: UIScene, continue activity: NSUserActivity) {\n\
             \x20       if let url = activity.webpageURL { TwilaViewController.open(url) }\n\
             \x20   }\n\
             }\n",
        )?;
        write(
            &self.dir.join("App/Info.plist"),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- Generated by `twila build ios`. -->
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>{name}</string>
    <key>CFBundleExecutable</key><string>$(EXECUTABLE_NAME)</string>
    <key>CFBundleIdentifier</key><string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>{name}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleVersion</key><string>{build}</string>
    <key>ITSAppUsesNonExemptEncryption</key><false/>
{usage}    <key>NSFaceIDUsageDescription</key><string>To unlock the app with Face ID.</string>
    <key>LSRequiresIPhoneOS</key><true/>
    <key>UILaunchScreen</key>{launch}
    <key>CADisableMinimumFrameDurationOnPhone</key><true/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key><false/>
    </dict>
    <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
    <key>UISupportedInterfaceOrientations</key><array>{phone}</array>
    <key>UISupportedInterfaceOrientations~ipad</key><array><string>UIInterfaceOrientationPortrait</string><string>UIInterfaceOrientationPortraitUpsideDown</string><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>{urls}{refresh}{live}
</dict>
</plist>
"#,
                usage = usage_strings(&self.permissions)
                    + &picker_usage(&self.permissions, self.picks_contacts, self.adds_events),
                refresh = background_keys(self.refresh, self.background_location),
                // Live Activities (ADR-045).
                live = if self.live {
                    "\n    <key>NSSupportsLiveActivities</key><true/>"
                } else {
                    ""
                },
                phone = match self.orientation.as_deref() {
                    Some("portrait") => "<string>UIInterfaceOrientationPortrait</string>",
                    Some("landscape") =>
                        "<string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string>",
                    _ =>
                        "<string>UIInterfaceOrientationPortrait</string><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string>",
                },
                urls = {
                    // The link scheme, then sign-in's (ADR-033).
                    let mut schemes: Vec<&String> = self.scheme.iter().collect();
                    schemes.extend(
                        self.auth_schemes
                            .iter()
                            .filter(|s| self.scheme.as_ref() != Some(*s)),
                    );
                    if schemes.is_empty() {
                        String::new()
                    } else {
                        let list: String = schemes
                            .iter()
                            .map(|s| format!("<string>{}</string>", plist_escape(s)))
                            .collect();
                        format!(
                            "\n    <key>CFBundleURLTypes</key>\n    <array><dict>\n        <key>CFBundleURLName</key><string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>\n        <key>CFBundleURLSchemes</key><array>{list}</array>\n    </dict></array>"
                        )
                    }
                },
                // twila.toml's icon (or logo) on its `background`, from
                // the asset catalog; else a plain screen.
                launch = if self.mark.is_some() {
                    "\n    <dict>\n        <key>UIColorName</key><string>LaunchBackground</string>\n        <key>UIImageName</key><string>LaunchLogo</string>\n        <key>UIImageRespectsSafeAreaInsets</key><false/>\n    </dict>"
                } else {
                    "<dict/>"
                },
                name = plist_escape(&self.name),
                version = plist_escape(&self.version),
                build = plist_escape(&self.build_number),
            ),
        )?;
        self.write_widgets()?;
        write(
            &self.dir.join("ExportOptions.plist"),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key><string>{method}</string>
    <key>destination</key><string>{destination}</string>
    <key>signingStyle</key><string>automatic</string>
    <key>teamID</key><string>{team}</string>
    <key>manageAppVersionAndBuildNumber</key><false/>
</dict>
</plist>
"#,
                method = if self.store {
                    "app-store-connect"
                } else {
                    "debugging"
                },
                destination = if self.upload { "upload" } else { "export" },
                team = plist_escape(self.team.as_deref().unwrap_or(""))
            ),
        )?;
        self.write_icon()?;
        self.write_xcode()
    }

    /// `App/Assets.xcassets` with the icon, one 1024-point image that Xcode
    /// makes every size from.
    /// The widget extension's own files (ADR-045): its list of widgets,
    /// what the build drew from their defaults, its Info.plist and its
    /// App Group. An app without widgets has none.
    fn write_widgets(&self) -> Result<(), String> {
        let d = self.dir.join("Widgets");
        if self.widgets.is_empty() {
            let _ = std::fs::remove_dir_all(&d);
            return Ok(());
        }
        write(
            &d.join("TwilaWidgetList.swift"),
            &crate::widgets::swift_list(&self.widgets, self.live),
        )?;
        write(
            &d.join("TwilaPlaceholders.json"),
            &crate::widgets::placeholders_json(&self.widgets),
        )?;
        write(
            &d.join("Info.plist"),
            &crate::widgets::extension_plist(
                &plist_escape(&self.name),
                &plist_escape(&self.version),
                &plist_escape(&self.build_number),
            ),
        )?;
        write(
            &d.join("Widgets.entitlements"),
            &crate::widgets::extension_entitlements(&self.id),
        )
    }

    fn write_icon(&self) -> Result<(), String> {
        let assets = self.dir.join("App/Assets.xcassets");
        let _ = std::fs::remove_dir_all(&assets);
        let Some(icon) = &self.icon else {
            return Ok(());
        };
        let set = assets.join("AppIcon.appiconset");
        write(
            &assets.join("Contents.json"),
            "{\"info\":{\"author\":\"twila\",\"version\":1}}\n",
        )?;
        write(
            &set.join("Contents.json"),
            "{\"images\":[{\"filename\":\"icon.png\",\"idiom\":\"universal\",\"platform\":\"ios\",\"size\":\"1024x1024\"}],\"info\":{\"author\":\"twila\",\"version\":1}}\n",
        )?;
        std::fs::copy(icon, set.join("icon.png"))
            .map_err(|e| format!("can't copy the icon `{}`: {e}", icon.display()))?;
        self.write_launch(&assets)
    }

    /// The launch screen's parts in the asset catalog: `LaunchBackground`
    /// (the colour) and `LaunchLogo` (the icon at 120 points, or the logo
    /// at 160, at each scale), which Info.plist's `UILaunchScreen` names.
    fn write_launch(&self, assets: &Path) -> Result<(), String> {
        let Some(mark) = &self.mark else {
            return Ok(());
        };
        let (r, g, b) = crate::config::rgb(&self.background);
        write(
            &assets.join("LaunchBackground.colorset/Contents.json"),
            &format!(
                "{{\"colors\":[{{\"idiom\":\"universal\",\"color\":{{\"color-space\":\"srgb\",\"components\":{{\"red\":\"{r:.3}\",\"green\":\"{g:.3}\",\"blue\":\"{b:.3}\",\"alpha\":\"1.000\"}}}}}}],\"info\":{{\"author\":\"twila\",\"version\":1}}}}\n"
            ),
        )?;
        let set = assets.join("LaunchLogo.imageset");
        let points = if mark.logo { 160 } else { 120 };
        let mut images = Vec::new();
        for scale in 1..=3u32 {
            let file = format!("logo@{scale}x.png");
            crate::config::resize(&mark.path, &set.join(&file), points * scale)?;
            images.push(format!(
                "{{\"idiom\":\"universal\",\"filename\":\"{file}\",\"scale\":\"{scale}x\"}}"
            ));
        }
        write(
            &set.join("Contents.json"),
            &format!(
                "{{\"images\":[{}],\"info\":{{\"author\":\"twila\",\"version\":1}}}}\n",
                images.join(",")
            ),
        )
    }

    /// The Xcode project: the host's Swift files where they are, the app's
    /// own, and the xcframework.
    fn write_xcode(&self) -> Result<(), String> {
        let sources = self.home.join("hosts/ios/Sources/Twila");
        let mut swift: Vec<PathBuf> = std::fs::read_dir(&sources)
            .map_err(|e| format!("can't read `{}`: {e}", sources.display()))?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "swift"))
            .collect();
        swift.sort();
        swift.push(self.dir.join("App/App.swift"));
        swift.push(self.dir.join("App/TwilaNatives.swift"));
        swift.extend(self.natives.iter().cloned());

        // Stable object ids: a prefix per kind, a number per object.
        let oid = |kind: u32, n: usize| format!("{kind:08X}{n:016X}");
        let mut file_refs = String::new();
        let mut build_files = String::new();
        let mut group = Vec::new();
        let mut sources_phase = Vec::new();
        for (n, path) in swift.iter().enumerate() {
            let name = path.file_name().unwrap().to_string_lossy();
            file_refs += &format!(
                "\t\t{} = {{isa = PBXFileReference; lastKnownFileType = sourcecode.swift; name = {}; path = {}; sourceTree = \"<absolute>\"; }};\n",
                oid(2, n),
                pbx(&name),
                pbx(&path.display().to_string())
            );
            build_files += &format!(
                "\t\t{} = {{isa = PBXBuildFile; fileRef = {}; }};\n",
                oid(1, n),
                oid(2, n)
            );
            group.push(oid(2, n));
            sources_phase.push(oid(1, n));
        }
        let xcf = oid(2, 100);
        let xcf_build = oid(1, 100);
        let plist = oid(2, 101);
        let product = oid(2, 102);
        file_refs += &format!(
            "\t\t{xcf} = {{isa = PBXFileReference; lastKnownFileType = wrapper.xcframework; path = TwilaApp.xcframework; sourceTree = SOURCE_ROOT; }};\n\
             \t\t{plist} = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = App/Info.plist; sourceTree = SOURCE_ROOT; }};\n\
             \t\t{product} = {{isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = App.app; sourceTree = BUILT_PRODUCTS_DIR; }};\n"
        );
        build_files += &format!("\t\t{xcf_build} = {{isa = PBXBuildFile; fileRef = {xcf}; }};\n");
        group.push(xcf.clone());
        let mut frameworks = vec![xcf_build.clone()];
        // `Lottie`: lottie-ios, static, so nothing to embed (ADR-031).
        if self.lottie {
            let fetched = Command::new(self.home.join("hosts/ios/lottie.sh"))
                .output()
                .map_err(|e| format!("can't run hosts/ios/lottie.sh ({e})"))?;
            if !fetched.status.success() {
                return Err(format!(
                    "can't fetch lottie-ios for `Lottie`: {}",
                    String::from_utf8_lossy(&fetched.stderr).trim()
                ));
            }
            let path = String::from_utf8_lossy(&fetched.stdout).trim().to_string();
            let (f, fb) = (oid(2, 105), oid(1, 105));
            file_refs += &format!(
                "\t\t{f} = {{isa = PBXFileReference; lastKnownFileType = wrapper.xcframework; name = \"Lottie-Static.xcframework\"; path = {}; sourceTree = \"<absolute>\"; }};\n",
                pbx(&path)
            );
            build_files += &format!("\t\t{fb} = {{isa = PBXBuildFile; fileRef = {f}; }};\n");
            group.push(f);
            frameworks.push(fb);
        }
        group.push(plist);
        // The icon's asset catalog, when there's an icon.
        let mut resources = Vec::new();
        if self.icon.is_some() {
            let (assets, assets_build) = (oid(2, 103), oid(1, 103));
            file_refs += &format!(
                "\t\t{assets} = {{isa = PBXFileReference; lastKnownFileType = folder.assetcatalog; path = App/Assets.xcassets; sourceTree = SOURCE_ROOT; }};\n"
            );
            build_files +=
                &format!("\t\t{assets_build} = {{isa = PBXBuildFile; fileRef = {assets}; }};\n");
            group.push(assets);
            resources.push(assets_build);
        }
        // The game's images and sounds, copied in as a folder `assets`.
        if let Some(src) = &self.assets {
            let to = self.dir.join("App/assets");
            let _ = std::fs::remove_dir_all(&to);
            crate::build::copy_dir(src, &to)?;
            let (f, fb) = (oid(2, 104), oid(1, 104));
            file_refs += &format!(
                "\t\t{f} = {{isa = PBXFileReference; lastKnownFileType = folder; path = App/assets; sourceTree = SOURCE_ROOT; }};\n"
            );
            build_files += &format!("\t\t{fb} = {{isa = PBXBuildFile; fileRef = {f}; }};\n");
            group.push(f);
            resources.push(fb);
        }
        let icon_setting = if self.icon.is_some() {
            "\t\t\t\tASSETCATALOG_COMPILER_APPICON_NAME = AppIcon;\n"
        } else {
            ""
        };
        // Universal links: an associated domain per twila.toml `domains`
        // (the site also serves apple-app-site-association for the app);
        // push: APNs; Sign in with Apple: its capability (ADR-033).
        let entitlements = match entitlements(
            &self.domains,
            self.push,
            self.store,
            self.apple_sign_in,
            self.apple_pay.as_deref(),
            (!self.widgets.is_empty())
                .then(|| crate::widgets::app_group(&self.id))
                .as_deref(),
        ) {
            None => {
                let _ = std::fs::remove_file(self.dir.join("App/App.entitlements"));
                ""
            }
            Some(text) => {
                write(&self.dir.join("App/App.entitlements"), &text)?;
                "\t\t\t\tCODE_SIGN_ENTITLEMENTS = App/App.entitlements;\n"
            }
        };
        // The widget extension (ADR-045): a second target, built first and
        // embedded in the app.
        let ext = !self.widgets.is_empty();
        let (ext_target, ext_product, ext_embed) = (oid(5, 2), oid(2, 199), oid(1, 199));
        let (ext_src, ext_res, ext_fw, ext_copy) = (oid(6, 4), oid(6, 5), oid(6, 6), oid(6, 7));
        let (ext_cfgs, ext_debug, ext_release) = (oid(7, 3), oid(8, 5), oid(8, 6));
        let (proxy, dependency) = (oid(9, 1), oid(10, 1));
        let mut ext_objects = String::new();
        if ext {
            let files = [
                self.home.join("hosts/ios/Widget/TwilaWidget.swift"),
                self.home
                    .join("hosts/ios/Sources/Twila/TwilaWidgetShared.swift"),
                self.dir.join("Widgets/TwilaWidgetList.swift"),
            ];
            let mut ext_sources = Vec::new();
            for (k, path) in files.iter().enumerate() {
                let (f, fb) = (oid(2, 200 + k), oid(1, 200 + k));
                let name = path.file_name().unwrap().to_string_lossy();
                file_refs += &format!(
                    "\t\t{f} = {{isa = PBXFileReference; lastKnownFileType = sourcecode.swift; name = {}; path = {}; sourceTree = \"<absolute>\"; }};\n",
                    pbx(&format!("Widget {name}")),
                    pbx(&path.display().to_string())
                );
                build_files += &format!("\t\t{fb} = {{isa = PBXBuildFile; fileRef = {f}; }};\n");
                group.push(f);
                ext_sources.push(fb);
            }
            let (json, json_build) = (oid(2, 210), oid(1, 210));
            file_refs += &format!(
                "\t\t{json} = {{isa = PBXFileReference; lastKnownFileType = text.json; path = Widgets/TwilaPlaceholders.json; sourceTree = SOURCE_ROOT; }};\n\
                 \t\t{ext_product} = {{isa = PBXFileReference; explicitFileType = \"wrapper.app-extension\"; includeInIndex = 0; path = Widgets.appex; sourceTree = BUILT_PRODUCTS_DIR; }};\n"
            );
            build_files += &format!(
                "\t\t{json_build} = {{isa = PBXBuildFile; fileRef = {json}; }};\n\
                 \t\t{ext_embed} = {{isa = PBXBuildFile; fileRef = {ext_product}; settings = {{ATTRIBUTES = (RemoveHeadersOnCopy, ); }}; }};\n"
            );
            group.push(json);
            let mut ext_resources = vec![json_build];
            // Pictures in the app's assets show in widgets too.
            if self.assets.is_some() {
                let fb = oid(1, 211);
                build_files += &format!(
                    "\t\t{fb} = {{isa = PBXBuildFile; fileRef = {}; }};\n",
                    oid(2, 104)
                );
                ext_resources.push(fb);
            }
            let ext_settings = |release: bool| {
                format!(
                    "\t\t\t\tCODE_SIGN_STYLE = Automatic;\n\
                     \t\t\t\tDEVELOPMENT_TEAM = {team};\n\
                     \t\t\t\tGENERATE_INFOPLIST_FILE = NO;\n\
                     \t\t\t\tINFOPLIST_FILE = Widgets/Info.plist;\n\
                     \t\t\t\tCODE_SIGN_ENTITLEMENTS = Widgets/Widgets.entitlements;\n\
                     \t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = 17.0;\n\
                     \t\t\t\tARCHS = arm64;\n\
                     \t\t\t\tPRODUCT_BUNDLE_IDENTIFIER = {id};\n\
                     \t\t\t\tPRODUCT_NAME = Widgets;\n\
                     \t\t\t\tSDKROOT = iphoneos;\n\
                     \t\t\t\tSKIP_INSTALL = YES;\n\
                     \t\t\t\tAPPLICATION_EXTENSION_API_ONLY = YES;\n\
                     \t\t\t\tLD_RUNPATH_SEARCH_PATHS = \"$(inherited) @executable_path/Frameworks @executable_path/../../Frameworks\";\n\
                     \t\t\t\tSUPPORTED_PLATFORMS = \"iphoneos iphonesimulator\";\n\
                     \t\t\t\tSWIFT_VERSION = 5.0;\n\
                     \t\t\t\tSWIFT_OPTIMIZATION_LEVEL = {opt};\n\
                     \t\t\t\tSWIFT_COMPILATION_MODE = wholemodule;\n\
                     \t\t\t\tTARGETED_DEVICE_FAMILY = {family};\n",
                    team = pbx(self.team.as_deref().unwrap_or("")),
                    id = pbx(&format!("{}.widgets", self.id)),
                    opt = if release { "\"-O\"" } else { "\"-Onone\"" },
                    family = if self.tablets { "\"1,2\"" } else { "1" },
                )
            };
            ext_objects = format!(
                "\t\t{ext_src} = {{isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = ({sources}); runOnlyForDeploymentPostprocessing = 0; }};\n\
                 \t\t{ext_res} = {{isa = PBXResourcesBuildPhase; buildActionMask = 2147483647; files = ({resources}); runOnlyForDeploymentPostprocessing = 0; }};\n\
                 \t\t{ext_fw} = {{isa = PBXFrameworksBuildPhase; buildActionMask = 2147483647; files = (); runOnlyForDeploymentPostprocessing = 0; }};\n\
                 \t\t{ext_copy} = {{isa = PBXCopyFilesBuildPhase; buildActionMask = 2147483647; dstPath = \"\"; dstSubfolderSpec = 13; files = ({ext_embed}); name = \"Embed Foundation Extensions\"; runOnlyForDeploymentPostprocessing = 0; }};\n\
                 \t\t{ext_target} = {{isa = PBXNativeTarget; buildConfigurationList = {ext_cfgs}; buildPhases = ({ext_src}, {ext_fw}, {ext_res}); buildRules = (); dependencies = (); name = Widgets; productName = Widgets; productReference = {ext_product}; productType = \"com.apple.product-type.app-extension\"; }};\n\
                 \t\t{proxy} = {{isa = PBXContainerItemProxy; containerPortal = {project}; proxyType = 1; remoteGlobalIDString = {ext_target}; remoteInfo = Widgets; }};\n\
                 \t\t{dependency} = {{isa = PBXTargetDependency; target = {ext_target}; targetProxy = {proxy}; }};\n\
                 \t\t{ext_debug} = {{isa = XCBuildConfiguration; buildSettings = {{\n{debug}\t\t\t}}; name = Debug; }};\n\
                 \t\t{ext_release} = {{isa = XCBuildConfiguration; buildSettings = {{\n{release}\t\t\t}}; name = Release; }};\n\
                 \t\t{ext_cfgs} = {{isa = XCConfigurationList; buildConfigurations = ({ext_debug}, {ext_release}); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; }};\n",
                sources = ext_sources.join(", "),
                resources = ext_resources.join(", "),
                project = oid(0, 1),
                debug = ext_settings(false),
                release = ext_settings(true),
            );
        }
        let (app_phases, app_deps, targets, products_list) = if ext {
            (
                format!("{}, {}, {}, {ext_copy}", oid(6, 2), oid(6, 1), oid(6, 3)),
                dependency.clone(),
                format!("{}, {ext_target}", oid(5, 1)),
                format!("{product}, {ext_product}"),
            )
        } else {
            (
                format!("{}, {}, {}", oid(6, 2), oid(6, 1), oid(6, 3)),
                String::new(),
                oid(5, 1),
                product.clone(),
            )
        };
        let settings = |release: bool| {
            format!(
                "\t\t\t\tCODE_SIGN_STYLE = Automatic;\n\
                 \t\t\t\tDEVELOPMENT_TEAM = {team};\n\
                 \t\t\t\tGENERATE_INFOPLIST_FILE = NO;\n\
                 \t\t\t\tINFOPLIST_FILE = App/Info.plist;\n\
                 \t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = 17.0;\n\
                 \t\t\t\tARCHS = arm64;\n\
                 \t\t\t\tPRODUCT_BUNDLE_IDENTIFIER = {id};\n\
                 \t\t\t\tPRODUCT_NAME = App;\n\
                 \t\t\t\tSDKROOT = iphoneos;\n\
                 \t\t\t\tSUPPORTED_PLATFORMS = \"iphoneos iphonesimulator\";\n\
                 \t\t\t\tSWIFT_VERSION = 5.0;\n\
                 \t\t\t\tSWIFT_OPTIMIZATION_LEVEL = {opt};\n\
                 \t\t\t\tSWIFT_COMPILATION_MODE = wholemodule;\n\
                 \t\t\t\tDEAD_CODE_STRIPPING = YES;\n\
                 \t\t\t\tTARGETED_DEVICE_FAMILY = {family};\n\
                 \t\t\t\tSWIFT_ACTIVE_COMPILATION_CONDITIONS = \"{left_out}\";\n{icon_setting}{entitlements}",
                left_out = left_out(&self.permissions, self.lottie)
                    .into_iter()
                    .chain(pickers_left_out(self.picks_contacts, self.adds_events))
                    .chain(self.apple_pay.is_none().then_some("TWILA_NO_PAY"))
                    .collect::<Vec<_>>()
                    .join(" "),
                team = pbx(self.team.as_deref().unwrap_or("")),
                id = pbx(&self.id),
                opt = if release { "\"-O\"" } else { "\"-Onone\"" },
                family = if self.tablets { "\"1,2\"" } else { "1" },
            )
        };
        let text = format!(
            "// !$*UTF8*$!\n// Generated by `twila build ios`; rewritten on each build.\n{{\n\
             \tarchiveVersion = 1;\n\tclasses = {{\n\t}};\n\tobjectVersion = 56;\n\tobjects = {{\n\n\
             {build_files}{file_refs}{ext_objects}\
             \t\t{fw_phase} = {{isa = PBXFrameworksBuildPhase; buildActionMask = 2147483647; files = ({frameworks}); runOnlyForDeploymentPostprocessing = 0; }};\n\
             \t\t{src_phase} = {{isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = ({sources}); runOnlyForDeploymentPostprocessing = 0; }};\n\
             \t\t{res_phase} = {{isa = PBXResourcesBuildPhase; buildActionMask = 2147483647; files = ({resources}); runOnlyForDeploymentPostprocessing = 0; }};\n\
             \t\t{main_group} = {{isa = PBXGroup; children = ({group}, {products}); sourceTree = \"<group>\"; }};\n\
             \t\t{products} = {{isa = PBXGroup; children = ({products_list}); name = Products; sourceTree = \"<group>\"; }};\n\
             \t\t{target} = {{isa = PBXNativeTarget; buildConfigurationList = {target_cfgs}; buildPhases = ({app_phases}); buildRules = (); dependencies = ({app_deps}); name = App; productName = App; productReference = {product}; productType = \"com.apple.product-type.application\"; }};\n\
             \t\t{project} = {{isa = PBXProject; attributes = {{BuildIndependentTargetsInParallel = 1; LastUpgradeCheck = 1600; }}; buildConfigurationList = {project_cfgs}; compatibilityVersion = \"Xcode 14.0\"; developmentRegion = en; hasScannedForEncodings = 0; knownRegions = (en, Base); mainGroup = {main_group}; productRefGroup = {products}; projectDirPath = \"\"; projectRoot = \"\"; targets = ({targets}); }};\n\
             \t\t{p_debug} = {{isa = XCBuildConfiguration; buildSettings = {{ SDKROOT = iphoneos; }}; name = Debug; }};\n\
             \t\t{p_release} = {{isa = XCBuildConfiguration; buildSettings = {{ SDKROOT = iphoneos; }}; name = Release; }};\n\
             \t\t{t_debug} = {{isa = XCBuildConfiguration; buildSettings = {{\n{debug}\t\t\t}}; name = Debug; }};\n\
             \t\t{t_release} = {{isa = XCBuildConfiguration; buildSettings = {{\n{release}\t\t\t}}; name = Release; }};\n\
             \t\t{project_cfgs} = {{isa = XCConfigurationList; buildConfigurations = ({p_debug}, {p_release}); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; }};\n\
             \t\t{target_cfgs} = {{isa = XCConfigurationList; buildConfigurations = ({t_debug}, {t_release}); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; }};\n\
             \t}};\n\trootObject = {project};\n}}\n",
            fw_phase = oid(6, 1),
            src_phase = oid(6, 2),
            res_phase = oid(6, 3),
            resources = resources.join(", "),
            frameworks = frameworks.join(", "),
            main_group = oid(4, 1),
            products = oid(4, 2),
            target = oid(5, 1),
            project = oid(0, 1),
            target_cfgs = oid(7, 2),
            project_cfgs = oid(7, 1),
            p_debug = oid(8, 1),
            p_release = oid(8, 2),
            t_debug = oid(8, 3),
            t_release = oid(8, 4),
            sources = sources_phase.join(", "),
            group = group.join(", "),
            debug = settings(false),
            release = settings(true),
        );
        let proj = self.dir.join("App.xcodeproj");
        write(&proj.join("project.pbxproj"), &text)?;
        let target = oid(5, 1);
        let reference = format!(
            "<BuildableReference BuildableIdentifier = \"primary\" BlueprintIdentifier = \"{target}\" BuildableName = \"App.app\" BlueprintName = \"App\" ReferencedContainer = \"container:App.xcodeproj\"></BuildableReference>"
        );
        write(
            &proj.join("xcshareddata/xcschemes/App.xcscheme"),
            &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <Scheme LastUpgradeVersion = \"1600\" version = \"1.7\">\n\
                 \x20  <BuildAction parallelizeBuildables = \"YES\" buildImplicitDependencies = \"YES\">\n\
                 \x20     <BuildActionEntries>\n\
                 \x20        <BuildActionEntry buildForTesting = \"YES\" buildForRunning = \"YES\" buildForProfiling = \"YES\" buildForArchiving = \"YES\" buildForAnalyzing = \"YES\">\n\
                 \x20           {reference}\n\
                 \x20        </BuildActionEntry>\n\
                 \x20     </BuildActionEntries>\n\
                 \x20  </BuildAction>\n\
                 \x20  <LaunchAction buildConfiguration = \"Release\" launchStyle = \"0\" useCustomWorkingDirectory = \"NO\" debugDocumentVersioning = \"YES\" allowLocationSimulation = \"YES\">\n\
                 \x20     <BuildableProductRunnable runnableDebuggingMode = \"0\">\n\
                 \x20        {reference}\n\
                 \x20     </BuildableProductRunnable>\n\
                 \x20  </LaunchAction>\n\
                 \x20  <ArchiveAction buildConfiguration = \"Release\" revealArchiveInOrganizer = \"NO\"></ArchiveAction>\n\
                 </Scheme>\n"
            ),
        )
    }

    /// The program and runtime for devices and the simulator, as one
    /// `TwilaApp.xcframework`.
    fn compile_rust(&self, simulator: bool) -> Result<(), String> {
        let targets: &[&str] = if simulator {
            &[SIMULATOR]
        } else {
            &[DEVICE, SIMULATOR]
        };
        println!(
            "Compiling the program to native code ({})...",
            targets.join(", ")
        );
        crate::build::claim_target(&self.target_dir(), &self.rust())?;
        for t in targets {
            let mut cmd = Command::new("cargo");
            cmd.args(["build", "--release", "--target", t, "--manifest-path"])
                .arg(self.rust().join("Cargo.toml"))
                .env("CARGO_TARGET_DIR", self.target_dir())
                .env("IPHONEOS_DEPLOYMENT_TARGET", "17.0")
                .env("LIBSQLITE3_FLAGS", SQLITE_FLAGS);
            run_tool(&mut cmd, &format!("cargo (rustup target add {t})"))?;
        }
        let xcf = self.dir.join("TwilaApp.xcframework");
        let _ = std::fs::remove_dir_all(&xcf);
        let mut cmd = Command::new("xcodebuild");
        cmd.arg("-create-xcframework");
        for t in targets {
            cmd.arg("-library")
                .arg(self.target_dir().join(t).join("release/libtwila_app.a"))
                .arg("-headers")
                .arg(self.dir.join("include"));
        }
        cmd.arg("-output")
            .arg(&xcf)
            .stdout(std::process::Stdio::null());
        run_tool(&mut cmd, "xcodebuild -create-xcframework")
    }

    fn xcodebuild(&self) -> Command {
        let mut cmd = Command::new("xcodebuild");
        cmd.arg("-project")
            .arg(self.dir.join("App.xcodeproj"))
            .args(["-scheme", "App", "-configuration", "Release", "-quiet"]);
        cmd
    }

    fn build_simulator(&self) -> Result<(), String> {
        println!("Building the app with Xcode...");
        let mut cmd = self.xcodebuild();
        cmd.args([
            "-destination",
            "generic/platform=iOS Simulator",
            "-derivedDataPath",
        ])
        .arg(self.dir.join("dd"))
        // Signed to run locally, no team needed: without a signature the
        // Keychain refuses the app, and `secure stored state` forgets.
        .args([
            "build",
            "CODE_SIGN_IDENTITY=-",
            "CODE_SIGN_STYLE=Manual",
            "DEVELOPMENT_TEAM=",
        ]);
        run_tool(&mut cmd, "xcodebuild")?;
        let app = self.simulator_app();
        // TWILA_NO_INSTALL: build only, as `hosts/ios/devhost/build.sh` does.
        let booted = std::env::var_os("TWILA_NO_INSTALL").is_none()
            && Command::new("xcrun")
                .args(["simctl", "list", "devices", "booted"])
                .output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("Booted"));
        if booted {
            let mut cmd = Command::new("xcrun");
            cmd.args(["simctl", "install", "booted"]).arg(&app);
            run_tool(&mut cmd, "simctl install")?;
            let _ = Command::new("xcrun")
                .args([
                    "simctl",
                    "launch",
                    "--terminate-running-process",
                    "booted",
                    &self.id,
                ])
                .stdout(std::process::Stdio::null())
                .status();
        }
        Ok(())
    }

    fn simulator_app(&self) -> PathBuf {
        self.dir
            .join("dd/Build/Products/Release-iphonesimulator/App.app")
    }

    fn archive_path(&self) -> PathBuf {
        self.dir.join("App.xcarchive")
    }

    /// An App Store Connect API key, for signing and uploading without an
    /// Apple account signed in to Xcode: `TWILA_ASC_KEY_ID` and
    /// `TWILA_ASC_ISSUER_ID` (App Store Connect > Users and Access >
    /// Integrations), and the key file, `TWILA_ASC_KEY_PATH` or
    /// `~/.appstoreconnect/private_keys/AuthKey_<id>.p8`.
    fn api_key(&self, cmd: &mut Command) -> Result<(), String> {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (Some(id), Some(issuer)) = (var("TWILA_ASC_KEY_ID"), var("TWILA_ASC_ISSUER_ID")) else {
            return Ok(());
        };
        let path = match var("TWILA_ASC_KEY_PATH") {
            Some(p) => PathBuf::from(p),
            None => PathBuf::from(std::env::var("HOME").unwrap_or_default())
                .join(format!(".appstoreconnect/private_keys/AuthKey_{id}.p8")),
        };
        if !path.exists() {
            return Err(format!(
                "the App Store Connect key `{}` isn't there: set TWILA_ASC_KEY_PATH to the .p8 file",
                path.display()
            ));
        }
        cmd.arg("-authenticationKeyPath").arg(path).args([
            "-authenticationKeyID",
            &id,
            "-authenticationKeyIssuerID",
            &issuer,
        ]);
        Ok(())
    }

    fn archive(&self) -> Result<(), String> {
        println!("Archiving and signing with Xcode...");
        let _ = std::fs::remove_dir_all(self.archive_path());
        let mut cmd = self.xcodebuild();
        cmd.args(["-destination", "generic/platform=iOS", "-archivePath"])
            .arg(self.archive_path())
            .args(["archive", "-allowProvisioningUpdates"]);
        self.api_key(&mut cmd)?;
        run_tool(&mut cmd, "xcodebuild archive")?;
        let export = self.dir.join("ipa");
        let _ = std::fs::remove_dir_all(&export);
        let mut cmd = Command::new("xcodebuild");
        cmd.args(["-exportArchive", "-quiet", "-archivePath"])
            .arg(self.archive_path())
            .arg("-exportPath")
            .arg(&export)
            .arg("-exportOptionsPlist")
            .arg(self.dir.join("ExportOptions.plist"))
            .arg("-allowProvisioningUpdates");
        self.api_key(&mut cmd)?;
        let out = cmd
            .output()
            .map_err(|e| format!("can't run xcodebuild -exportArchive ({e})"))?;
        if out.status.success() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        let errors: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("error:") || l.starts_with("  "))
            .collect();
        eprintln!("{}", errors.join("\n"));
        Err(if text.contains("Program License Agreement") {
            "Apple is waiting for the team's Account Holder to accept the latest Program License Agreement (developer.apple.com > Account); until then nobody on the team can sign for the App Store or upload".into()
        } else if self.store && text.contains("does not have permission to create") {
            "this team can't sign for the App Store: TestFlight and the App Store need a paid Apple Developer Program team (developer.apple.com/programs). Pass that team with `--team`".into()
        } else if self.upload && (text.contains("authenticat") || text.contains("account")) {
            "App Store Connect didn't accept the upload: sign in to Xcode (Settings > Accounts) with an account in the app's team, and create the app in App Store Connect with this bundle id".into()
        } else {
            "xcodebuild -exportArchive failed (above)".into()
        })
    }

    fn report(&self, simulator: bool) {
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mb = |n: u64| format!("{:.2} MB", n as f64 / 1_048_576.0);
        println!("Size report");
        if simulator {
            let app = self.simulator_app();
            println!(
                "  {:<44} {:>10}",
                rel(&app.join("App")),
                mb(size(&app.join("App")))
            );
            if std::env::var_os("TWILA_NO_INSTALL").is_some() {
                println!("\nBuilt (TWILA_NO_INSTALL: not installed): {}", rel(&app));
            } else {
                println!(
                    "\nInstalled on the booted simulator, if one is running: {}",
                    rel(&app)
                );
            }
            return;
        }
        // Xcode names the .ipa after the app's display name.
        let ipa = std::fs::read_dir(self.dir.join("ipa"))
            .ok()
            .and_then(|d| {
                d.filter_map(|e| Some(e.ok()?.path()))
                    .find(|p| p.extension().is_some_and(|x| x == "ipa"))
            })
            .unwrap_or_else(|| self.dir.join("ipa/App.ipa"));
        let exe = self
            .archive_path()
            .join("Products/Applications/App.app/App");
        println!("  {:<44} {:>10}", rel(&ipa), mb(size(&ipa)));
        println!(
            "      {:<40} {:>10}",
            "app binary (runtime, program, UIKit host)",
            mb(size(&exe))
        );
        if self.upload {
            println!(
                "\nSent to App Store Connect as version {} ({}): it shows in TestFlight once Apple has processed it, usually within 30 minutes.",
                self.version, self.build_number
            );
        } else if self.store {
            println!(
                "\nFor the App Store, version {} ({}). Upload it with `--upload`, or with Transporter.",
                self.version, self.build_number
            );
        } else {
            println!(
                "\nInstall on a connected iPhone: xcrun devicectl device install app --device <id> {}",
                rel(&ipa)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_write_their_reasons_and_leave_out_the_rest() {
        let p = vec![
            ("contacts".to_string(), "To pick who to pay".to_string()),
            (
                "notifications".to_string(),
                "For payment alerts".to_string(),
            ),
        ];
        let ent = entitlements(&[], true, true, false, None, None).unwrap();
        assert!(ent.contains("<key>aps-environment</key><string>production</string>"));
        let ent = entitlements(&["ridge.example".into()], true, false, false, None, None).unwrap();
        assert!(ent.contains("applinks:ridge.example") && ent.contains("development"));
        assert_eq!(entitlements(&[], false, true, false, None, None), None);
        let ent =
            entitlements(&[], false, false, false, Some("merchant.com.example"), None).unwrap();
        assert!(ent.contains(
            "<key>com.apple.developer.in-app-payments</key><array><string>merchant.com.example</string></array>"
        ));
        let ent = entitlements(&[], false, false, false, None, Some("group.com.example")).unwrap();
        assert!(ent.contains(
            "<key>com.apple.security.application-groups</key><array><string>group.com.example</string></array>"
        ));
        let ent = entitlements(&[], false, true, true, None, None).unwrap();
        assert!(
            ent.contains("com.apple.developer.applesignin") && !ent.contains("aps-environment")
        );
        assert!(background_keys(Some(30), false).contains("<integer>30</integer>"));
        assert!(
            background_keys(Some(30), true)
                .contains("<array><string>fetch</string><string>location</string></array>")
        );
        assert!(
            background_keys(None, true)
                .contains("<key>UIBackgroundModes</key><array><string>location</string></array>")
        );
        assert_eq!(background_keys(None, false), "");
        let plist = usage_strings(&p);
        assert!(plist.contains("<key>NSCameraUsageDescription</key><string>To take a photo"));
        assert!(
            plist.contains(
                "<key>NSContactsUsageDescription</key><string>To pick who to pay</string>"
            )
        );
        assert!(!plist.contains("alerts"));
        assert_eq!(
            left_out(&p, true),
            [
                "TWILA_NO_PHOTOS",
                "TWILA_NO_LOCATION",
                "TWILA_NO_BLUETOOTH",
                "TWILA_NO_CALENDAR_READING"
            ]
        );
        assert_eq!(
            left_out(&p, false),
            [
                "TWILA_NO_PHOTOS",
                "TWILA_NO_LOCATION",
                "TWILA_NO_BLUETOOTH",
                "TWILA_NO_CALENDAR_READING",
                "TWILA_NO_LOTTIE"
            ]
        );
        // Bluetooth (ADR-056): its reason, and CoreBluetooth kept in.
        let ble = vec![("bluetooth".to_string(), "To read your strap".to_string())];
        assert!(usage_strings(&ble).contains(
            "<key>NSBluetoothAlwaysUsageDescription</key><string>To read your strap</string>"
        ));
        assert!(!left_out(&ble, true).contains(&"TWILA_NO_BLUETOOTH"));
        let always = vec![(
            "locationAlways".to_string(),
            "To remind you near your branch".to_string(),
        )];
        let plist = usage_strings(&always);
        assert!(plist.contains(
            "<key>NSLocationAlwaysAndWhenInUseUsageDescription</key><string>To remind you near your branch"
        ));
        assert!(plist.contains(
            "<key>NSLocationWhenInUseUsageDescription</key><string>To remind you near your branch"
        ));
        assert_eq!(
            left_out(&always, true),
            [
                "TWILA_NO_PHOTOS",
                "TWILA_NO_CONTACTS",
                "TWILA_NO_BLUETOOTH",
                "TWILA_NO_CALENDAR_READING"
            ]
        );
        let camera = vec![("camera".to_string(), "To scan a QR code & pay".to_string())];
        let plist = usage_strings(&camera);
        assert_eq!(plist.matches("NSCameraUsageDescription").count(), 1);
        assert!(plist.contains("To scan a QR code &amp; pay"));
        // The picker and editor (ADR-036): a reason only for what's used.
        assert_eq!(picker_usage(&p, true, false), "");
        assert!(picker_usage(&camera, true, true).contains("NSContactsUsageDescription"));
        assert!(picker_usage(&camera, false, true).contains("NSCalendarsWriteOnly"));
        assert_eq!(
            pickers_left_out(false, false),
            ["TWILA_NO_CONTACT_PICKER", "TWILA_NO_CALENDAR"]
        );
        assert!(pickers_left_out(true, true).is_empty());
    }
}
