//! The Android host's way into the runtime.
//!
//! Kotlin's `dev.twila.TwilaNative` makes one call per event or frame
//! (`tap`, `changeText`, `tick`, ...). Each runs the handler, re-renders,
//! lays out (asking `dev.twila.TextMeasurer` only about text it hasn't
//! measured before) and gives back the mount ops, `Frame`s included, as a
//! direct `ByteBuffer` over Rust's own buffer: no copy, valid until the
//! next call. Everything runs on the main thread (ADR-006).

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use jni::JNIEnv;
use jni::objects::{JClass, JString, JValue};
use jni::sys::{jboolean, jdouble, jfloat, jint, jobject};
use twila_layout::Measure;

use twila_ui_proto::Prop;
use twila_vm::bytecode::Module;

mod bridge;
#[cfg(all(feature = "game", target_os = "android"))]
mod game;
mod net;
pub use twila_host::App;
#[cfg(feature = "dev")]
use twila_host::Drive;
use twila_host::FILES;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static LINK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// What the phone told the app before it started (`deviceEvent`).
    static EVENTS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// The last ops given to Kotlin; Kotlin reads them before calling again.
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// A build error or crash for Kotlin to show.
    static ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    /// `setRewrites`' origins, for an app started after it.
    static REWRITES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// The answer to the last `drive` call.
    static DRIVE: RefCell<String> = const { RefCell::new(String::new()) };
    /// The phone's language ("fr-FR"), kept for apps started later.
    static LOCALE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Measures with Android's `StaticLayout`, through `TextMeasurer.measure`.
struct Jni<'a, 'l> {
    env: &'a mut JNIEnv<'l>,
}

impl Measure for Jni<'_, '_> {
    fn text(&mut self, text: &str, font: f32, max_width: Option<f32>) -> (f32, f32) {
        self.styled_text(text, font, font >= 18.0, max_width)
    }

    fn styled_text(
        &mut self,
        text: &str,
        font: f32,
        bold: bool,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        self.font_text(text, font, bold, "", max_width)
    }

    fn font_text(
        &mut self,
        text: &str,
        font: f32,
        bold: bool,
        family: &str,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        let r = (|| {
            let s = self.env.new_string(text).ok()?;
            let f = self.env.new_string(family).ok()?;
            let packed = self
                .env
                .call_static_method(
                    "dev/twila/TextMeasurer",
                    "measure",
                    "(Ljava/lang/String;FZLjava/lang/String;F)J",
                    &[
                        JValue::Object(&s),
                        JValue::Float(font),
                        JValue::Bool(u8::from(bold)),
                        JValue::Object(&f),
                        JValue::Float(max_width.unwrap_or(-1.0)),
                    ],
                )
                .ok()?
                .j()
                .ok()?;
            let _ = self.env.delete_local_ref(s);
            let _ = self.env.delete_local_ref(f);
            // Two f32s: width in the high half, height in the low.
            let w = f32::from_bits((packed >> 32) as u32);
            let h = f32::from_bits(packed as u32);
            Some((w, h))
        })();
        match r {
            Some(size) => size,
            None => {
                // A Java exception: clear it and fall back to an estimate.
                let _ = self.env.exception_clear();
                twila_layout::Approx.text(text, font, max_width)
            }
        }
    }
}

/// Run `f` on the app, lay out, and give Kotlin the ops.
fn frame(env: &mut JNIEnv, f: impl FnOnce(&mut App)) -> jobject {
    let r = guard(None, || {
        APP.with_borrow_mut(|app| {
            let app = app.as_mut()?;
            app.rt.call_began();
            f(app);
            let ops = app.flush(&mut Jni { env });
            app.rt.call_ended();
            Some(ops)
        })
    });
    match r {
        Some(bytes) => give(env, bytes),
        None => std::ptr::null_mut(),
    }
}

/// `f`, with a panic (a runtime bug) stopped here: unwinding into the JVM
/// would abort the app. It becomes the error `error()` gives, and the
/// call gives `fallback`.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "the runtime stopped".into());
            ERROR.set(Some(format!("Twila runtime bug: {msg}")));
            fallback
        }
    }
}

