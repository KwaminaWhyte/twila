//! `twila build android app.twl`: a release build (ADR-003, ADR-009, ADR-015).
//!
//! Generates a native project under `build/android/<app>/`: a Rust crate
//! holding the program (its module's bytes plus its functions compiled to
//! Rust by `twila-codegen-rust`) and a Gradle app that uses the Twila host
//! library. Then `cargo ndk` builds the library for arm64 and armv7, Gradle
//! shrinks the app with R8, and a size report shows what each part costs.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use crate::build::build_env;

const USAGE: &str = "\
Usage: twila build android <app.twl> [--release | --aab] [--env staging] [--id com.example.app] [--out dir]

  Builds a release APK per ABI (arm64-v8a, armeabi-v7a), shrunk with R8, and
  reports its size. `--aab` builds an App Bundle instead.

  `--release` builds the App Bundle you upload to Google Play, signed with
  your upload key, and stops if there isn't one. Name the key in twila.toml:

      [android]
      keystore = \"~/.twila-keys/todos/upload.jks\"   # outside the project
      keyAlias = \"upload\"                           # default: upload

  Its password comes from TWILA_KEYSTORE_PASSWORD (a variable, or a line in
  .env beside twila.toml), else from a file `password` beside the keystore.
  TWILA_KEYSTORE names another keystore (for CI). Without a keystore, other
  builds are signed with the debug key, so they install but Play refuses them.
  Make a key once with:

      keytool -genkeypair -v -keystore ~/.twila-keys/todos/upload.jks \
        -alias upload -keyalg RSA -keysize 2048 -validity 10000

  and back it up: Play only takes updates signed with the same upload key
  (or after Play Console resets it).

  `--env` picks the environment from twila.toml's `[env]` tables
  (default: production); secrets come from environment variables or .env.

  `twila.toml` beside the app sets its name, id, version, icon and splash
  screen (`[app]`, see `twila build ios --help`).";

