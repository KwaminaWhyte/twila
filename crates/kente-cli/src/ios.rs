//! `kente build ios app.kn`: a release build for iPhone (ADR-003, ADR-009).
//!
//! Generates a native project under `build/ios/<app>/`: a Rust crate holding
//! the program (its module's bytes plus its functions compiled to Rust by
//! `kente-codegen-rust`), built for devices and the simulator into
//! `KenteApp.xcframework`, and an Xcode project for the app that uses the
//! Kente host's Swift code. Then `xcodebuild` archives and exports an `.ipa`
//! signed by the given team, or builds for the simulator, and a size report
//! shows what each part costs.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use crate::android::{SQLITE_FLAGS, kente_home, rel, valid_id, write};
use crate::build::build;

const USAGE: &str = "\
Usage: kente build ios <app.kn> [--team TEAMID] [--simulator] [--id com.example.app] [--out dir]

  Builds a release .ipa for iPhone, signed for development by your Apple
  Developer team (`--team`, or KENTE_TEAM), and reports its size. Xcode
  registers the app id and your devices the first time.
  `--simulator` builds for the iOS simulator instead (no signing) and
  installs it on the booted one.";

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut file = None;
    let mut simulator = false;
    let mut id = None;
    let mut out = None;
    let mut team = std::env::var("KENTE_TEAM").ok().filter(|t| !t.is_empty());
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--simulator" => simulator = true,
            "--id" | "--out" | "--team" => {
                let Some(v) = args.get(i + 1) else {
                    return fail(&format!("`{}` needs a value\n\n{USAGE}", args[i]));
                };
                match args[i] {
                    "--id" => id = Some(v.to_string()),
                    "--team" => team = Some(v.to_string()),
                    _ => out = Some(PathBuf::from(v)),
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                return fail(&format!("`kente build ios` doesn't take `{a}`\n\n{USAGE}"));
            }
            a => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let Some(file) = file else {
        return fail(&format!(
            "`kente build ios` needs the app's file\n\n{USAGE}"
        ));
    };
    if !file.exists() {
        return fail(&format!("`{}` doesn't exist", file.display()));
    }
    if !simulator && team.is_none() {
        return fail(
            "an iPhone build is signed by your Apple Developer team: pass `--team TEAMID` (Xcode > Settings > Accounts shows it) or set KENTE_TEAM; `--simulator` needs no team",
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
    let b = match build(&file, color) {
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
    let id = id.unwrap_or(format!("dev.kente.app.{stem}"));
    if !valid_id(&id) {
        return fail(&format!(
            "`{id}` isn't a bundle id: use dotted lowercase words, like `com.example.todos`"
        ));
    }
    let dir = out.unwrap_or(PathBuf::from("build/ios").join(&stem));
    let home = match kente_home().canonicalize() {
        Ok(h) if h.join("hosts/ios/Sources/Kente").exists() => h,
        _ => {
            return fail(
                "can't find the Kente iOS host (hosts/ios); set KENTE_HOME to the Kente source folder",
            );
        }
    };
    let dir = match std::fs::create_dir_all(&dir).and_then(|()| dir.canonicalize()) {
        Ok(d) => d,
        Err(e) => return fail(&format!("can't create `{}`: {e}", dir.display())),
    };
    let p = Project {
        dir,
        home,
        app,
        id,
        team,
    };
    let place = if simulator {
        "the iOS simulator"
    } else {
        "iPhone"
    };
    println!("Building {} for {place} in {}", p.app, rel(&p.dir));
    let steps = || -> Result<(), String> {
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
    dir: PathBuf,
    home: PathBuf,
    app: String,
    id: String,
    team: Option<String>,
}

const DEVICE: &str = "aarch64-apple-ios";
const SIMULATOR: &str = "aarch64-apple-ios-sim";

fn run_tool(cmd: &mut Command, what: &str) -> Result<(), String> {
    let shown = format!("{cmd:?}");
    let status = cmd
        .status()
        .map_err(|e| format!("can't run {what} ({e}): `kente doctor` checks the iOS tools"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed: {shown}"))
    }
}

/// Text for a property list.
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
        self.home.join("target/kente-release")
    }

    fn write(&self, module: &kente_vm::bytecode::Module) -> Result<(), String> {
        let rust = self.rust();
        let toml = format!(
            r#"# Generated by `kente build ios`; rewritten on each build.
[package]
name = "kente-app"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
name = "kente_app"
crate-type = ["staticlib"]
path = "lib.rs"

[dependencies]
kente-ios = {{ path = {ffi:?}, default-features = false }}
kente-vm = {{ path = {vm:?} }}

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
            vm = self.home.join("crates/kente-vm").display().to_string(),
        );
        write(&rust.join("Cargo.toml"), &toml)?;
        write(
            &rust.join("lib.rs"),
            "//! Generated by `kente build ios`: the program, built in.\n\
             #![allow(unsafe_code)]\n\n\
             pub use kente_ios;\n\n\
             #[allow(unused, unreachable_code, clippy::all)]\n\
             mod program {\n    include!(\"program.rs\");\n}\n\n\
             static MODULE: &[u8] = include_bytes!(\"program.bin\");\n\n\
             /// The app calls this at launch: hand the program to the runtime.\n\
             // SAFETY: the name is declared in kente_app.h; nothing else exports it.\n\
             #[unsafe(no_mangle)]\n\
             pub extern \"C\" fn kente_app_embed() {\n\
             \x20   kente_ios::embed(MODULE, &program::NATIVES);\n\
             }\n",
        )?;
        write(
            &rust.join("program.rs"),
            &kente_codegen_rust::generate(module),
        )?;
        let bytes = module.to_bytes();
        let bin = rust.join("program.bin");
        if std::fs::read(&bin).ok().as_deref() != Some(&bytes[..]) {
            std::fs::write(&bin, bytes)
                .map_err(|e| format!("can't write `{}`: {e}", bin.display()))?;
        }

        // The headers the Swift code imports as `KenteFFI`.
        let include = self.dir.join("include");
        let header = std::fs::read_to_string(self.home.join("hosts/ios/ffi/include/kente.h"))
            .map_err(|e| format!("can't read the Kente header: {e}"))?;
        write(&include.join("kente.h"), &header)?;
        write(
            &include.join("kente_app.h"),
            "// Generated by `kente build ios`.\n#pragma once\n\n\
             /// Hand the built-in program to the runtime, before it starts.\n\
             void kente_app_embed(void);\n",
        )?;
        write(
            &include.join("module.modulemap"),
            "module KenteFFI {\n    header \"kente.h\"\n    header \"kente_app.h\"\n    export *\n}\n",
        )?;

        // The app's own Swift: launch, one window, the program's screens.
        write(
            &self.dir.join("App/App.swift"),
            "// Generated by `kente build ios`.\n\
             import KenteFFI\n\
             import UIKit\n\n\
             @main\n\
             final class AppDelegate: UIResponder, UIApplicationDelegate {\n\
             \x20   func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {\n\
             \x20       KenteViewController.mark(\"didFinishLaunching\")\n\
             \x20       kente_app_embed()\n\
             \x20       return true\n\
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
             \x20   func scene(_ scene: UIScene, willConnectTo _: UISceneSession, options _: UIScene.ConnectionOptions) {\n\
             \x20       guard let scene = scene as? UIWindowScene else { return }\n\
             \x20       let w = UIWindow(windowScene: scene)\n\
             \x20       w.rootViewController = KenteViewController()\n\
             \x20       w.makeKeyAndVisible()\n\
             \x20       window = w\n\
             \x20   }\n\
             }\n",
        )?;
        write(
            &self.dir.join("App/Info.plist"),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- Generated by `kente build ios`. -->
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
    <key>CFBundleShortVersionString</key><string>1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSRequiresIPhoneOS</key><true/>
    <key>UILaunchScreen</key><dict/>
    <key>CADisableMinimumFrameDurationOnPhone</key><true/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key><false/>
    </dict>
    <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
    <key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationPortrait</string></array>
</dict>
</plist>
"#,
                name = plist_escape(&self.app)
            ),
        )?;
        write(
            &self.dir.join("ExportOptions.plist"),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key><string>debugging</string>
    <key>signingStyle</key><string>automatic</string>
    <key>teamID</key><string>{}</string>
</dict>
</plist>
"#,
                plist_escape(self.team.as_deref().unwrap_or(""))
            ),
        )?;
        self.write_xcode()
    }

    /// The Xcode project: the host's Swift files where they are, the app's
    /// own, and the xcframework.
    fn write_xcode(&self) -> Result<(), String> {
        let sources = self.home.join("hosts/ios/Sources/Kente");
        let mut swift: Vec<PathBuf> = std::fs::read_dir(&sources)
            .map_err(|e| format!("can't read `{}`: {e}", sources.display()))?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "swift"))
            .collect();
        swift.sort();
        swift.push(self.dir.join("App/App.swift"));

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
            "\t\t{xcf} = {{isa = PBXFileReference; lastKnownFileType = wrapper.xcframework; path = KenteApp.xcframework; sourceTree = SOURCE_ROOT; }};\n\
             \t\t{plist} = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = App/Info.plist; sourceTree = SOURCE_ROOT; }};\n\
             \t\t{product} = {{isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = App.app; sourceTree = BUILT_PRODUCTS_DIR; }};\n"
        );
        build_files += &format!("\t\t{xcf_build} = {{isa = PBXBuildFile; fileRef = {xcf}; }};\n");
        group.push(xcf.clone());
        group.push(plist);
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
                 \t\t\t\tTARGETED_DEVICE_FAMILY = 1;\n",
                team = pbx(self.team.as_deref().unwrap_or("")),
                id = pbx(&self.id),
                opt = if release { "\"-O\"" } else { "\"-Onone\"" },
            )
        };
        let text = format!(
            "// !$*UTF8*$!\n// Generated by `kente build ios`; rewritten on each build.\n{{\n\
             \tarchiveVersion = 1;\n\tclasses = {{\n\t}};\n\tobjectVersion = 56;\n\tobjects = {{\n\n\
             {build_files}{file_refs}\
             \t\t{fw_phase} = {{isa = PBXFrameworksBuildPhase; buildActionMask = 2147483647; files = ({xcf_build}); runOnlyForDeploymentPostprocessing = 0; }};\n\
             \t\t{src_phase} = {{isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = ({sources}); runOnlyForDeploymentPostprocessing = 0; }};\n\
             \t\t{main_group} = {{isa = PBXGroup; children = ({group}, {products}); sourceTree = \"<group>\"; }};\n\
             \t\t{products} = {{isa = PBXGroup; children = ({product}); name = Products; sourceTree = \"<group>\"; }};\n\
             \t\t{target} = {{isa = PBXNativeTarget; buildConfigurationList = {target_cfgs}; buildPhases = ({src_phase}, {fw_phase}); buildRules = (); dependencies = (); name = App; productName = App; productReference = {product}; productType = \"com.apple.product-type.application\"; }};\n\
             \t\t{project} = {{isa = PBXProject; attributes = {{BuildIndependentTargetsInParallel = 1; LastUpgradeCheck = 1600; }}; buildConfigurationList = {project_cfgs}; compatibilityVersion = \"Xcode 14.0\"; developmentRegion = en; hasScannedForEncodings = 0; knownRegions = (en, Base); mainGroup = {main_group}; productRefGroup = {products}; projectDirPath = \"\"; projectRoot = \"\"; targets = ({target}); }};\n\
             \t\t{p_debug} = {{isa = XCBuildConfiguration; buildSettings = {{ SDKROOT = iphoneos; }}; name = Debug; }};\n\
             \t\t{p_release} = {{isa = XCBuildConfiguration; buildSettings = {{ SDKROOT = iphoneos; }}; name = Release; }};\n\
             \t\t{t_debug} = {{isa = XCBuildConfiguration; buildSettings = {{\n{debug}\t\t\t}}; name = Debug; }};\n\
             \t\t{t_release} = {{isa = XCBuildConfiguration; buildSettings = {{\n{release}\t\t\t}}; name = Release; }};\n\
             \t\t{project_cfgs} = {{isa = XCConfigurationList; buildConfigurations = ({p_debug}, {p_release}); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; }};\n\
             \t\t{target_cfgs} = {{isa = XCConfigurationList; buildConfigurations = ({t_debug}, {t_release}); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; }};\n\
             \t}};\n\trootObject = {project};\n}}\n",
            fw_phase = oid(6, 1),
            src_phase = oid(6, 2),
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
    /// `KenteApp.xcframework`.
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
        for t in targets {
            let mut cmd = Command::new("cargo");
            cmd.args(["build", "--release", "--target", t, "--manifest-path"])
                .arg(self.rust().join("Cargo.toml"))
                .env("CARGO_TARGET_DIR", self.target_dir())
                .env("IPHONEOS_DEPLOYMENT_TARGET", "17.0")
                .env("LIBSQLITE3_FLAGS", SQLITE_FLAGS);
            run_tool(&mut cmd, &format!("cargo (rustup target add {t})"))?;
        }
        let xcf = self.dir.join("KenteApp.xcframework");
        let _ = std::fs::remove_dir_all(&xcf);
        let mut cmd = Command::new("xcodebuild");
        cmd.arg("-create-xcframework");
        for t in targets {
            cmd.arg("-library")
                .arg(self.target_dir().join(t).join("release/libkente_app.a"))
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
        .args(["build", "CODE_SIGNING_ALLOWED=NO"]);
        run_tool(&mut cmd, "xcodebuild")?;
        let app = self.simulator_app();
        let booted = Command::new("xcrun")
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

    fn archive(&self) -> Result<(), String> {
        println!("Archiving and signing with Xcode...");
        let _ = std::fs::remove_dir_all(self.archive_path());
        let mut cmd = self.xcodebuild();
        cmd.args(["-destination", "generic/platform=iOS", "-archivePath"])
            .arg(self.archive_path())
            .args(["archive", "-allowProvisioningUpdates"]);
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
        run_tool(&mut cmd, "xcodebuild -exportArchive")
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
            println!(
                "\nInstalled on the booted simulator, if one is running: {}",
                rel(&app)
            );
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
        println!(
            "\nInstall on a connected iPhone: xcrun devicectl device install app --device <id> {}",
            rel(&ipa)
        );
    }
}