/// `start(source, mocksJson, width, height)`: build and launch, answering
/// HTTP requests from the mocks. Null if it doesn't build; `error()` says why.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_start<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
    source: JString<'l>,
    mocks: JString<'l>,
    width: jfloat,
    height: jfloat,
) -> jobject {
    guard(std::ptr::null_mut(), || {
        start(env, class, source, mocks, width, height)
    })
}

/// `startEmbedded(width, height)`: the program built in, or the update
/// picked. An update that panics before its first screen is rolled back
/// at the next launch.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_startEmbedded<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
    width: jfloat,
    height: jfloat,
) -> jobject {
    guard(None, || Some(start_embedded(env, class, width, height))).unwrap_or_else(|| {
        twila_host::updates::failed_to_start();
        std::ptr::null_mut()
    })
}

/// `reload(source)`: new code, same state.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_reload<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
    source: JString<'l>,
) -> jobject {
    guard(std::ptr::null_mut(), || reload(env, class, source))
}

/// `updatesLaunch()`: after `setFilesDir`, before start, pick the program
/// (an update, or the built-in one). The update's assets folder, or null.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_updatesLaunch<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
) -> jobject {
    guard(std::ptr::null_mut(), || updates_launch(env, class))
}

/// `updatesWants(manifest)`: the bundle's address to download, or null.
/// Any thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_updatesWants<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
    manifest: JString<'l>,
) -> jobject {
    guard(std::ptr::null_mut(), || updates_wants(env, class, manifest))
}

/// `updatesStage(manifest, bundle)`: check the download and keep it for
/// the next launch. Any thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_updatesStage<'l>(
    env: JNIEnv<'l>,
    class: JClass<'l>,
    manifest: JString<'l>,
    bundle: jni::objects::JByteArray<'l>,
) -> jboolean {
    guard(0, || updates_stage(env, class, manifest, bundle))
}

fn give(env: &mut JNIEnv, bytes: Vec<u8>) -> jobject {
    OUT.with_borrow_mut(|out| {
        *out = bytes;
        // SAFETY: the buffer points into OUT, which isn't touched until the
        // next call into this library; Kotlin reads the ops before making
        // one, on the same (main) thread.
        match unsafe { env.new_direct_byte_buffer(out.as_mut_ptr(), out.len()) } {
            Ok(b) => b.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    })
}

/// Where a game's images and sounds are (`setAssetsDir`).
static ASSETS: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// What every new app gets from the host before launch.
/// The phone has a connection (`setOnline`), for apps started later too.
static ONLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn prepare(env: &mut JNIEnv, app: &mut App) {
    app.rt.native = bridge::native(env);
    app.rt
        .set_connected(ONLINE.load(std::sync::atomic::Ordering::Relaxed));
    LOCALE.with_borrow(|l| {
        if !l.is_empty() {
            app.set_locale(l);
        }
    });
    if let Some(dir) = ASSETS.get() {
        app.rt.assets = Some(std::rc::Rc::new(twila_runtime::canvas::Folder(dir.clone())));
    }
}

fn string(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// A release build's program (ADR-015): the module's bytes and its
/// functions compiled to Rust.
type Embedded = (&'static [u8], &'static [Option<twila_vm::Native>]);

static EMBEDDED: std::sync::OnceLock<Embedded> = std::sync::OnceLock::new();

/// Called by a release build's generated crate from its `JNI_OnLoad`.
pub fn embed(module: &'static [u8], natives: &'static [Option<twila_vm::Native>]) {
    let _ = EMBEDDED.set((module, natives));
}

use twila_host::compile;

// ------------------------------------------------------------ entry points

/// `start(source, mocksJson, width, height)`: build and launch, answering
/// HTTP requests from the mocks (dev builds have no network yet). Null if it doesn't
/// build; `error()` says why.
fn start<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    source: JString<'l>,
    mocks: JString<'l>,
    width: jfloat,
    height: jfloat,
) -> jobject {
    let source = string(&mut env, &source);
    let mocks = string(&mut env, &mocks);
    match compile(&source) {
        Ok(module) => {
            ERROR.set(None);
            let mut app = App::new(module, width, height);
            for m in twila_runtime::Mock::parse_list(&mocks).unwrap_or_default() {
                app.rt.add_mock(m);
            }
            if let Some(w) = net::worker(&mut env) {
                app.rt.set_net(Box::new(w));
            }
            prepare(&mut env, &mut app);
            app.rt
                .set_dark(DARK.load(std::sync::atomic::Ordering::Relaxed));
            // Before launch: the first screen's requests are redirected too.
            app.rt.rewrites = REWRITES.with_borrow(|r| r.clone());
            app.launch();
            APP.set(Some(app));
            frame(&mut env, follow_link)
        }
        Err(e) => {
            ERROR.set(Some(e));
            std::ptr::null_mut()
        }
    }
}

/// `setFilesDir(path)`: call before `start`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setFilesDir<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    path: JString<'l>,
) {
    let p = string(&mut env, &path);
    let _ = FILES.set(std::path::PathBuf::from(p));
}