/// Where the Twila sources are: the host libraries and the runtime
/// (`home.rs`: an install's `share/twila`, or the repository).
pub(crate) fn twila_home() -> PathBuf {
    crate::home::home().map(|h| h.root).unwrap_or_default()
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut file = None;
    let mut aab = false;
    let mut release = false;
    let mut id = None;
    let mut out = None;
    let mut env = "production".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--aab" => aab = true,
            "--release" => {
                aab = true;
                release = true;
            }
            "--id" | "--out" | "--env" => {
                let Some(v) = args.get(i + 1) else {
                    return fail(&format!("`{}` needs a value\n\n{USAGE}", args[i]));
                };
                match args[i] {
                    "--id" => id = Some(v.to_string()),
                    "--env" => env = v.to_string(),
                    _ => out = Some(PathBuf::from(v)),
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                return fail(&format!(
                    "`twila build android` doesn't take `{a}`\n\n{USAGE}"
                ));
            }
            a => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let file = match crate::project::entry(file.as_deref(), "build android") {
        Ok(f) => f,
        Err(e) => return fail(&e),
    };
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
    let config = match crate::config::load(&file) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    if let Some(icon) = &config.icon
        && let Err(e) = crate::config::check_icon(icon)
    {
        return fail(&e);
    }
    if let Some(logo) = &config.logo
        && let Err(e) = crate::config::check_logo(logo)
    {
        return fail(&e);
    }
    let id = id
        .or(config.id.clone())
        .unwrap_or(format!("dev.twila.app.{stem}"));
    if !valid_id(&id) {
        return fail(&format!(
            "`{id}` isn't an application id: use dotted lowercase words, like `com.example.todos`"
        ));
    }
    let signing = match signing(&config, twila_types::project_dir(&file), &env, release) {
        Ok(s) => s,
        Err(e) => return fail(&e),
    };
    let dir = out.unwrap_or(PathBuf::from("build/android").join(&stem));
    let home = match twila_home().canonicalize() {
        Ok(h) if h.join("hosts/android/twila").exists() => h,
        _ => {
            return fail(crate::home::MISSING);
        }
    };
    if let Err(e) = crate::build::pay_ready(&b.module, "android") {
        return fail(&e);
    }
    let google_pay = crate::build::pays(&b.module);
    if google_pay
        && aab
        && b.module
            .program
            .pay
            .as_ref()
            .is_some_and(|c| c.google != "production")
    {
        eprintln!(
            "warning: Google Pay runs in its test environment, where no card is charged: set `google = \"production\"` in twila.toml's `[pay]` for Google Play"
        );
    }
    let natives = match crate::bindings::native_files(&file, &b.module.program, "android", "kt") {
        Ok(f) => f,
        Err(e) => return fail(&e),
    };
    // Over-the-air updates (ADR-035): what the app needs to take them.
    let updates = match crate::ota::host_call(&file, &b.module, &config, "twila_android", &env) {
        Ok(u) => u,
        Err(e) => return fail(&e),
    };
    let p = Project {
        updates,
        dir: dir.clone(),
        home,
        name: config.name.clone().unwrap_or_else(|| app.clone()),
        app,
        id,
        version: config.version.clone().unwrap_or_else(|| "1.0.0".into()),
        icon: config.icon.clone(),
        mark: config.mark(),
        background: config.background().to_string(),
        assets: crate::build::assets_dir(&file),
        game: crate::build::has_game(&b.module),
        natives,
        compose: config.compose,
        scheme: config.scheme.clone(),
        domains: config.domains.clone(),
        auth_schemes: auth_schemes(&b.module.program, |p| &p.redirect_android),
        orientation: config.orientation.clone(),
        permissions: config.permissions.clone(),
        review: crate::build::calls(&b.module, "store", "askForReview"),
        billing: crate::build::sells(&b.module),
        scanner: crate::build::calls(&b.module, "scanner", "scan"),
        lottie: crate::build::makes_view(&b.module, "Lottie"),
        map: crate::build::makes_view(&b.module, "Map"),
        map_style: config.map_style().to_string(),
        push: push_config(&b.module, &config),
        refresh: crate::build::app_handles(&b.module, "backgroundRefresh")
            .then(|| config.refresh_minutes.unwrap_or(30)),
        regions: crate::build::app_handles(&b.module, "region")
            || crate::build::app_handles(&b.module, "visit")
            || crate::build::app_handles(&b.module, "stop"),
        background_location: config.background_location,
        google_pay,
        widgets: crate::widgets::placeholders(&b.module),
        signing,
    };
    println!(
        "Building {} ({env}) for Android in {}",
        p.app,
        dir.display()
    );
    let _turn = match crate::release::wait_for_turn(&p.home) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    if let Err(e) = p.write(&b.module) {
        return fail(&e);
    }
    if let Err(e) = p.compile_rust() {
        return fail(&e);
    }
    if let Err(e) = p.gradle(aab) {
        return fail(&e);
    }
    println!();
    p.report(aab);
    match &p.signing {
        Some(k) => println!(
            "\nSigned with the upload key `{}` (alias {}).",
            k.store.display(),
            k.alias
        ),
        None => println!(
            "\nSigned with the debug key: it installs, but Google Play refuses it. `twila build android --release` signs with your upload key."
        ),
    }
    println!("\nBuilt in {:.0} s.", start.elapsed().as_secs_f64());
    ExitCode::SUCCESS
}

pub(crate) fn valid_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            p.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

struct Project {
    /// The line that sets up over-the-air updates, or "" (ADR-035).
    updates: String,
    dir: PathBuf,
    home: PathBuf,
    app: String,
    /// Under the icon (twila.toml `name`, else `app`).
    name: String,
    id: String,
    version: String,
    /// A checked 1024 x 1024 PNG.
    icon: Option<PathBuf>,
    /// What the splash screen and adaptive icon show (the logo or icon).
    mark: Option<crate::config::Mark>,
    /// The splash screen's colour and the adaptive icon's background.
    background: String,
    /// The `assets` folder beside the app (a game's images and sounds).
    assets: Option<PathBuf>,
    /// The app has a game: the runtime carries the wgpu canvas.
    game: bool,
    /// The app's own native code (native/android), ADR-017.
    natives: Vec<PathBuf>,
    /// `[android] compose`: Jetpack Compose is built in.
    compose: bool,
    /// twila.toml `scheme`: `ridge://...` links open the app.
    scheme: Option<String>,
    /// `twila.toml`'s `orientation`: none turns with the phone.
    orientation: Option<String>,
    /// twila.toml `domains`: verified app links.
    domains: Vec<String>,
    /// Where sign-in comes back to (`[auth.<name>]`, ADR-033): each scheme
    /// opens the app, so the Custom Tab's redirect reaches it.
    auth_schemes: Vec<String>,
    /// twila.toml `[permissions]`: what the app asks for, and why.
    permissions: Vec<(String, String)>,
    /// The app asks for a review: Play's review library goes in.
    review: bool,
    /// The app sells something: Play Billing goes in (ADR-036).
    billing: bool,
    /// The app scans codes: ZXing goes in.
    scanner: bool,
    /// The app shows a `Lottie`: Airbnb's lottie-android goes in (ADR-031).
    lottie: bool,
    /// The app shows a `Map`: MapLibre goes in (ADR-021).
    map: bool,
    /// twila.toml `[maps] style`, or OpenFreeMap's: what a `Map` draws.
    map_style: String,
    /// The app takes push (`on push`, `on pushToken`) and has FCM's
    /// google-services.json (twila.toml `[push] android`): Firebase Cloud
    /// Messaging goes in (ADR-034).
    push: Option<PathBuf>,
    /// The app has `on backgroundRefresh`: the least minutes between
    /// refreshes (twila.toml `[background] refresh`).
    refresh: Option<u32>,
    /// The app has `on region` or `on visit`: the phone watches its regions
    /// and follows visits again after a restart (ADR-037, ADR-044).
    regions: bool,
    /// twila.toml `[background] location = true`: location updates go on
    /// with the app behind, in a foreground service (ADR-037).
    background_location: bool,
    /// The app calls `Pay` (ADR-043): Play services' wallet goes in, with
    /// the manifest's switch for Google Pay.
    google_pay: bool,
    /// The app's widgets, drawn with their defaults: a provider each
    /// (ADR-045).
    widgets: Vec<twila_runtime::widgets::Drawn>,
    /// The upload key release builds are signed with; the debug key
    /// without one.
    signing: Option<Signing>,
}

/// An upload key: Google Play takes App Bundles signed with it.
#[derive(Debug, PartialEq)]
pub(crate) struct Signing {
    pub store: PathBuf,
    pub alias: String,
    /// Handed to Gradle in its environment, never written to a file.
    pub password: String,
}

/// The upload key for this build: `TWILA_KEYSTORE`, else twila.toml's
/// `[android] keystore`. `--release` needs one; other builds take the
/// debug key without one.
pub(crate) fn signing(
    config: &crate::config::AppConfig,
    project: &Path,
    env: &str,
    release: bool,
) -> Result<Option<Signing>, String> {
    let store = std::env::var_os("TWILA_KEYSTORE")
        .map(PathBuf::from)
        .or(config.keystore.clone());
    let Some(store) = store else {
        if release {
            return Err("a release for Google Play is signed with your upload key, and this app has none: add `[android] keystore = \"~/.twila-keys/<app>/upload.jks\"` to twila.toml (`twila build android --help` shows how to make one)".into());
        }
        return Ok(None);
    };
    if !store.is_file() {
        return Err(format!(
            "the keystore `{}` isn't there: make it with keytool (`twila build android --help` shows how), or fix `[android] keystore` in twila.toml",
            store.display()
        ));
    }
    let inside = |dir: &Path| {
        let (Ok(a), Ok(b)) = (store.canonicalize(), dir.canonicalize()) else {
            return false;
        };
        a.starts_with(b)
    };
    if inside(project) {
        return Err(format!(
            "the keystore `{}` is inside the project, where it could be committed: move it out, to ~/.twila-keys/ say, and back it up",
            store.display()
        ));
    }
    let beside = store.parent().map(|d| d.join("password"));
    let password = crate::build::secret(project, env, "TWILA_KEYSTORE_PASSWORD")
        .or_else(|| {
            let text = std::fs::read_to_string(beside.as_ref()?).ok()?;
            Some(text.trim_end_matches(['\n', '\r']).to_string())
        })
        .filter(|p| !p.is_empty())
        .ok_or_else(|| {
            format!(
                "the keystore `{}` needs its password: set TWILA_KEYSTORE_PASSWORD, or put it in `{}` (chmod 600)",
                store.display(),
                beside.as_deref().unwrap_or(Path::new("password")).display()
            )
        })?;
    let alias = std::env::var("TWILA_KEY_ALIAS")
        .ok()
        .or(config.key_alias.clone())
        .unwrap_or_else(|| "upload".into());
    Ok(Some(Signing {
        store,
        alias,
        password,
    }))
}

/// The Gradle lines that sign a release: the upload key's file and alias,
/// with the password read from the environment Gradle runs in.
fn signing_gradle(signing: Option<&Signing>) -> (String, &'static str) {
    match signing {
        Some(k) => (
            format!(
                "\n    signingConfigs {{\n        create(\"upload\") {{\n            storeFile = file({:?})\n            keyAlias = {:?}\n            // From `twila build`, never written here.\n            storePassword = System.getenv(\"TWILA_KEYSTORE_PASSWORD\")\n            keyPassword = System.getenv(\"TWILA_KEYSTORE_PASSWORD\")\n        }}\n    }}",
                k.store.display().to_string(),
                k.alias
            ),
            "// Signed with the upload key from twila.toml's `[android] keystore`.\n            signingConfig = signingConfigs.getByName(\"upload\")",
        ),
        None => (
            String::new(),
            "// The debug key: it installs, but Google Play refuses it. `--release` signs with the upload key.\n            signingConfig = signingConfigs.getByName(\"debug\")",
        ),
    }
}

/// The generated crate's Cargo settings: Android 15 and later run on phones
/// with 16 KB memory pages, and Google Play wants every native library
/// aligned to them (the NDK before r28 links for 4 KB).
const CARGO_CONFIG: &str = "# Generated by `twila build android`.\n\
# 16 KB pages: Google Play wants native libraries aligned for them.\n\
# Packed relocations: 60 KB less, in the form Android 7 reads (`relr` needs 9).\n\
[target.aarch64-linux-android]\n\
rustflags = [\"-C\", \"link-arg=-Wl,-z,max-page-size=16384,--pack-dyn-relocs=android\"]\n\n\
[target.armv7-linux-androideabi]\n\
rustflags = [\"-C\", \"link-arg=-Wl,-z,max-page-size=16384,--pack-dyn-relocs=android\"]\n";

/// FCM's config for an app that takes push, or a warning that it gets no
/// token without one (the build goes on, without FCM).
fn push_config(
    m: &twila_vm::bytecode::Module,
    config: &crate::config::AppConfig,
) -> Option<PathBuf> {
    if !crate::build::uses_push(m) {
        return None;
    }
    match &config.push_android {
        Some(f) if f.is_file() => Some(f.clone()),
        Some(f) => {
            eprintln!(
                "warning: `{}` isn't there: the app builds without Firebase Cloud Messaging, so it gets no push token on Android",
                f.display()
            );
            None
        }
        None => {
            eprintln!(
                "warning: the app takes push, but Android's comes through Firebase Cloud Messaging: add the app's google-services.json from the Firebase console and `[push] android = \"google-services.json\"` to twila.toml. It builds without FCM for now, and gets no push token."
            );
            None
        }
    }
}

impl Project {
    /// Manifest entries for push and background refresh (ADR-034): FCM's
    /// service, and the least minutes between refreshes; for regions and
    /// location in the background (ADR-037): the restart receiver, and the
    /// foreground service.
    fn wake_manifest(&self) -> String {
        let mut out = String::new();
        if let Some(m) = self.refresh {
            out += &format!(
                "\n        <!-- `on backgroundRefresh`: twila.toml `[background] refresh`. -->\n        <meta-data android:name=\"dev.twila.refresh_minutes\" android:value=\"{m}\" />"
            );
        }
        if self.regions {
            out += "\n        <!-- `on region`, `on visit` and `on stop`: watched regions, visits and stops come back after a restart (ADR-037, ADR-044, ADR-059). -->\n        <receiver android:name=\"dev.twila.TwilaRegionReceiver\" android:exported=\"false\">\n            <intent-filter>\n                <action android:name=\"android.intent.action.BOOT_COMPLETED\" />\n            </intent-filter>\n        </receiver>";
        }
        if self.background_location {
            out += "\n        <!-- `[background] location`: `on location` goes on with the app behind (ADR-037). -->\n        <meta-data android:name=\"dev.twila.background_location\" android:value=\"true\" />\n        <service android:name=\"dev.twila.TwilaLocationService\" android:foregroundServiceType=\"location\" android:exported=\"false\" />";
        }
        if self.google_pay {
            out += "\n        <!-- `Pay`: Google Pay (ADR-043). -->\n        <meta-data android:name=\"com.google.android.gms.wallet.api.enabled\" android:value=\"true\" />";
        }
        if self.push.is_some() {
            out += "\n        <!-- `on push` and `on pushToken`: Firebase Cloud Messaging. -->\n        <service android:name=\"dev.twila.TwilaPushService\" android:exported=\"false\">\n            <intent-filter>\n                <action android:name=\"com.google.firebase.MESSAGING_EVENT\" />\n            </intent-filter>\n        </service>\n        <!-- What Firebase shows while the app is closed uses Twila's bell, as the app's own notifications do. -->\n        <meta-data android:name=\"com.google.firebase.messaging.default_notification_icon\" android:resource=\"@drawable/twila_notification\" />";
        }
        out
    }

    /// Intent filters for twila.toml `scheme` and `domains`: links that
    /// open the app (`domains` are verified app links: the site serves
    /// assetlinks.json for the app).
    fn link_filters(&self) -> String {
        let filter = |verify: bool, data: String| {
            format!(
                "\n            <intent-filter{}>\n                <action android:name=\"android.intent.action.VIEW\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <category android:name=\"android.intent.category.BROWSABLE\" />\n{data}            </intent-filter>",
                if verify {
                    " android:autoVerify=\"true\""
                } else {
                    ""
                }
            )
        };
        let mut out = String::new();
        if let Some(s) = &self.scheme {
            out += &filter(
                false,
                format!(
                    "                <data android:scheme=\"{}\" />\n",
                    xml_escape(s)
                ),
            );
        }
        for s in &self.auth_schemes {
            if self.scheme.as_ref() != Some(s) {
                out += &filter(
                    false,
                    format!(
                        "                <data android:scheme=\"{}\" />\n",
                        xml_escape(s)
                    ),
                );
            }
        }
        if !self.domains.is_empty() {
            let mut data = "                <data android:scheme=\"https\" />\n".to_string();
            for d in &self.domains {
                data += &format!(
                    "                <data android:host=\"{}\" />\n",
                    xml_escape(d)
                );
            }
            out += &filter(true, data);
        }
        out
    }
}

/// The schemes sign-in comes back to on a platform (ADR-033), once each.
pub fn auth_schemes(
    program: &twila_vm::mir::Program,
    redirect: impl Fn(&twila_vm::mir::AuthProvider) -> &String,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &program.auth {
        if let Some((s, _)) = redirect(p).split_once(':')
            && !s.is_empty()
            && !out.iter().any(|o| o == s)
        {
            out.push(s.to_ascii_lowercase());
        }
    }
    out
}

/// The launcher icon's size at each screen density.
const ICON_SIZES: [(&str, u32); 5] = [
    ("mdpi", 48),
    ("hdpi", 72),
    ("xhdpi", 96),
    ("xxhdpi", 144),
    ("xxxhdpi", 192),
];

/// The version code: minutes since 1970, higher on every build, as
/// Google Play wants for each upload (and under its 2,100,000,000 limit
/// until the year 5900).
/// `MainActivity` for an app with `[android] compose`. A `ComposeView`
/// looks up a lifecycle and a saved-state owner on its window when it
/// attaches. `TwilaActivity` is a platform `Activity`, which has neither, so
/// only these apps carry the androidx code that provides them, as
/// `ComponentActivity` would.
fn main_activity_compose(id: &str) -> String {
    format!(
        r#"// Generated by `twila build android`.
package {id}

import android.os.Bundle
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner

/** Runs the program built into `libtwila_app.so`; owns the lifecycle Compose views need. */
class MainActivity : dev.twila.TwilaActivity(), LifecycleOwner, SavedStateRegistryOwner {{
    private val registry = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry

    override fun onCreate(savedInstanceState: Bundle?) {{
        // The launch theme showed the splash screen; the app draws on the plain one.
        setTheme(android.R.style.Theme_Material_Light_NoActionBar)
        {pkg}.TwilaNatives.register()
        saved.performRestore(savedInstanceState)
        window.decorView.setViewTreeLifecycleOwner(this)
        window.decorView.setViewTreeSavedStateRegistryOwner(this)
        registry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE)
        super.onCreate(savedInstanceState)
    }}

    override fun onStart() {{
        super.onStart()
        registry.handleLifecycleEvent(Lifecycle.Event.ON_START)
    }}

    override fun onResume() {{
        super.onResume()
        registry.handleLifecycleEvent(Lifecycle.Event.ON_RESUME)
    }}

    override fun onPause() {{
        registry.handleLifecycleEvent(Lifecycle.Event.ON_PAUSE)
        super.onPause()
    }}

    override fun onStop() {{
        registry.handleLifecycleEvent(Lifecycle.Event.ON_STOP)
        super.onStop()
    }}

    override fun onSaveInstanceState(outState: Bundle) {{
        super.onSaveInstanceState(outState)
        saved.performSave(outState)
    }}

    override fun onDestroy() {{
        registry.handleLifecycleEvent(Lifecycle.Event.ON_DESTROY)
        super.onDestroy()
    }}
}}
"#,
        pkg = crate::bindings::KOTLIN_PACKAGE,
    )
}