/// Dark mode, as the host last said; a new app starts in it.
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `setDark(dark)`: before `start`, the mode to start in; after, the app
/// switches and sends its whole tree again (the host has dropped its views).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setDark<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    dark: jni::sys::jboolean,
) -> jobject {
    let dark = dark != 0;
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    if APP.with_borrow(|a| a.is_none()) {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.rt.set_dark(dark))
}

/// `setLocale(code)`: the phone's language ("fr-FR"). Before `start`, the
/// one to start in; after, the app shows itself in it and sends its whole
/// tree again (ADR-024).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setLocale<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    code: JString<'l>,
) -> jobject {
    let code = string(&mut env, &code);
    LOCALE.set(code.clone());
    if APP.with_borrow(|a| a.is_none()) {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.set_locale(&code))
}

/// `remount()`: the whole tree again (the theme changed in a reload).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_remount<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    frame(&mut env, |app| app.rt.remount())
}

/// The phone's text size setting changed: measure all text again, and the
/// whole tree for the host to draw at the new size.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_remeasure<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    frame(&mut env, |app| {
        app.layout.remeasure();
        app.rt.remount();
    })
}

/// `palette()`: the theme's colors for the current mode, "name #hex" per line.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_palette<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let text = APP
        .with_borrow(|a| a.as_ref().map(|a| a.rt.palette()))
        .unwrap_or_default();
    env.new_string(text)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// `setUtcOffset(seconds)`: the device's time zone now, for showing dates.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setUtcOffset<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    seconds: jni::sys::jlong,
) {
    twila_vm::value::set_utc_offset(seconds);
}

/// `setDeviceModel(model)`: the phone's model ("Pixel 8"), for
/// `device.info()`; its `os` is "android".
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setDeviceModel<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    model: JString<'l>,
) {
    let model = string(&mut env, &model);
    twila_vm::value::set_device(&model, "android");
}

/// `setRewrites(lines)`: "from to" per line; requests to `from` go to `to`
/// (dev builds against a local server). Call it before `start`, so the
/// app's first requests go there too.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setRewrites<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    lines: JString<'l>,
) {
    let text = string(&mut env, &lines);
    let rewrites: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    REWRITES.set(rewrites.clone());
    APP.with_borrow_mut(|app| {
        if let Some(app) = app.as_mut() {
            app.rt.rewrites = rewrites;
        }
    });
}