/// Jetpack Compose for an app's native views (`[android] compose`).
const COMPOSE_DEPS: &str = "
    implementation(platform(\"androidx.compose:compose-bom:2025.11.01\"))
    implementation(\"androidx.compose.ui:ui\")
    implementation(\"androidx.compose.foundation:foundation\")
    implementation(\"androidx.compose.material3:material3\")";

/// `Store.askForReview`: Google Play's in-app review (ADR-025).
const REVIEW_DEPS: &str = "
    implementation(\"com.google.android.play:review:2.0.1\")";

/// `Store.products`, `buy`, `entitlements`, `restore`: Google Play
/// Billing (ADR-036). It adds the BILLING permission itself.
const BILLING_DEPS: &str = "
    implementation(\"com.android.billingclient:billing:8.3.0\")";

/// `Scanner.scan`: ZXing's barcode reading (ADR-032).
const SCANNER_DEPS: &str = "
    implementation(\"com.journeyapps:zxing-android-embedded:4.3.0\")";

/// `Lottie`: Airbnb's player (ADR-031).
const LOTTIE_DEPS: &str = "
    implementation(\"com.airbnb.android:lottie:6.7.1\")";

/// `Map`: MapLibre (ADR-021), 12 MB of native code on arm64.
const MAP_DEPS: &str = "
    implementation(\"org.maplibre.gl:android-sdk:13.8.0\")";

/// `Pay`: Google Pay, through Play services' wallet library (ADR-043).
const PAY_DEPS: &str = "
    implementation(\"com.google.android.gms:play-services-wallet:20.0.0\")";

/// Push: Firebase Cloud Messaging, Android's push service (ADR-034).
const PUSH_DEPS: &str = "
    implementation(\"com.google.firebase:firebase-messaging:25.1.0\")";

/// Reads the app's google-services.json into the resources Firebase
/// starts from, and checks it's for this app's id.
const GOOGLE_SERVICES_PLUGIN: &str =
    "    id(\"com.google.gms.google-services\") version \"4.4.4\" apply false\n";

fn version_code() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_secs() / 60)
}

const ABIS: [&str; 2] = ["arm64-v8a", "armeabi-v7a"];

pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("can't create `{}`: {e}", d.display()))?;
    }
    // Leave unchanged files alone, so Cargo and Gradle skip their work.
    if std::fs::read_to_string(path).is_ok_and(|t| t == text) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| format!("can't write `{}`: {e}", path.display()))
}

fn run_tool(cmd: &mut Command, what: &str) -> Result<(), String> {
    let shown = crate::release::shown(cmd);
    let status = cmd
        .status()
        .map_err(|e| format!("can't run {what} ({e}): `twila doctor` checks the Android tools"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed: {shown}"))
    }
}

/// The Android SDK: `ANDROID_HOME`, else Android Studio's default place.
fn sdk() -> Option<PathBuf> {
    let p = std::env::var_os("ANDROID_HOME")
        .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
        .map(PathBuf::from)
        .or_else(|| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            [home.join("Library/Android/sdk"), home.join("Android/Sdk")]
                .into_iter()
                .find(|p| p.exists())
        })?;
    p.exists().then_some(p)
}

/// The newest NDK in the SDK, unless `ANDROID_NDK_HOME` names one. A
/// folder without `source.properties` is still downloading (Gradle fetches
/// NDKs on its own): skip it.
fn ndk(sdk: &Path) -> Option<PathBuf> {
    if let Some(n) = std::env::var_os("ANDROID_NDK_HOME") {
        return Some(PathBuf::from(n));
    }
    let mut versions: Vec<PathBuf> = std::fs::read_dir(sdk.join("ndk"))
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("source.properties").is_file())
        .collect();
    versions.sort_by_key(|p| {
        p.file_name().and_then(|n| n.to_str()).map(|n| {
            n.split('.')
                .map(|x| x.parse::<u32>().unwrap_or(0))
                .collect::<Vec<_>>()
        })
    });
    versions.pop()
}

impl Project {
    /// The launcher icon at each density, from the 1024 x 1024 one
    /// (resized with macOS's `sips`; elsewhere Android scales the original).
    fn write_icon(&self, d: &Path) -> Result<(), String> {
        let res = d.join("app/src/main/res");
        for (density, _) in ICON_SIZES {
            let _ = std::fs::remove_file(res.join(format!("mipmap-{density}/ic_launcher.png")));
        }
        self.write_splash(&res)?;
        let Some(icon) = &self.icon else {
            return Ok(());
        };
        for (density, size) in ICON_SIZES {
            let dir = res.join(format!("mipmap-{density}"));
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("can't create `{}`: {e}", dir.display()))?;
            let to = dir.join("ic_launcher.png");
            if crate::config::resize(icon, &to, size).is_err() {
                let to = res.join("mipmap-xxxhdpi/ic_launcher.png");
                std::fs::create_dir_all(to.parent().expect("has a parent"))
                    .map_err(|e| e.to_string())?;
                std::fs::copy(icon, &to).map_err(|e| format!("can't copy the icon: {e}"))?;
                return Ok(());
            }
        }
        Ok(())
    }

    /// The adaptive icon (API 26+) and the splash screen, from the logo or
    /// icon on `background`: `@style/TwilaLaunch` shows it while the app
    /// starts (Android 12's splash screen API, a window background before
    /// that), and `MainActivity` puts the plain theme back once it runs.
    fn write_splash(&self, res: &Path) -> Result<(), String> {
        const FILES: [&str; 6] = [
            "drawable-nodpi/twila_logo.png",
            "drawable/twila_splash.xml",
            "drawable-v31/twila_splash_icon.xml",
            "mipmap-anydpi-v26/ic_launcher.xml",
            "values/twila_launch.xml",
            "values-v31/twila_launch.xml",
        ];
        for f in FILES {
            let _ = std::fs::remove_file(res.join(f));
        }
        let Some(mark) = &self.mark else {
            return Ok(());
        };
        let logo = res.join(FILES[0]);
        if crate::config::resize(&mark.path, &logo, 432).is_err() {
            std::fs::copy(&mark.path, &logo).map_err(|e| format!("can't copy the logo: {e}"))?;
        }
        // A full-bleed icon fills the 72 dp the launcher shows of the
        // adaptive icon's 108 (its shape trims the corners); a logo sits
        // inside the 66 dp circle that every shape keeps. Android 12's
        // splash shows the middle two thirds of its icon, in a circle.
        let (inset, splash_inset, size) = if mark.logo {
            ("30dp", "26%", "160dp")
        } else {
            ("18dp", "16.7%", "120dp")
        };
        let xml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated by `twila build android` from twila.toml. -->\n";
        let ns = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";
        write(
            &res.join(FILES[3]),
            &format!(
                "{xml}<adaptive-icon {ns}>\n    <background android:drawable=\"@color/twila_background\" />\n    <foreground>\n        <inset android:drawable=\"@drawable/twila_logo\" android:inset=\"{inset}\" />\n    </foreground>\n</adaptive-icon>\n"
            ),
        )?;
        write(
            &res.join(FILES[1]),
            &format!(
                "{xml}<layer-list {ns}>\n    <item android:drawable=\"@color/twila_background\" />\n    <item android:width=\"{size}\" android:height=\"{size}\" android:gravity=\"center\" android:drawable=\"@drawable/twila_logo\" />\n</layer-list>\n"
            ),
        )?;
        write(
            &res.join(FILES[2]),
            &format!(
                "{xml}<inset {ns} android:drawable=\"@drawable/twila_logo\" android:inset=\"{splash_inset}\" />\n"
            ),
        )?;
        let theme = "@android:style/Theme.Material.Light.NoActionBar";
        write(
            &res.join(FILES[4]),
            &format!(
                "{xml}<resources>\n    <color name=\"twila_background\">{bg}</color>\n    <style name=\"TwilaLaunch\" parent=\"{theme}\">\n        <item name=\"android:windowBackground\">@drawable/twila_splash</item>\n    </style>\n</resources>\n",
                bg = self.background
            ),
        )?;
        write(
            &res.join(FILES[5]),
            &format!(
                "{xml}<resources>\n    <style name=\"TwilaLaunch\" parent=\"{theme}\">\n        <item name=\"android:windowSplashScreenBackground\">@color/twila_background</item>\n        <item name=\"android:windowSplashScreenAnimatedIcon\">@drawable/twila_splash_icon</item>\n        <item name=\"android:windowBackground\">@color/twila_background</item>\n    </style>\n</resources>\n"
            ),
        )
    }

    fn rust(&self) -> PathBuf {
        self.dir.join("rust")
    }

    fn write(&self, module: &twila_vm::bytecode::Module) -> Result<(), String> {
        let rust = self.rust();
        let host = self.home.join("hosts/android");
        let toml = format!(
            r#"# Generated by `twila build android`; rewritten on each build.
[package]
name = "twila-app"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
name = "twila_app"
crate-type = ["cdylib"]
path = "lib.rs"

[dependencies]
twila-android = {{ path = {jni:?}, default-features = false{features} }}
twila-vm = {{ path = {vm:?} }}

# Its own workspace: the app's release settings apply.
[workspace]

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = true

# SQLite for stored state (ADR-016) is C; small beats fast for it.
[profile.release.package.libsqlite3-sys]
opt-level = "s"

# Small everywhere (docs/06 §3), except where each event's work runs:
# the VM and layout. The runtime at 3 is 0.2 MB more for 1 to 5 % of an
# update.
[profile.release.package.twila-vm]
opt-level = 3

[profile.release.package.twila-layout]
opt-level = 3
"#,
            jni = host.join("jni").display().to_string(),
            features = if self.game {
                ", features = [\"game\"]"
            } else {
                ""
            },
            vm = self.home.join("crates/twila-vm").display().to_string(),
        );
        write(&rust.join("Cargo.toml"), &toml)?;
        write(&rust.join(".cargo/config.toml"), CARGO_CONFIG)?;
        write(
            &rust.join("lib.rs"),
            &format!(
                "//! Generated by `twila build android`: the program, built in.\n\
                 #![allow(unsafe_code)]\n\n\
                 #[allow(warnings, clippy::all)]\n\
                 mod program {{\n    include!(\"program.rs\");\n}}\n\n\
                 static MODULE: &[u8] = include_bytes!(\"program.bin\");\n\n\
                 /// Android calls this when it loads the library: hand the program to the runtime.\n\
                 // SAFETY: the name is the one the JVM looks up; nothing else exports it.\n\
                 #[unsafe(no_mangle)]\n\
                 pub extern \"system\" fn JNI_OnLoad(_vm: *mut std::ffi::c_void, _: *mut std::ffi::c_void) -> i32 {{\n\
                 \x20   twila_android::embed(MODULE, &program::NATIVES);\n\
                 {}\x20   0x0001_0006 // JNI_VERSION_1_6\n\
                 }}\n",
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

        // The Gradle project.
        let d = &self.dir;
        write(
            &d.join("settings.gradle.kts"),
            &format!(
                r#"// Generated by `twila build android`.
pluginManagement {{
    repositories {{
        google()
        mavenCentral()
        gradlePluginPortal()
    }}
}}
dependencyResolutionManagement {{
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {{
        google()
        mavenCentral()
    }}
}}
rootProject.name = "{name}"
include(":app", ":twila")
project(":twila").projectDir = file({lib:?})
"#,
                name = self.app,
                lib = host.join("twila").display().to_string()
            ),
        )?;
        let root =
            std::fs::read_to_string(host.join("build.gradle.kts")).map_err(|e| e.to_string())?;
        write(&d.join("build.gradle.kts"), &self.root_gradle(&root)?)?;
        std::fs::copy(host.join("gradle.properties"), d.join("gradle.properties"))
            .map_err(|e| e.to_string())?;
        if let Some(sdk) = sdk() {
            write(
                &d.join("local.properties"),
                &format!("sdk.dir={}\n", sdk.display()),
            )?;
        }
        write(
            &d.join("app/build.gradle.kts"),
            &format!(
                r#"// Generated by `twila build android`.
plugins {{
    id("com.android.application")
    id("org.jetbrains.kotlin.android"){compose_plugin}{push_plugin}
}}

android {{
    namespace = "{id}"
    compileSdk = 36
    defaultConfig {{
        applicationId = "{id}"
        minSdk = 24
        targetSdk = 36
        versionCode = {code}
        versionName = "{version}"
    }}{signing_configs}
    buildTypes {{
        release {{
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            {signing_config}
        }}
    }}
    splits {{
        abi {{
            isEnable = gradle.startParameter.taskNames.none {{ it.contains("bundle") }}
            reset()
            include("arm64-v8a", "armeabi-v7a")
            isUniversalApk = false
        }}
    }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }}{compose_feature}
}}

kotlin {{
    jvmToolchain(17)
}}

dependencies {{
    implementation(project(":twila")){compose_deps}{review_deps}{billing_deps}{lottie_deps}{map_deps}{scanner_deps}{push_deps}{pay_deps}
}}
"#,
                compose_plugin = if self.compose {
                    "\n    id(\"org.jetbrains.kotlin.plugin.compose\")"
                } else {
                    ""
                },
                compose_feature = if self.compose {
                    "\n    buildFeatures {\n        compose = true\n    }"
                } else {
                    ""
                },
                compose_deps = if self.compose { COMPOSE_DEPS } else { "" },
                review_deps = if self.review { REVIEW_DEPS } else { "" },
                billing_deps = if self.billing { BILLING_DEPS } else { "" },
                scanner_deps = if self.scanner { SCANNER_DEPS } else { "" },
                lottie_deps = if self.lottie { LOTTIE_DEPS } else { "" },
                map_deps = if self.map { MAP_DEPS } else { "" },
                push_plugin = if self.push.is_some() {
                    "\n    id(\"com.google.gms.google-services\")"
                } else {
                    ""
                },
                push_deps = if self.push.is_some() { PUSH_DEPS } else { "" },
                pay_deps = if self.google_pay { PAY_DEPS } else { "" },
                id = self.id,
                signing_configs = signing_gradle(self.signing.as_ref()).0,
                signing_config = signing_gradle(self.signing.as_ref()).1,
                code = version_code(),
                version = self.version,
            ),
        )?;
        self.write_icon(d)?;
        // FCM's config, which the google-services plugin reads.
        let services = d.join("app/google-services.json");
        match &self.push {
            Some(f) => {
                std::fs::copy(f, &services)
                    .map_err(|e| format!("can't copy `{}`: {e}", f.display()))?;
            }
            None => {
                let _ = std::fs::remove_file(&services);
            }
        }
        // The game's images and sounds; the host copies them out on first
        // launch (`TwilaActivity.assetsDir`).
        let to = d.join("app/src/main/assets/twila-assets");
        let _ = std::fs::remove_dir_all(&to);
        if let Some(src) = &self.assets {
            crate::build::copy_dir(src, &to)?;
        }
        // Plain `http` to a server on this computer, as iPhones allow: for
        // trying a release build with `--env`. Everything else is `https`.
        write(
            &d.join("app/src/main/res/xml/twila_network.xml"),
            r#"<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <domain-config cleartextTrafficPermitted="true">
        <domain includeSubdomains="false">localhost</domain>
        <domain includeSubdomains="false">127.0.0.1</domain>
        <domain includeSubdomains="false">10.0.2.2</domain>
    </domain-config>
</network-security-config>
"#,
        )?;
        write(
            &d.join("app/src/main/AndroidManifest.xml"),
            &format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Generated by `twila build android`. -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.INTERNET" />{permissions}
    <application
        android:label="{name}"{icon}
        android:allowBackup="true"
        android:enableOnBackInvokedCallback="true"
        android:networkSecurityConfig="@xml/twila_network"
        android:theme="{theme}">
        <!-- What a `Map` draws with (twila.toml `[maps] style`). -->
        <meta-data android:name="dev.twila.maps.style" android:value="{map_style}" />{wake}{widgets}
        <activity
            android:name=".MainActivity"
            android:exported="true"
            android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|navigation|uiMode|density|fontScale|locale|layoutDirection"
            android:launchMode="singleTask"{orientation}
            android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>{links}
        </activity>
    </application>
</manifest>
"#,
                // The splash screen while the app starts (`write_splash`).
                theme = if self.mark.is_some() {
                    "@style/TwilaLaunch"
                } else {
                    "@android:style/Theme.Material.Light.NoActionBar"
                },
                name = xml_escape(&self.name),
                permissions = uses_permissions(&self.permissions)
                    + if self.refresh.is_some() || self.regions {
                        // Background refreshes, watched regions and
                        // visits go on after the phone restarts.
                        "\n    <uses-permission android:name=\"android.permission.RECEIVE_BOOT_COMPLETED\" />"
                    } else {
                        ""
                    }
                    + if self.background_location {
                        "\n    <uses-permission android:name=\"android.permission.FOREGROUND_SERVICE\" />\n    <uses-permission android:name=\"android.permission.FOREGROUND_SERVICE_LOCATION\" />"
                    } else {
                        ""
                    },
                wake = self.wake_manifest(),
                widgets = crate::widgets::android_receivers(&self.widgets),
                map_style = xml_escape(&self.map_style),
                links = self.link_filters(),
                // Kept one way; Android 16 and later still turn tablets, as
                // iPad does.
                orientation = match self.orientation.as_deref() {
                    Some("portrait") => "\n            android:screenOrientation=\"userPortrait\"",
                    Some("landscape") =>
                        "\n            android:screenOrientation=\"userLandscape\"",
                    _ => "",
                },
                icon = if self.icon.is_some() {
                    "\n        android:icon=\"@mipmap/ic_launcher\""
                } else {
                    ""
                },
            ),
        )?;
        write(
            &d.join(format!(
                "app/src/main/java/{}/MainActivity.kt",
                self.id.replace('.', "/")
            )),
            &if self.compose {
                main_activity_compose(&self.id)
            } else {
                format!(
                    "// Generated by `twila build android`.\npackage {}\n\n\
                     /** Runs the program built into `libtwila_app.so`. */\n\
                     class MainActivity : dev.twila.TwilaActivity() {{\n\
                     \x20   override fun onCreate(savedInstanceState: android.os.Bundle?) {{\n\
                     \x20       // The launch theme showed the splash screen; the app draws on the plain one.\n\
                     \x20       setTheme(android.R.style.Theme_Material_Light_NoActionBar)\n\
                     \x20       {pkg}.TwilaNatives.register()\n\
                     \x20       super.onCreate(savedInstanceState)\n\
                     \x20   }}\n\
                     }}\n",
                    self.id,
                    pkg = crate::bindings::KOTLIN_PACKAGE,
                )
            },
        )?;
        self.write_widgets(d)?;
        // The app's native declarations as Kotlin interfaces, and its own
        // native code beside them (ADR-017).
        let natives = d
            .join("app/src/main/java")
            .join(crate::bindings::KOTLIN_PACKAGE.replace('.', "/"));
        let _ = std::fs::remove_dir_all(&natives);
        write(
            &natives.join("TwilaNatives.kt"),
            &crate::bindings::kotlin(&module.program),
        )?;
        for f in &self.natives {
            let to = natives.join(f.file_name().unwrap_or_default());
            std::fs::copy(f, &to).map_err(|e| format!("can't copy `{}`: {e}", f.display()))?;
        }
        // The Gradle wrapper, so the build doesn't need Gradle installed.
        for f in [
            "gradlew",
            "gradlew.bat",
            "gradle/wrapper/gradle-wrapper.jar",
            "gradle/wrapper/gradle-wrapper.properties",
        ] {
            let to = d.join(f);
            if let Some(p) = to.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            std::fs::copy(host.join(f), &to).map_err(|e| format!("can't copy `{f}`: {e}"))?;
        }
        Ok(())
    }

    /// The app's widgets (ADR-045): a provider class and its info per
    /// widget, their descriptions, and what the build drew from their
    /// defaults (shown until the app draws them).
    fn write_widgets(&self, d: &Path) -> Result<(), String> {
        let main = d.join("app/src/main");
        let code = main.join("java").join(self.id.replace('.', "/"));
        // Last build's go, whatever this one has.
        if let Ok(entries) = std::fs::read_dir(&code) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with("TwilaWidget_") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(main.join("res/xml")) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with("twila_widget_") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let strings = main.join("res/values/twila_widgets.xml");
        let placeholders = main.join("assets/twila-widgets.json");
        if self.widgets.is_empty() {
            let _ = std::fs::remove_file(&strings);
            let _ = std::fs::remove_file(&placeholders);
            return Ok(());
        }
        for w in self.widgets.iter().filter(|w| crate::widgets::home(w)) {
            write(
                &code.join(format!("TwilaWidget_{}.kt", w.name)),
                &crate::widgets::android_provider(&self.id, &w.name),
            )?;
            write(
                &main.join(format!(
                    "res/xml/twila_widget_{}.xml",
                    w.name.to_lowercase()
                )),
                &crate::widgets::android_info(w),
            )?;
        }
        write(&strings, &crate::widgets::android_strings(&self.widgets))?;
        write(
            &placeholders,
            &crate::widgets::placeholders_json(&self.widgets),
        )
    }

    /// The root build file: the host's, with the Compose compiler plugin
    /// (at the host's Kotlin version) when the app asks for Compose.
    fn root_gradle(&self, host: &str) -> Result<String, String> {
        let mut plugins = String::new();
        if self.compose {
            let kotlin = host
                .lines()
                .find(|l| l.contains("org.jetbrains.kotlin.android"))
                .and_then(|l| l.split('"').nth(3))
                .ok_or("can't find the Kotlin version in the host's build.gradle.kts")?;
            plugins += &format!(
                "    id(\"org.jetbrains.kotlin.plugin.compose\") version \"{kotlin}\" apply false\n"
            );
        }
        if self.push.is_some() {
            plugins += GOOGLE_SERVICES_PLUGIN;
        }
        if plugins.is_empty() {
            return Ok(host.to_string());
        }
        let end = host
            .rfind('}')
            .ok_or("the host's build.gradle.kts has no plugins block")?;
        Ok(format!("{}{plugins}{}", &host[..end], &host[end..]))
    }

    fn compile_rust(&self) -> Result<(), String> {
        println!("Compiling the program to native code (arm64-v8a, armeabi-v7a)...");
        let sdk = sdk().ok_or("can't find the Android SDK: set ANDROID_HOME")?;
        let ndk = ndk(&sdk).ok_or("can't find an Android NDK: install one with Android Studio's SDK Manager, or set ANDROID_NDK_HOME")?;
        let mut cmd = Command::new("cargo");
        // cargo-ndk reads the Cargo.toml where it runs, whatever
        // `--manifest-path` says: run it in the app's crate, with the
        // output folder made absolute first.
        let jni = std::path::absolute(self.dir.join("app/src/main/jniLibs"))
            .map_err(|e| format!("can't find the build folder: {e}"))?;
        let target = self.home.join("target/twila-release");
        crate::build::claim_target(&target, &self.rust())?;
        cmd.current_dir(self.rust()).arg("ndk");
        for abi in ABIS {
            cmd.args(["-t", abi]);
        }
        cmd.args(["-P", "24", "-o"])
            .arg(&jni)
            .args(["build", "--release"])
            // One cache for every app's runtime build.
            .env("CARGO_TARGET_DIR", &target)
            .env("ANDROID_NDK_HOME", ndk)
            .env("LIBSQLITE3_FLAGS", SQLITE_FLAGS);
        run_tool(
            &mut cmd,
            "`cargo ndk` (cargo install cargo-ndk; rustup target add aarch64-linux-android armv7-linux-androideabi)",
        )?;
        // cargo-ndk copies every library it built, the host crate's own
        // (dev) one too; the app only loads libtwila_app.so.
        for abi in ABIS {
            let _ = std::fs::remove_file(
                self.dir
                    .join(format!("app/src/main/jniLibs/{abi}/libtwila_android.so")),
            );
        }
        Ok(())
    }

    fn gradle(&self, aab: bool) -> Result<(), String> {
        println!("Packaging with Gradle and R8...");
        let task = if aab {
            "bundleRelease"
        } else {
            "assembleRelease"
        };
        let mut cmd = Command::new("./gradlew");
        cmd.current_dir(&self.dir)
            .args([":app:".to_string() + task, "-q".into()]);
        if let Some(k) = &self.signing {
            cmd.env("TWILA_KEYSTORE_PASSWORD", &k.password);
        }
        run_tool(&mut cmd, "Gradle")
    }

    fn report(&self, aab: bool) {
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mb = |n: u64| format!("{:.2} MB", n as f64 / 1_048_576.0);
        let outputs = if aab {
            self.dir.join("app/build/outputs/bundle/release")
        } else {
            self.dir.join("app/build/outputs/apk/release")
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&outputs)
            .map(|d| d.filter_map(|e| Some(e.ok()?.path())).collect())
            .unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|x| x == "apk" || x == "aab"));
        files.sort();
        println!("Size report");
        for f in &files {
            println!("  {:<44} {:>10}", rel(f), mb(size(f)));
            for (entry, bytes) in zip_entries(f) {
                println!("      {entry:<40} {:>10}", mb(bytes));
            }
        }
        for abi in ABIS {
            let so = self
                .dir
                .join(format!("app/src/main/jniLibs/{abi}/libtwila_app.so"));
            println!("  native library, {abi:<12} {:>27}", mb(size(&so)));
        }
        if files.is_empty() {
            println!("  (no packages found in {})", outputs.display());
        } else if !aab {
            println!(
                "\nInstall on a connected device: adb install {}",
                rel(&files[0])
            );
        }
    }
}

/// The biggest parts of a package (`unzip -v`), largest first: native
/// code, dex, resources.
fn zip_entries(f: &Path) -> Vec<(String, u64)> {
    let Ok(out) = Command::new("unzip").arg("-v").arg(f).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts: Vec<(String, u64)> = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 8 {
            continue;
        }
        let (Ok(compressed), Some(name)) = (cols[2].parse::<u64>(), cols.last()) else {
            continue;
        };
        let group = if name.ends_with(".so") {
            name.to_string()
        } else if name.ends_with(".dex") {
            "code (dex)".into()
        } else if name.starts_with("res/") || name.ends_with(".arsc") {
            "resources".into()
        } else {
            "other".into()
        };
        match parts.iter_mut().find(|p| p.0 == group) {
            Some(p) => p.1 += compressed,
            None => parts.push((group, compressed)),
        }
    }
    parts.sort_by_key(|p| std::cmp::Reverse(p.1));
    parts
}

pub(crate) fn rel(p: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    p.strip_prefix(&cwd).unwrap_or(p).display().to_string()
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// SQLite features stored state doesn't use, left out of release builds
/// to keep the APK small (ADR-016). `-U` undoes the bundled build's `-D`.
pub(crate) const SQLITE_FLAGS: &str = "-USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS \
    -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -USQLITE_ENABLE_DBSTAT_VTAB \
    -USQLITE_ENABLE_STAT4 -USQLITE_ENABLE_COLUMN_METADATA \
    -USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION \
    -DSQLITE_OMIT_DEPRECATED -DSQLITE_OMIT_SHARED_CACHE -DSQLITE_DEFAULT_MEMSTATUS=0";

/// A `<uses-permission>` for each permission in twila.toml's
/// `[permissions]`; Android says no to any the manifest doesn't name.
/// Notifications are always there (the Twila library names them).
fn uses_permissions(permissions: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut named = Vec::new();
    for (kind, _) in permissions {
        let names: &[&str] = match kind.as_str() {
            "camera" => &["CAMERA"],
            "photos" => &["READ_MEDIA_IMAGES", "READ_MEDIA_VIDEO"],
            "microphone" => &["RECORD_AUDIO"],
            "location" => &["ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION"],
            // Location with the app behind or closed (ADR-037).
            "locationAlways" => &[
                "ACCESS_COARSE_LOCATION",
                "ACCESS_FINE_LOCATION",
                "ACCESS_BACKGROUND_LOCATION",
            ],
            "contacts" => &["READ_CONTACTS"],
            "calendar" => &["READ_CALENDAR"],
            _ => &[],
        };
        for n in names {
            if named.contains(n) {
                continue;
            }
            named.push(*n);
            out += &format!("\n    <uses-permission android:name=\"android.permission.{n}\" />");
        }
        // Bluetooth (ADR-056): Android 12 and later ask for scanning and
        // connecting, and scanning says it never finds where the person
        // is; before that, scanning needs location and the old pair.
        if kind == "bluetooth" {
            out += "\n    <uses-permission android:name=\"android.permission.BLUETOOTH_SCAN\" android:usesPermissionFlags=\"neverForLocation\" />\n    <uses-permission android:name=\"android.permission.BLUETOOTH_CONNECT\" />\n    <uses-permission android:name=\"android.permission.BLUETOOTH\" android:maxSdkVersion=\"30\" />\n    <uses-permission android:name=\"android.permission.BLUETOOTH_ADMIN\" android:maxSdkVersion=\"30\" />";
            let located = permissions
                .iter()
                .any(|p| p.0 == "location" || p.0 == "locationAlways");
            if !located {
                out += "\n    <uses-permission android:name=\"android.permission.ACCESS_FINE_LOCATION\" android:maxSdkVersion=\"30\" />";
            }
        }
        // The photo library before Android 13.
        if kind == "photos" {
            out += "\n    <uses-permission android:name=\"android.permission.READ_EXTERNAL_STORAGE\" android:maxSdkVersion=\"32\" />";
        }
    }
    out
}

#[cfg(test)]
mod permission_tests {
    use super::*;

    #[test]
    fn the_manifest_names_each_permission() {
        let p = vec![
            ("camera".to_string(), "To scan".to_string()),
            ("photos".to_string(), "To attach a receipt".to_string()),
            ("notifications".to_string(), "Alerts".to_string()),
        ];
        let m = uses_permissions(&p);
        assert!(m.contains("android.permission.CAMERA"));
        assert!(m.contains("android.permission.READ_MEDIA_IMAGES"));
        assert!(m.contains("READ_EXTERNAL_STORAGE\" android:maxSdkVersion=\"32\""));
        assert!(!m.contains("NOTIFICATIONS"));
        assert_eq!(uses_permissions(&[]), "");
        let both = vec![
            ("location".to_string(), "Nearest branch".to_string()),
            ("locationAlways".to_string(), "Near a branch".to_string()),
        ];
        let m = uses_permissions(&both);
        assert_eq!(m.matches("ACCESS_FINE_LOCATION").count(), 1);
        assert!(m.contains("android.permission.ACCESS_BACKGROUND_LOCATION"));
        // Bluetooth (ADR-056): Android 12's pair, the old ones before it.
        let ble = vec![("bluetooth".to_string(), "To read your strap".to_string())];
        let m = uses_permissions(&ble);
        assert!(m.contains("BLUETOOTH_SCAN\" android:usesPermissionFlags=\"neverForLocation\""));
        assert!(m.contains("android.permission.BLUETOOTH_CONNECT"));
        assert!(m.contains("ACCESS_FINE_LOCATION\" android:maxSdkVersion=\"30\""));
        let mut both = ble.clone();
        both.push(("location".to_string(), "Nearest branch".to_string()));
        let m = uses_permissions(&both);
        assert_eq!(m.matches("ACCESS_FINE_LOCATION").count(), 1);
    }
}

#[cfg(test)]
mod auth_tests {
    #[test]
    fn each_redirect_scheme_is_registered_once() {
        let spec = twila_types::auth::parse(
            "[app]\nscheme = \"ridge\"\n[auth.google]\nclient = \"1-a.apps.googleusercontent.com\"\n[auth.apple]\n[auth.okta]\nissuer = \"https://o.example\"\nclient = \"x\"\n[auth.other]\nissuer = \"https://p.example\"\nclient = \"y\"\n",
        );
        assert!(spec.errors.is_empty(), "{:?}", spec.errors);
        let program = twila_vm::mir::Program {
            auth: spec.providers.iter().map(Into::into).collect(),
            ..Default::default()
        };
        assert_eq!(
            super::auth_schemes(&program, |p| &p.redirect_android),
            ["com.googleusercontent.apps.1-a", "ridge"]
        );
    }
}

#[cfg(test)]
mod keep_rules {
    /// Rust finds these Kotlin classes by name, so a release build's R8 must
    /// keep them: renamed, every call through one fails (and the Java
    /// exception it leaves fails the text measuring after it).
    #[test]
    fn r8_keeps_every_class_rust_calls_by_name() {
        let home = super::twila_home();
        let rules =
            std::fs::read_to_string(home.join("hosts/android/twila/consumer-rules.pro")).unwrap();
        let src = home.join("hosts/android/jni/src");
        let mut named = Vec::new();
        for f in std::fs::read_dir(&src).unwrap() {
            let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
            for part in text.split("\"dev/twila/").skip(1) {
                let class: String = part
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                named.push(class);
            }
        }
        assert!(named.len() >= 4, "{named:?}");
        for class in named {
            assert!(
                rules.contains(&format!("-keep class dev.twila.{class} {{")),
                "consumer-rules.pro doesn't keep dev.twila.{class}"
            );
        }
    }
}

#[cfg(test)]
mod release_tests {
    use super::*;
    use crate::config::AppConfig;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("twila-signing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_release_needs_an_upload_key() {
        let project = temp("none");
        let e = signing(&AppConfig::default(), &project, "production", true).unwrap_err();
        assert!(e.contains("[android] keystore"), "{e}");
        assert_eq!(
            signing(&AppConfig::default(), &project, "production", false),
            Ok(None)
        );
    }

    #[test]
    fn the_upload_key_comes_from_twila_toml_with_its_password_beside_it() {
        let keys = temp("keys");
        let project = temp("project");
        let store = keys.join("upload.jks");
        std::fs::write(&store, b"not a real keystore").unwrap();
        let config = AppConfig {
            keystore: Some(store.clone()),
            ..Default::default()
        };
        let e = signing(&config, &project, "production", true).unwrap_err();
        assert!(e.contains("needs its password"), "{e}");
        std::fs::write(keys.join("password"), "s3cret\n").unwrap();
        let k = signing(&config, &project, "production", true)
            .unwrap()
            .unwrap();
        assert_eq!(k.password, "s3cret");
        assert_eq!(k.alias, "upload");
        assert_eq!(k.store, store);
        // A key inside the project could be committed.
        let inside = project.join("upload.jks");
        std::fs::write(&inside, b"x").unwrap();
        let config = AppConfig {
            keystore: Some(inside),
            ..Default::default()
        };
        let e = signing(&config, &project, "production", true).unwrap_err();
        assert!(e.contains("inside the project"), "{e}");
        // One that isn't there says how to make it.
        let config = AppConfig {
            keystore: Some(keys.join("missing.jks")),
            ..Default::default()
        };
        let e = signing(&config, &project, "production", true).unwrap_err();
        assert!(e.contains("isn't there"), "{e}");
    }

    #[test]
    fn gradle_signs_with_the_upload_key_and_never_holds_its_password() {
        let k = Signing {
            store: PathBuf::from("/keys/jotter/upload.jks"),
            alias: "upload".into(),
            password: "s3cret".into(),
        };
        let (configs, use_it) = signing_gradle(Some(&k));
        assert!(
            configs.contains(r#"storeFile = file("/keys/jotter/upload.jks")"#),
            "{configs}"
        );
        assert!(configs.contains(r#"keyAlias = "upload""#), "{configs}");
        assert!(configs.contains(r#"System.getenv("TWILA_KEYSTORE_PASSWORD")"#));
        assert!(!configs.contains("s3cret"));
        assert!(use_it.contains(r#"getByName("upload")"#));
        let (none, debug) = signing_gradle(None);
        assert!(none.is_empty());
        assert!(debug.contains(r#"getByName("debug")"#));
    }

    #[test]
    fn native_libraries_are_aligned_for_16_kb_pages() {
        for abi in ["aarch64-linux-android", "armv7-linux-androideabi"] {
            let table = format!(
                "[target.{abi}]\nrustflags = [\"-C\", \"link-arg=-Wl,-z,max-page-size=16384,--pack-dyn-relocs=android\"]"
            );
            assert!(CARGO_CONFIG.contains(&table), "{abi}");
        }
    }

    #[test]
    fn play_gets_a_new_enough_target_sdk_and_a_growing_version_code() {
        let src = include_str!("android.rs");
        let target: u32 = src
            .split("targetSdk = ")
            .nth(1)
            .and_then(|t| t.split_whitespace().next())
            .and_then(|t| t.parse().ok())
            .unwrap();
        // Google Play wants API 35 or later for new apps and updates.
        assert!(target >= 35, "targetSdk {target}");
        assert!(src.contains("isMinifyEnabled = true"));
        let a = version_code();
        assert!(a > 29_000_000 && a < 2_100_000_000, "{a}");
    }
}