/// `startEmbedded(width, height)`: launch the program built into this
/// library (release builds).
fn start_embedded<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    width: jfloat,
    height: jfloat,
) -> jobject {
    let Some((bytes, natives)) = EMBEDDED.get() else {
        ERROR.set(Some("no program is built into this library".into()));
        return std::ptr::null_mut();
    };
    // Where launch time goes, logged once (`twila bench` reads it).
    let t = std::time::Instant::now();
    let mut steps: Vec<(&str, f64)> = Vec::new();
    let lap = |name, steps: &mut Vec<(&str, f64)>| {
        steps.push((name, t.elapsed().as_secs_f64() * 1000.0));
    };
    // An over-the-air update (ADR-035) runs on the VM alone: the compiled
    // functions are the built-in program's.
    let update = twila_host::updates::picked_program().and_then(|b| {
        let m = Module::from_bytes(&b);
        if m.is_none() {
            twila_host::updates::unusable();
        }
        m
    });
    let updated = update.is_some();
    let vm = match update {
        Some(module) => twila_vm::Vm::new(module),
        None => {
            let Some(module) = Module::from_bytes(bytes) else {
                ERROR.set(Some(
                    "the built-in program doesn't match this runtime".into(),
                ));
                return std::ptr::null_mut();
            };
            twila_vm::Vm::with_natives(module, natives)
        }
    };
    lap("decode", &mut steps);
    ERROR.set(None);
    let mut app = App::with_vm(vm, width, height);
    lap("storage+workers", &mut steps);
    if let Some(w) = net::worker(&mut env) {
        app.rt.set_net(Box::new(w));
    }
    lap("net", &mut steps);
    // A release build: crashes show "Something went wrong" and are stored.
    app.rt.release = true;
    prepare(&mut env, &mut app);
    app.rt
        .set_dark(DARK.load(std::sync::atomic::Ordering::Relaxed));
    app.launch();
    lap("launch", &mut steps);
    APP.set(Some(app));
    let out = frame(&mut env, follow_link);
    lap("layout+ops", &mut steps);
    if updated {
        let crashed = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.crash.is_some()));
        twila_host::updates::started(crashed);
    }
    let line = steps
        .iter()
        .map(|(n, ms)| format!("{n} {ms:.1}"))
        .collect::<Vec<_>>()
        .join(", ");
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.rt.log
                .push(format!("startup (ms since native start): {line}"));
        }
    });
    out
}

/// Called by a release build's generated crate when twila.toml has
/// `[updates]` (ADR-035).
pub fn embed_updates(url: &str, key: &str, channel: &str, app: &str, native: &str) {
    twila_host::updates::configure(twila_host::updates::Config {
        url: url.into(),
        key: key.into(),
        channel: channel.into(),
        app: app.into(),
        native: native.into(),
    });
}

fn jstring_or_null(env: &JNIEnv, s: Option<String>) -> jobject {
    match s {
        Some(t) => env
            .new_string(t)
            .map_or(std::ptr::null_mut(), |s| s.into_raw()),
        None => std::ptr::null_mut(),
    }
}

/// `updatesLaunch()`: after `setFilesDir`, before start, pick the program
/// (an update, or the built-in one). The update's assets folder, or null.
fn updates_launch<'l>(env: JNIEnv<'l>, _: JClass<'l>) -> jobject {
    let dir = twila_host::updates::launch_here().map(|p| p.to_string_lossy().into_owned());
    jstring_or_null(&env, dir)
}

/// `updatesUrl()`: `<url>/<channel>/manifest.json`, or null when the app takes no
/// updates.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_updatesUrl<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    jstring_or_null(&env, twila_host::updates::manifest_url())
}

/// `updatesWants(manifest)`: the bundle's address to download, or null.
/// Any thread.
fn updates_wants<'l>(mut env: JNIEnv<'l>, _: JClass<'l>, manifest: JString<'l>) -> jobject {
    let m = string(&mut env, &manifest);
    jstring_or_null(&env, twila_host::updates::wants_here(&m))
}

/// `updatesStage(manifest, bundle)`: check the download and keep it for
/// the next launch. Any thread.
fn updates_stage<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    manifest: JString<'l>,
    bundle: jni::objects::JByteArray<'l>,
) -> jboolean {
    let m = string(&mut env, &manifest);
    let Ok(bytes) = env.convert_byte_array(&bundle) else {
        return 0;
    };
    // Why one isn't kept goes nowhere on Android; the tests say it.
    twila_host::updates::stage_here(&m, &bytes).map_or(0, |_| 1)
}

/// `crashReports()`: reports since the last call, for the host's log
/// (they're already stored in `twila/crashes.log`); null if none.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_crashReports<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let text = APP.with_borrow_mut(|a| {
        let a = a.as_mut()?;
        (!a.unlogged.is_empty()).then(|| std::mem::take(&mut a.unlogged).join("\n\n"))
    });
    match text {
        Some(t) => env
            .new_string(t)
            .map_or(std::ptr::null_mut(), |s| s.into_raw()),
        None => std::ptr::null_mut(),
    }
}

/// `reload(source)`: swap in new code, keeping state.
fn reload<'l>(mut env: JNIEnv<'l>, _: JClass<'l>, source: JString<'l>) -> jobject {
    let source = string(&mut env, &source);
    match compile(&source) {
        Ok(module) => {
            ERROR.set(None);
            frame(&mut env, |app| app.reload(module))
        }
        Err(e) => {
            ERROR.set(Some(e));
            std::ptr::null_mut()
        }
    }
}

/// A gesture on a component: `kind` and the numbers as `Gesture::from_host`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_dev_twila_TwilaNative_gesture<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
    kind: jint,
    a: jfloat,
    b: jfloat,
    c: jfloat,
    d: jfloat,
    e: jfloat,
    f: jfloat,
) -> jobject {
    let Some(g) = twila_runtime::Gesture::from_host(kind as u32, [a, b, c, d, e, f]) else {
        return std::ptr::null_mut();
    };
    frame(&mut env, |app| app.event(|rt| rt.gesture(node as u32, g)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_tap<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
) -> jobject {
    frame(&mut env, |app| app.event(|rt| rt.tap(node as u32)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_changeText<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
    text: JString<'l>,
) -> jobject {
    let text = string(&mut env, &text);
    frame(&mut env, |app| app.change(node as u32, Prop::Str(text)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_changeBool<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
    on: jboolean,
) -> jobject {
    frame(&mut env, |app| app.change(node as u32, Prop::Bool(on != 0)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_changeNumber<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
    value: jdouble,
) -> jobject {
    frame(&mut env, |app| app.change(node as u32, Prop::Num(value)))
}

/// `bindRow(list, index, recycled)`: row `index` of a RecyclerView list,
/// rendered into the cell `recycled` (or new nodes when it's -1). The
/// buffer starts with the cell's id (4 bytes, little-endian), then the ops.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_bindRow<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    list: jint,
    index: jint,
    recycled: jint,
) -> jobject {
    let mut cell = None;
    let r = catch_unwind(AssertUnwindSafe(|| {
        APP.with_borrow_mut(|app| {
            let app = app.as_mut()?;
            let recycled = (recycled >= 0).then_some(recycled as u32);
            cell = app
                .rt
                .bind_row(list as u32, index.max(0) as usize, recycled);
            cell?;
            Some(app.flush(&mut Jni { env: &mut env }))
        })
    }));
    match (r, cell) {
        (Ok(Some(ops)), Some(id)) => {
            let mut bytes = id.to_le_bytes().to_vec();
            bytes.extend(ops);
            give(&mut env, bytes)
        }
        _ => std::ptr::null_mut(),
    }
}

/// `open(url)`: a link opened the app; the app's `on open(link)`. Before
/// the app starts, it waits for it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_open<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    url: JString<'l>,
) -> jobject {
    let url = string(&mut env, &url);
    // Not started, or started in the background with no screen (ADR-034):
    // the link waits for the app to show.
    if APP.with_borrow(|a| a.as_ref().is_none_or(|a| a.rt.in_background())) {
        LINK.set(Some(url));
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| {
        let _ = app.rt.open(&url);
    })
}

/// `lifecycle(event)`: the app came to the front (`resume`) or went behind
/// (`background`): its `on resume` or `on background`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_lifecycle<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    event: JString<'l>,
) -> jobject {
    let event = string(&mut env, &event);
    if APP.with_borrow(|a| a.is_none()) {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.rt.lifecycle(&event))
}

/// A link that came before the app started (it launched the app): opened
/// once it has.
fn follow_link(app: &mut App) {
    if let Some(url) = LINK.take() {
        let _ = app.rt.open(&url);
    }
    for (name, args) in EVENTS.take() {
        app.event(|rt| rt.device_event(&name, &args));
    }
}

/// `back()`: null when there's nothing to go back to, so Android leaves.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_back<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let can = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.depth() > 1));
    if !can {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.rt.back())
}

/// `tick(seconds)`: time passed; finishes waits and timers. Null when
/// nothing changed.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_tick<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    seconds: jdouble,
) -> jobject {
    let busy = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.busy()));
    if !busy {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.rt.host_tick(seconds))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_resize<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    width: jfloat,
    height: jfloat,
) -> jobject {
    frame(&mut env, |app| app.resize(width, height))
}

/// Seconds until the runtime needs a tick: -1 when nothing waits, 0 for
/// every frame (a request or `background { }` is out).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_wakeIn<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
) -> jdouble {
    APP.with_borrow(|a| a.as_ref().and_then(|a| a.rt.wake_in()).unwrap_or(-1.0))
}

/// What this library was built from (`hosts/build_stamp.rs`): the dev host
/// tells `twila dev`, which says when it doesn't match.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_build<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    env.new_string(env!("TWILA_BUILD"))
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// Whether async work or timers are pending, so Kotlin keeps ticking.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_busy<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
) -> jboolean {
    APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.busy())) as jboolean
}

/// The build error or crash to show, if any.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_error<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let msg = ERROR.with_borrow(|e| e.clone()).or_else(|| {
        APP.with_borrow(|a| {
            // A release build shows its own crash view, not the details.
            a.as_ref()
                .filter(|a| !a.rt.release)
                .and_then(|a| a.rt.crash.as_ref().map(|c| c.to_string()))
        })
    });
    match msg {
        Some(m) => env
            .new_string(m)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

/// Runtime log lines since the last call (requests, failed events,
/// reloads), one per line; null when there are none.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_logs<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let lines = APP.with_borrow_mut(|a| {
        a.as_mut()
            .map(|a| {
                let lines = std::mem::take(&mut a.rt.log);
                #[cfg(feature = "dev")]
                {
                    a.drive_log.extend(lines.iter().cloned());
                    let over = a.drive_log.len().saturating_sub(1000);
                    a.drive_log.drain(..over);
                }
                lines
            })
            .unwrap_or_default()
    });
    if lines.is_empty() {
        return std::ptr::null_mut();
    }
    env.new_string(lines.join("\n"))
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

/// `drive(["tap", "Add"])` (dev builds): one `twila drive` command on the
/// device's runtime; gives the ops, and `driveReply()` the answer:
/// `ok\n<text>`, `err\n<text>`, or `type\n<node>\n<text>` for Kotlin to
/// type into the field.
#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_drive<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    command: JString<'l>,
) -> jobject {
    let command = string(&mut env, &command);
    let args: Vec<String> = match twila_vm::json::parse(&command) {
        Some(twila_vm::Value::List(items)) => items.iter().map(|v| v.to_string()).collect(),
        _ => Vec::new(),
    };
    DRIVE.set("err\nthe app isn't running".into());
    frame(&mut env, |app| {
        let reply = match app.drive(&args) {
            Drive::Done(t) => format!("ok\n{t}"),
            Drive::Failed(e) => format!("err\n{e}"),
            Drive::Type(id, text) => format!("type\n{id}\n{text}"),
            Drive::Toggle(id) => format!("toggle\n{id}"),
            Drive::Relaunch => "relaunch".into(),
            Drive::SelectTab(id, i) => format!("tab\n{id}\n{i}"),
            Drive::ScrollTo(list, i) => format!("scroll\n{list}\n{i}"),
        };
        DRIVE.set(reply);
    })
}

/// `tabShown(tabs, index)`: a person chose that tab; the driver sees
/// only it, and with `Tabs(stacks: true)` that tab's stack shows.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_tabShown<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    tabs: jint,
    index: jint,
) -> jobject {
    frame(&mut env, |app| {
        app.tab_shown(tabs as u32, index.max(0) as usize)
    })
}

/// `tabAgain(tabs)`: a person tapped the tab already showing.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_tabAgain<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    tabs: jint,
) -> jobject {
    frame(&mut env, |app| app.tab_again(tabs as u32))
}

/// `relaunch()`: after a `relaunch` reply, once Kotlin has cleared its
/// views, the app starts over (`twila test` on a device).
#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_relaunch<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    frame(&mut env, |app| app.relaunch())
}

#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_driveReply<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jobject {
    let reply = DRIVE.with_borrow(|d| d.clone());
    env.new_string(reply)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

// ------------------------------------------------------------------ games

/// `setAssetsDir(path)`: where the app's `assets` folder is on the phone;
/// before `start`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setAssetsDir<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    path: JString<'l>,
) {
    let p = string(&mut env, &path);
    let _ = ASSETS.set(std::path::PathBuf::from(p));
}

/// `canvasAttach(game, surface, width, height, scale)`: draw game `game`
/// (a `Canvas` node's `game`) into `surface`, `width` x `height` pixels at
/// `scale` pixels a dp. False when the GPU couldn't start.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasAttach<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    game: jint,
    surface: jni::objects::JObject<'l>,
    width: jfloat,
    height: jfloat,
    scale: jfloat,
) -> jboolean {
    #[cfg(all(feature = "game", target_os = "android"))]
    return u8::from(game::attach(
        &mut env,
        game as u32,
        &surface,
        width,
        height,
        scale,
    ));
    #[cfg(not(all(feature = "game", target_os = "android")))]
    {
        let _ = (&mut env, game, surface, width, height, scale);
        0
    }
}

/// `canvasResize(game, width, height, scale)`: the surface changed size.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasResize<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    game: jint,
    width: jfloat,
    height: jfloat,
    scale: jfloat,
) {
    #[cfg(all(feature = "game", target_os = "android"))]
    game::resize(game as u32, width, height, scale);
    #[cfg(not(all(feature = "game", target_os = "android")))]
    let _ = (game, width, height, scale);
}

/// `canvasFrame(game, seconds)`: every display frame, run the game on and
/// draw it. Ops when the game changed the rest of the app, else null.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasFrame<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    game: jint,
    seconds: jdouble,
) -> jobject {
    #[cfg(all(feature = "game", target_os = "android"))]
    let changed = game::frame_of(game as u32, seconds);
    #[cfg(not(all(feature = "game", target_os = "android")))]
    let changed = {
        let _ = (game, seconds);
        false
    };
    if changed {
        frame(&mut env, |_| {})
    } else {
        std::ptr::null_mut()
    }
}

/// `canvasTouch(game, phase, id, x, y)`: a finger in the canvas view, in
/// dp; phase 0 down, 1 moved, 2 up.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasTouch<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    game: jint,
    phase: jint,
    id: jni::sys::jlong,
    x: jfloat,
    y: jfloat,
) {
    #[cfg(all(feature = "game", target_os = "android"))]
    game::touch(game as u32, phase, id as u64, x, y);
    #[cfg(not(all(feature = "game", target_os = "android")))]
    let _ = (game, phase, id, x, y);
}

/// `canvasDetach(game)`: the surface is going; stop drawing into it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasDetach<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    game: jint,
) {
    #[cfg(all(feature = "game", target_os = "android"))]
    game::detach(game as u32);
    #[cfg(not(all(feature = "game", target_os = "android")))]
    let _ = game;
}

/// `canvasIdle()`: a while after the last canvas went; the GPU device goes
/// if none came back.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_canvasIdle<'l>(_: JNIEnv<'l>, _: JClass<'l>) {
    #[cfg(all(feature = "game", target_os = "android"))]
    game::release_if_idle();
}

/// `setTilt(x, y)`: where the phone leans, gravity's x and y from -1 to 1.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setTilt<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    x: jdouble,
    y: jdouble,
) {
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.rt.set_tilt(x, y);
        }
    });
}

/// `streamEvent(id, kind, event, text, eventId)`: what socket or event
/// stream `id` said, on the main thread. `kind` 0 it opened, 1 a message
/// (`event` an event stream's name or null, `eventId` its id or null), 2 it
/// closed or couldn't connect (`text` says why).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_streamEvent<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    id: jni::sys::jlong,
    kind: jint,
    event: JString<'l>,
    text: JString<'l>,
    event_id: JString<'l>,
) -> jobject {
    use twila_runtime::StreamEvent;
    let e = match kind {
        0 => StreamEvent::Opened,
        1 => StreamEvent::Message {
            event: Some(string(&mut env, &event))
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "message".into()),
            data: string(&mut env, &text),
            id: (!event_id.is_null()).then(|| string(&mut env, &event_id)),
        },
        _ => StreamEvent::Closed(string(&mut env, &text)),
    };
    frame(&mut env, |app| app.rt.stream_event(id as u64, e))
}

/// `setOnline(online)`: the phone's connection came or went
/// (ConnectivityManager). Before start, how the app starts.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_setOnline<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    online: jboolean,
) -> jobject {
    let online = online != 0;
    ONLINE.store(online, std::sync::atomic::Ordering::Relaxed);
    if APP.with_borrow(|a| a.is_none()) {
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| app.rt.set_connected(online))
}

/// `deviceEvent(name, args)`: something the phone tells the app by itself
/// (ADR-032): `location` with `{"latitude":..., "longitude":..., "accuracy":...}`;
/// (ADR-034) `pushToken` with `{"token": ...}`, `push` with a message that
/// came while the app was open, `backgroundRefresh` when the phone gives
/// the app a moment in the background; (ADR-036) `purchase` with a
/// transaction. Before the app starts, they wait for it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_deviceEvent<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    name: JString<'l>,
    args: JString<'l>,
) -> jobject {
    let name = string(&mut env, &name);
    let args = string(&mut env, &args);
    if APP.with_borrow(|a| a.is_none()) {
        EVENTS.with_borrow_mut(|e| e.push((name, args)));
        return std::ptr::null_mut();
    }
    frame(&mut env, |app| {
        app.event(|rt| rt.device_event(&name, &args))
    })
}

/// `startBackground()`: the phone woke the app in the background (ADR-034,
/// ADR-037): with no app running, the built-in program starts with no
/// screen. The host then sends what it woke the app for
/// (`backgroundRefresh`, `region`) through `deviceEvent`. False when
/// there's no program to start (the dev host).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_startBackground<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
) -> jboolean {
    if APP.with_borrow(|a| a.is_some()) {
        return 1;
    }
    let Some((bytes, natives)) = EMBEDDED.get() else {
        return 0;
    };
    let Some(module) = Module::from_bytes(bytes) else {
        return 0;
    };
    let mut app = App::with_vm(twila_vm::Vm::with_natives(module, natives), 0.0, 0.0);
    if let Some(w) = net::worker(&mut env) {
        app.rt.set_net(Box::new(w));
    }
    app.rt.release = true;
    prepare(&mut env, &mut app);
    APP.set(Some(app));
    frame(&mut env, |app| app.launch_in_background());
    1
}

/// `nativeReply(id, json)`: native code answers call `id` (posted after the
/// call that asked returned, never from inside it).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_nativeReply<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    id: jni::sys::jlong,
    reply: JString<'l>,
) -> jobject {
    let reply = string(&mut env, &reply);
    frame(&mut env, |app| app.rt.native_reply(id as u64, &reply))
}

/// `nativeEvent(node, event, argsJson)`: a native view's event.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_nativeEvent<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    node: jint,
    event: JString<'l>,
    args: JString<'l>,
) -> jobject {
    let event = string(&mut env, &event);
    let args = string(&mut env, &args);
    frame(&mut env, |app| {
        app.event(|rt| rt.native_event(node as u32, &event, &args))
    })
}

/// `refresh(list)`: a list pulled down runs its `refresh`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_refresh<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    list: jint,
) -> jobject {
    frame(&mut env, |app| app.event(|rt| rt.pull_refresh(list as u32)))
}

/// `more(list)`: a list's last rows came near the screen; its `more` runs
/// (ADR-041). Again while it runs does nothing.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_more<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    list: jint,
) -> jobject {
    frame(&mut env, |app| app.event(|rt| rt.load_more(list as u32)))
}

/// `rowActions(list, index)`: "label\tstyle" per line, for a swiped row.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_rowActions<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
    list: jint,
    index: jint,
) -> jni::sys::jstring {
    let text = APP.with_borrow_mut(|app| {
        app.as_mut()
            .and_then(|a| a.rt.row_actions(list as u32, index as usize).ok())
            .map(|a| {
                a.iter()
                    .map(|(l, s)| format!("{}\t{s}", l.replace(['\t', '\n'], " ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    });
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

/// `rowAction(list, index, k)`: a swiped row's button `k` was tapped.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_rowAction<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    list: jint,
    index: jint,
    k: jint,
) -> jobject {
    frame(&mut env, |app| {
        app.event(|rt| rt.row_action(list as u32, index as usize, k as usize))
    })
}
