//! The iOS host's way into the runtime: a plain C ABI (docs/03 §3), the
//! same calls as the Android host's JNI. Each call runs one event or frame
//! and gives back the mount ops, as bytes owned by this library, valid
//! until the next call. Text is measured by the host (`twila_set_measure`)
//! and requests made by it (`twila_set_fetch`). Everything but fetching
//! runs on the main thread (ADR-006).

#![allow(unsafe_code)]

#[cfg(all(feature = "game", target_vendor = "apple"))]
mod game;

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

use twila_host::App;
use twila_layout::Measure;
use twila_runtime::{HttpReply, HttpRequest};
use twila_ui_proto::Prop;
use twila_vm::bytecode::Module;

/// Ops for the host: `ptr` is null when there's nothing (no app, or the
/// call had no effect the host needs).
#[repr(C)]
pub struct TwilaBytes {
    pub ptr: *const u8,
    pub len: usize,
}

const NONE: TwilaBytes = TwilaBytes {
    ptr: std::ptr::null(),
    len: 0,
};

/// `measure(text, len, font, bold, max_width or -1, &width, &height)`.
/// `(text, len, font, bold, family, family_len, max_width, width, height)`:
/// `family` is a font file of the app's (empty for the system's).
pub type MeasureFn =
    extern "C" fn(*const u8, usize, f32, bool, *const u8, usize, f32, *mut f32, *mut f32);

/// `fetch(id, method, url, headers, body, body_len, to, timeout_ms)`, on
/// worker threads: `headers` are "name: value" lines, `body` may be null,
/// `to` (null unless a download) is the file the body goes to. Gives a
/// `malloc`ed reply, freed here: the status, header lines, a blank line,
/// the body (see `HttpReply::parse`). `id` is for `twila_http_progress`
/// and `twila_http_cancelled`.
pub type FetchFn = extern "C" fn(
    u64,
    *const c_char,
    *const c_char,
    *const c_char,
    *const u8,
    usize,
    *const c_char,
    i32,
) -> *mut c_char;

/// `open(id, socket, url, headers)`: connect a WebSocket (`socket`) or
/// server-sent events, on the main thread; `headers` are "name: value"
/// lines. What it says comes back through `twila_stream_event(id, ...)`.
pub type StreamOpenFn = extern "C" fn(u64, bool, *const c_char, *const c_char);
/// `send(id, text)`: a socket's text message.
pub type StreamSendFn = extern "C" fn(u64, *const c_char);
/// `close(id)`: nothing more is wanted from it.
pub type StreamCloseFn = extern "C" fn(u64);

/// `native(id, module, name, args)`: native code runs `module.name` with
/// `args` (a JSON object) on the main thread. It gives a `malloc`ed string,
/// freed here: `=` and the reply as JSON, or `~` when it will answer later
/// with `twila_native_reply(id, ...)`; null when it has no such function.
pub type NativeFn = extern "C" fn(u64, *const c_char, *const c_char, *const c_char) -> *mut c_char;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static LINK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// What the phone told the app before it started (`twila_device_event`).
    static EVENTS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static REWRITES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static DRIVE: RefCell<String> = const { RefCell::new(String::new()) };
    /// The phone's language ("fr-FR"), kept for apps started later.
    static LOCALE: RefCell<String> = const { RefCell::new(String::new()) };
    /// Room the tab bar takes under a tab's content (`twila_tab_bar`), for
    /// every app started from now on.
    static TAB_ROOM: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    /// How much of a tab's page the floating bar covers (`twila_tab_cover`).
    static TAB_COVER: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

static MEASURE: OnceLock<MeasureFn> = OnceLock::new();
/// Where a game's images and sounds are (`twila_set_assets_dir`).
static ASSETS: OnceLock<std::path::PathBuf> = OnceLock::new();
static FETCH: OnceLock<FetchFn> = OnceLock::new();
static STREAMS: OnceLock<(StreamOpenFn, StreamSendFn, StreamCloseFn)> = OnceLock::new();
/// The phone has a connection (NWPathMonitor), for apps started later too.
static ONLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// The host's sockets and event streams, through [`StreamOpenFn`] and the rest.
struct PhoneStreams(StreamOpenFn, StreamSendFn, StreamCloseFn);

impl twila_std::http::Streams for PhoneStreams {
    fn open(&mut self, id: u64, req: &twila_runtime::StreamRequest) -> bool {
        let headers: String = req
            .headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}\n"))
            .collect();
        let (Ok(url), Ok(headers)) = (CString::new(req.url.as_str()), CString::new(headers)) else {
            return false;
        };
        (self.0)(id, req.socket, url.as_ptr(), headers.as_ptr());
        true
    }

    fn send(&mut self, id: u64, text: &str) {
        if let Ok(t) = CString::new(text) {
            (self.1)(id, t.as_ptr());
        }
    }

    fn close(&mut self, id: u64) {
        (self.2)(id);
    }
}
static NATIVE: OnceLock<NativeFn> = OnceLock::new();

/// The host's native code, through [`NativeFn`] (ADR-017).
struct Phone(NativeFn);

impl twila_runtime::Native for Phone {
    fn call(
        &mut self,
        id: u64,
        module: &str,
        name: &str,
        args: &str,
    ) -> twila_runtime::NativeAnswer {
        use twila_runtime::NativeAnswer;
        let (Ok(m), Ok(n), Ok(a)) = (CString::new(module), CString::new(name), CString::new(args))
        else {
            return NativeAnswer::Missing;
        };
        let out = (self.0)(id, m.as_ptr(), n.as_ptr(), a.as_ptr());
        if out.is_null() {
            return NativeAnswer::Missing;
        }
        // SAFETY: the host returns a `malloc`ed NUL-terminated string that it
        // gives up; it's read once here and freed with `free`.
        let reply = unsafe { CStr::from_ptr(out) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: as above: `out` came from `malloc` and isn't used again.
        unsafe { free(out.cast()) };
        match reply.split_at_checked(1) {
            Some(("=", json)) => NativeAnswer::Now(json.to_string()),
            Some(("~", _)) => NativeAnswer::Later,
            _ => NativeAnswer::Missing,
        }
    }
}
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe extern "C" {
    fn free(p: *mut c_void);
}

/// Measures with the host's TextKit, or estimates without one.
struct Host;

impl Measure for Host {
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
        let Some(f) = MEASURE.get() else {
            return twila_layout::Approx.text(text, font, max_width);
        };
        let (mut w, mut h) = (0.0f32, 0.0f32);
        f(
            text.as_ptr(),
            text.len(),
            font,
            bold,
            family.as_ptr(),
            family.len(),
            max_width.unwrap_or(-1.0),
            &mut w,
            &mut h,
        );
        (w, h)
    }
}

/// A C string from the host; empty for null.
/// `len` bytes from Swift, copied; `None` for null.
fn byte_slice(p: *const u8, len: usize) -> Option<Vec<u8>> {
    if p.is_null() {
        return None;
    }
    // SAFETY: Swift passes a buffer of `len` bytes that stays alive for
    // the call, and this copies it before returning.
    Some(unsafe { std::slice::from_raw_parts(p, len) }.to_vec())
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the host passes a valid NUL-terminated string that outlives
    // this call (Swift's `String` bridged with `withCString` or a literal).
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// A string for the host, freed with `twila_free_string`; null for `None`.
fn owned(s: Option<String>) -> *mut c_char {
    match s {
        Some(s) => {
            CString::new(s.replace('\0', "")).map_or(std::ptr::null_mut(), CString::into_raw)
        }
        None => std::ptr::null_mut(),
    }
}

fn give(bytes: Vec<u8>) -> TwilaBytes {
    OUT.with_borrow_mut(|out| {
        *out = bytes;
        TwilaBytes {
            ptr: out.as_ptr(),
            len: out.len(),
        }
    })
}

/// Run `f` on the app, lay out, and give the host the ops.
fn frame(f: impl FnOnce(&mut App)) -> TwilaBytes {
    let r = guard(None, || {
        APP.with_borrow_mut(|app| {
            let app = app.as_mut()?;
            app.rt.call_began();
            f(app);
            let ops = app.flush(&mut Host);
            app.rt.call_ended();
            Some(ops)
        })
    });
    match r {
        Some(b) => give(b),
        None => NONE,
    }
}

/// `f`, with a panic (a runtime bug) stopped here: unwinding into Swift
/// would abort the app. It becomes the error `twila_error` gives, and the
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

/// Build `source` (dev builds) and launch it on a `width` x `height` point
/// screen, answering requests from `mocks` (JSON) where they match.
#[unsafe(no_mangle)]
pub extern "C" fn twila_start(
    source: *const c_char,
    mocks: *const c_char,
    width: f32,
    height: f32,
) -> TwilaBytes {
    guard(NONE, || start(source, mocks, width, height))
}

/// Launch the program built into this library (release builds), or the
/// over-the-air update `twila_updates_launch` picked (ADR-035). An update
/// that panics before its first screen is rolled back at the next launch.
#[unsafe(no_mangle)]
pub extern "C" fn twila_start_embedded(width: f32, height: f32) -> TwilaBytes {
    guard(None, || Some(start_embedded(width, height))).unwrap_or_else(|| {
        twila_host::updates::failed_to_start();
        NONE
    })
}

/// New code, same state.
#[unsafe(no_mangle)]
pub extern "C" fn twila_reload(source: *const c_char) -> TwilaBytes {
    guard(NONE, || reload(source))
}

/// After `twila_set_files_dir`, before start: pick the program to run (an
/// update, or the built-in one). The update's assets folder, or null to
/// keep the app's own.
#[unsafe(no_mangle)]
pub extern "C" fn twila_updates_launch() -> *mut c_char {
    guard(std::ptr::null_mut(), updates_launch)
}

/// Given the manifest's text: the bundle's address to download, or null.
/// Any thread.
#[unsafe(no_mangle)]
pub extern "C" fn twila_updates_wants(manifest: *const c_char) -> *mut c_char {
    guard(std::ptr::null_mut(), || updates_wants(manifest))
}

/// The downloaded bundle: checked and kept for the next launch. True if
/// kept. Any thread.
#[unsafe(no_mangle)]
pub extern "C" fn twila_updates_stage(
    manifest: *const c_char,
    bytes: *const u8,
    len: usize,
) -> bool {
    guard(false, || updates_stage(manifest, bytes, len))
}

fn fetch(wire: u64, req: &HttpRequest) -> HttpReply {
    let Some(f) = FETCH.get() else {
        return HttpReply::failed("the network isn't set up");
    };
    let headers: String = req
        .headers
        .iter()
        .map(|(k, v)| format!("{k}: {v}\n"))
        .collect();
    let to = req.to.as_ref().map(|p| p.to_string_lossy().into_owned());
    let (Ok(method), Ok(url), Ok(headers)) = (
        CString::new(req.method.as_str()),
        CString::new(req.url.as_str()),
        CString::new(headers),
    ) else {
        return HttpReply::failed("the request couldn't be made");
    };
    let to = to.and_then(|t| CString::new(t).ok());
    let body = req.body.as_deref();
    let out = f(
        wire,
        method.as_ptr(),
        url.as_ptr(),
        headers.as_ptr(),
        body.map_or(std::ptr::null(), |b| b.as_ptr()),
        body.map_or(0, |b| b.len()),
        to.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
        req.timeout.as_millis().min(i32::MAX as u128) as i32,
    );
    if out.is_null() {
        return HttpReply::failed(twila_runtime::net::OFFLINE);
    }
    // SAFETY: the host returns a `malloc`ed NUL-terminated string that it
    // gives up; it's read once here and freed with `free`.
    let reply = unsafe { CStr::from_ptr(out) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: as above: `out` came from `malloc` and isn't used again.
    unsafe { free(out.cast()) };
    HttpReply::parse(&reply)
}

/// How far request `id` has got (0 to 1): any thread.
#[unsafe(no_mangle)]
pub extern "C" fn twila_http_progress(id: u64, fraction: f64) {
    twila_std::http::progress(id, fraction);
}

/// Request `id`'s screen went away: stop it. Any thread.
#[unsafe(no_mangle)]
pub extern "C" fn twila_http_cancelled(id: u64) -> bool {
    twila_std::http::cancelled(id)
}

fn prepare(app: &mut App) {
    if let Some(room) = TAB_ROOM.get() {
        app.layout.set_tab_bar(room);
    }
    app.layout.set_tab_cover(TAB_COVER.get());
    app.layout.set_text_scale(f32::from_bits(
        TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed),
    ));
    if FETCH.get().is_some() {
        let mut worker = twila_std::http::Worker::new(Arc::new(fetch));
        if let Some((open, send, close)) = STREAMS.get() {
            worker = worker.with_streams(Box::new(PhoneStreams(*open, *send, *close)));
        }
        app.rt.set_net(Box::new(worker));
    }
    app.rt
        .set_connected(ONLINE.load(std::sync::atomic::Ordering::Relaxed));
    app.rt
        .set_dark(DARK.load(std::sync::atomic::Ordering::Relaxed));
    LOCALE.with_borrow(|l| {
        if !l.is_empty() {
            app.set_locale(l);
        }
    });
    // Before launch: the first screen's requests are redirected too.
    app.rt.rewrites = REWRITES.with_borrow(|r| r.clone());
    if let Some(f) = NATIVE.get() {
        app.rt.native = Some(Box::new(Phone(*f)));
    }
    if let Some(dir) = ASSETS.get() {
        app.rt.assets = Some(std::rc::Rc::new(twila_runtime::canvas::Folder(dir.clone())));
    }
}

// ------------------------------------------------------------ entry points

#[unsafe(no_mangle)]
pub extern "C" fn twila_set_measure(f: MeasureFn) {
    let _ = MEASURE.set(f);
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_set_fetch(f: FetchFn) {
    let _ = FETCH.set(f);
}

/// Sockets and server-sent events: once, before anything starts.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_streams(open: StreamOpenFn, send: StreamSendFn, close: StreamCloseFn) {
    let _ = STREAMS.set((open, send, close));
}

/// What stream `id` said, on the main thread: `kind` 0 it opened, 1 a
/// message (`event` an event stream's name or null, `text` the message,
/// `event_id` its `id:` or null), 2 it closed or couldn't connect (`text`
/// says why).
#[unsafe(no_mangle)]
pub extern "C" fn twila_stream_event(
    id: u64,
    kind: i32,
    event: *const c_char,
    message: *const c_char,
    event_id: *const c_char,
) -> TwilaBytes {
    use twila_runtime::StreamEvent;
    let e = match kind {
        0 => StreamEvent::Opened,
        1 => StreamEvent::Message {
            event: Some(text(event))
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "message".into()),
            data: text(message),
            id: (!event_id.is_null()).then(|| text(event_id)),
        },
        _ => StreamEvent::Closed(text(message)),
    };
    frame(|app| app.rt.stream_event(id, e))
}

/// The phone's connection came or went (NWPathMonitor). Before start,
/// how the app starts.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_online(online: bool) -> TwilaBytes {
    ONLINE.store(online, std::sync::atomic::Ordering::Relaxed);
    if APP.with_borrow(|a| a.is_none()) {
        return NONE;
    }
    frame(|app| app.rt.set_connected(online))
}

/// Something the phone tells the app by itself (ADR-032): `location`
/// with `{"latitude":..., "longitude":..., "accuracy":...}`;
/// `pushToken` with `{"token": ...}`, `push` with a message that came
/// while the app was open, `backgroundRefresh` when the phone gives the
/// app a moment in the background (ADR-034); `purchase` with a
/// transaction (ADR-036). Before the app starts, they wait for it.
#[unsafe(no_mangle)]
pub extern "C" fn twila_device_event(name: *const c_char, args: *const c_char) -> TwilaBytes {
    let (name, args) = (text(name), text(args));
    if APP.with_borrow(|a| a.is_none()) {
        EVENTS.with_borrow_mut(|e| e.push((name, args)));
        return NONE;
    }
    frame(|app| app.event(|rt| rt.device_event(&name, &args)))
}

/// The phone woke the app in the background (ADR-034, ADR-037): with no
/// app running, the built-in program starts with no screen. The host then
/// sends what it woke the app for (`backgroundRefresh`, `region`) through
/// `twila_device_event`. False when there's no program to start (the dev
/// host).
#[unsafe(no_mangle)]
pub extern "C" fn twila_start_background() -> bool {
    if APP.with_borrow(|a| a.is_some()) {
        return true;
    }
    let Some((bytes, natives)) = EMBEDDED.get() else {
        return false;
    };
    let Some(module) = Module::from_bytes(bytes) else {
        return false;
    };
    let mut app = App::with_vm(twila_vm::Vm::with_natives(module, natives), 0.0, 0.0);
    app.rt.release = true;
    prepare(&mut app);
    APP.set(Some(app));
    frame(|app| app.launch_in_background());
    true
}

/// Native code (ADR-017): once, before anything starts.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_native(f: NativeFn) {
    let _ = NATIVE.set(f);
}

/// Native code answers call `id` with `reply` (JSON). Never from inside
/// the `NativeFn` call itself: post it to the main queue.
#[unsafe(no_mangle)]
pub extern "C" fn twila_native_reply(id: u64, reply: *const c_char) -> TwilaBytes {
    let reply = text(reply);
    frame(|app| app.rt.native_reply(id, &reply))
}

/// A native view's event: its `fn(...)` parameter `event`, with `args` (a
/// JSON list).
#[unsafe(no_mangle)]
pub extern "C" fn twila_native_event(
    node: u32,
    event: *const c_char,
    args: *const c_char,
) -> TwilaBytes {
    let (event, args) = (text(event), text(args));
    frame(|app| app.event(|rt| rt.native_event(node, &event, &args)))
}

/// The app's files folder, for stored state; before `twila_start`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_files_dir(path: *const c_char) {
    twila_host::set_files(std::path::PathBuf::from(text(path)));
}

/// The device's time zone now, for showing dates.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_utc_offset(seconds: i64) {
    twila_vm::value::set_utc_offset(seconds);
}

/// The phone's model ("iPhone17,1"), for `device.info()`; its `os` is "ios".
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_device_model(model: *const c_char) {
    twila_vm::value::set_device(&text(model), "ios");
}

/// Before start, the mode to start in; after, the whole tree again.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_dark(dark: bool) -> TwilaBytes {
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    if APP.with_borrow(|a| a.is_none()) {
        return NONE;
    }
    frame(|app| app.rt.set_dark(dark))
}

/// The phone's language ("fr-FR", from `Locale.preferredLanguages`):
/// before start, the one to start in; after, the app shows itself in it
/// (ADR-024).
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_locale(code: *const c_char) -> TwilaBytes {
    let code = text(code);
    LOCALE.set(code.clone());
    if APP.with_borrow(|a| a.is_none()) {
        return NONE;
    }
    frame(|app| app.set_locale(&code))
}

/// "name #hex" per line, for the current mode.
#[unsafe(no_mangle)]
pub extern "C" fn twila_palette() -> *mut c_char {
    owned(APP.with_borrow(|a| a.as_ref().map(|a| a.rt.palette())))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_remount() -> TwilaBytes {
    frame(|app| app.rt.remount())
}

/// "from to" per line: requests to `from` go to `to` (dev builds).
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_rewrites(lines: *const c_char) {
    let rewrites: Vec<(String, String)> = text(lines)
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

/// Build `source` (dev builds) and launch it on a `width` x `height` point
/// screen, answering requests from `mocks` (JSON) where they match.
fn start(source: *const c_char, mocks: *const c_char, width: f32, height: f32) -> TwilaBytes {
    let source = text(source);
    let mocks = text(mocks);
    match twila_host::compile(&source) {
        Ok(module) => {
            ERROR.set(None);
            let mut app = App::new(module, width, height);
            for m in twila_runtime::Mock::parse_list(&mocks).unwrap_or_default() {
                app.rt.add_mock(m);
            }
            prepare(&mut app);
            app.launch();
            APP.set(Some(app));
            frame(follow_link)
        }
        Err(e) => {
            ERROR.set(Some(e));
            NONE
        }
    }
}

/// A release build's program, from its generated code.
type Embedded = (&'static [u8], &'static [Option<twila_vm::Native>]);
static EMBEDDED: OnceLock<Embedded> = OnceLock::new();

/// Called by a release build's generated crate before `twila_start_embedded`.
pub fn embed(module: &'static [u8], natives: &'static [Option<twila_vm::Native>]) {
    let _ = EMBEDDED.set((module, natives));
}

/// Launch the program built into this library (release builds), or the
/// over-the-air update `twila_updates_launch` picked (ADR-035).
fn start_embedded(width: f32, height: f32) -> TwilaBytes {
    let Some((bytes, natives)) = EMBEDDED.get() else {
        ERROR.set(Some("no program is built into this library".into()));
        return NONE;
    };
    // An update runs on the VM alone: the compiled functions are the
    // built-in program's.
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
                return NONE;
            };
            twila_vm::Vm::with_natives(module, natives)
        }
    };
    ERROR.set(None);
    let mut app = App::with_vm(vm, width, height);
    app.rt.release = true;
    prepare(&mut app);
    app.launch();
    APP.set(Some(app));
    let out = frame(follow_link);
    if updated {
        let crashed = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.crash.is_some()));
        twila_host::updates::started(crashed);
    }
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

/// After `twila_set_files_dir`, before start: pick the program to run (an
/// update, or the built-in one). The update's assets folder, or null to
/// keep the app's own.
fn updates_launch() -> *mut c_char {
    owned(twila_host::updates::launch_here().map(|p| p.to_string_lossy().into_owned()))
}

/// Where to look for an update (`<url>/<channel>/manifest.json`), or null when the
/// app takes none.
#[unsafe(no_mangle)]
pub extern "C" fn twila_updates_url() -> *mut c_char {
    owned(twila_host::updates::manifest_url())
}

/// Given the manifest's text: the bundle's address to download, or null.
/// Any thread.
fn updates_wants(manifest: *const c_char) -> *mut c_char {
    owned(twila_host::updates::wants_here(&text(manifest)))
}

/// The downloaded bundle: checked and kept for the next launch. True if
/// kept. Any thread.
fn updates_stage(manifest: *const c_char, bytes: *const u8, len: usize) -> bool {
    let Some(bundle) = byte_slice(bytes, len) else {
        return false;
    };
    match twila_host::updates::stage_here(&text(manifest), &bundle) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Twila: {e}");
            false
        }
    }
}

/// New code, same state.
fn reload(source: *const c_char) -> TwilaBytes {
    match twila_host::compile(&text(source)) {
        Ok(module) => {
            ERROR.set(None);
            frame(|app| app.reload(module))
        }
        Err(e) => {
            ERROR.set(Some(e));
            NONE
        }
    }
}

/// A list pulled down: its `refresh` runs; `refreshing: false` comes
/// when it's done.
#[unsafe(no_mangle)]
pub extern "C" fn twila_refresh(list: u32) -> TwilaBytes {
    frame(|app| app.event(|rt| rt.pull_refresh(list)))
}

/// A list's last rows came near the screen: its `more` runs (ADR-041);
/// `loadingMore: false` comes when it's done. Again meanwhile does nothing.
#[unsafe(no_mangle)]
pub extern "C" fn twila_more(list: u32) -> TwilaBytes {
    frame(|app| app.event(|rt| rt.load_more(list)))
}

/// What swiping row `index` of `list` shows: "label\tstyle" per line.
#[unsafe(no_mangle)]
pub extern "C" fn twila_row_actions(list: u32, index: u32) -> *mut c_char {
    let r = APP.with_borrow_mut(|app| {
        app.as_mut()
            .and_then(|a| a.rt.row_actions(list, index as usize).ok())
    });
    owned(r.map(|a| {
        a.iter()
            .map(|(l, s)| format!("{}\t{s}", l.replace(['\t', '\n'], " ")))
            .collect::<Vec<_>>()
            .join("\n")
    }))
}

/// Swiped row `index` of `list`: its button `k` was tapped.
#[unsafe(no_mangle)]
pub extern "C" fn twila_row_action(list: u32, index: u32, k: u32) -> TwilaBytes {
    frame(|app| app.event(|rt| rt.row_action(list, index as usize, k as usize)))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_tap(node: u32) -> TwilaBytes {
    frame(|app| app.event(|rt| rt.tap(node)))
}

/// A gesture on a component: `kind` and `v` as `Gesture::from_host`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_gesture(
    node: u32,
    kind: u32,
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
) -> TwilaBytes {
    let Some(g) = twila_runtime::Gesture::from_host(kind, [a, b, c, d, e, f]) else {
        return NONE;
    };
    frame(|app| app.event(|rt| rt.gesture(node, g)))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_change_text(node: u32, value: *const c_char) -> TwilaBytes {
    let value = text(value);
    frame(|app| app.change(node, Prop::Str(value)))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_change_bool(node: u32, on: bool) -> TwilaBytes {
    frame(|app| app.change(node, Prop::Bool(on)))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_change_number(node: u32, value: f64) -> TwilaBytes {
    frame(|app| app.change(node, Prop::Num(value)))
}

/// Row `index` of list `list`, into cell `recycled` (or new nodes when
/// -1). The bytes start with the cell's id (4 bytes, little-endian).
#[unsafe(no_mangle)]
pub extern "C" fn twila_bind_row(list: u32, index: i32, recycled: i32) -> TwilaBytes {
    let mut cell = None;
    let r = catch_unwind(AssertUnwindSafe(|| {
        APP.with_borrow_mut(|app| {
            let app = app.as_mut()?;
            let recycled = (recycled >= 0).then_some(recycled as u32);
            cell = app.rt.bind_row(list, index.max(0) as usize, recycled);
            cell?;
            Some(app.flush(&mut Host))
        })
    }));
    match (r, cell) {
        (Ok(Some(ops)), Some(id)) => {
            let mut bytes = id.to_le_bytes().to_vec();
            bytes.extend(ops);
            give(bytes)
        }
        _ => NONE,
    }
}

/// A link opened the app (`ridge://card/9967`): the app's
/// `on open(link)`. Before the app starts, it waits for it.
#[unsafe(no_mangle)]
pub extern "C" fn twila_open(url: *const c_char) -> TwilaBytes {
    let url = text(url);
    // Not started, or started in the background with no screen (ADR-034):
    // the link waits for the app to show.
    if APP.with_borrow(|a| a.as_ref().is_none_or(|a| a.rt.in_background())) {
        LINK.set(Some(url));
        return NONE;
    }
    frame(|app| {
        let _ = app.rt.open(&url);
    })
}

/// The app came to the front (`resume`) or went behind (`background`):
/// its `on resume` or `on background`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_lifecycle(event: *const c_char) -> TwilaBytes {
    let event = text(event);
    if APP.with_borrow(|a| a.is_none()) {
        return NONE;
    }
    frame(|app| app.rt.lifecycle(&event))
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

/// Null bytes when there's no screen to go back to.
#[unsafe(no_mangle)]
pub extern "C" fn twila_back() -> TwilaBytes {
    let can = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.depth() > 1));
    if !can {
        return NONE;
    }
    frame(|app| app.rt.back())
}

/// Time passed; null bytes when nothing waits.
#[unsafe(no_mangle)]
pub extern "C" fn twila_tick(seconds: f64) -> TwilaBytes {
    let busy = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.busy()));
    if !busy {
        return NONE;
    }
    frame(|app| app.rt.host_tick(seconds))
}

/// The phone's text size setting (1 as designed), for this app and apps
/// started later. Hosts draw fonts at the same scale.
static TEXT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);

#[unsafe(no_mangle)]
pub extern "C" fn twila_set_text_scale(scale: f32) -> TwilaBytes {
    TEXT_SCALE.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
    frame(|app| app.layout.set_text_scale(scale))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_resize(width: f32, height: f32) -> TwilaBytes {
    frame(|app| app.resize(width, height))
}

/// Room the system tab bar takes under a tab's content: none, or less than
/// none, for a bar floating over it (iOS 26) and reaching to the screen's
/// edge. Kept for apps started later.
#[unsafe(no_mangle)]
pub extern "C" fn twila_tab_bar(room: f32) -> TwilaBytes {
    TAB_ROOM.set(Some(room));
    frame(|app| app.layout.set_tab_bar(room))
}

/// How much of the bottom of a tab's page the floating bar covers (iOS 26):
/// screens there end their content above it. Kept for apps started later.
#[unsafe(no_mangle)]
pub extern "C" fn twila_tab_cover(cover: f32) -> TwilaBytes {
    TAB_COVER.set(cover);
    frame(|app| app.layout.set_tab_cover(cover))
}

/// Seconds until a tick is needed: -1 when nothing waits, 0 for every frame.
#[unsafe(no_mangle)]
pub extern "C" fn twila_wake_in() -> f64 {
    APP.with_borrow(|a| a.as_ref().and_then(|a| a.rt.wake_in()).unwrap_or(-1.0))
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_busy() -> bool {
    APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.rt.busy()))
}

/// What this library was built from (`hosts/build_stamp.rs`): the dev host
/// tells `twila dev`, which says when it doesn't match. A static string.
#[unsafe(no_mangle)]
pub extern "C" fn twila_build() -> *const c_char {
    concat!(env!("TWILA_BUILD"), "\0").as_ptr().cast()
}

/// A build error or crash to show (dev builds), or null.
#[unsafe(no_mangle)]
pub extern "C" fn twila_error() -> *mut c_char {
    let msg = ERROR.with_borrow(|e| e.clone()).or_else(|| {
        APP.with_borrow(|a| {
            a.as_ref()
                .filter(|a| !a.rt.release)
                .and_then(|a| a.rt.crash.as_ref().map(|c| c.to_string()))
        })
    });
    owned(msg)
}

/// Runtime log lines since the last call, or null.
#[unsafe(no_mangle)]
pub extern "C" fn twila_logs() -> *mut c_char {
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
    owned((!lines.is_empty()).then(|| lines.join("\n")))
}

/// Crash reports since the last call (also kept in the files folder), or null.
#[unsafe(no_mangle)]
pub extern "C" fn twila_crash_reports() -> *mut c_char {
    let r = APP.with_borrow_mut(|a| {
        a.as_mut()
            .map(|a| std::mem::take(&mut a.unlogged))
            .unwrap_or_default()
    });
    owned((!r.is_empty()).then(|| r.join("\n\n")))
}

/// One `twila drive` command, `["tap", "Add"]` (dev builds); then
/// `twila_drive_reply`: `ok\n<text>`, `err\n<text>` or `type\n<node>\n<text>`.
#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "C" fn twila_drive(command: *const c_char) -> TwilaBytes {
    let args: Vec<String> = match twila_vm::json::parse(&text(command)) {
        Some(twila_vm::Value::List(items)) => items.iter().map(|v| v.to_string()).collect(),
        _ => Vec::new(),
    };
    DRIVE.set("err\nthe app isn't running".into());
    frame(|app| {
        let reply = match app.drive(&args) {
            twila_host::Drive::Done(t) => format!("ok\n{t}"),
            twila_host::Drive::Failed(e) => format!("err\n{e}"),
            twila_host::Drive::Type(id, t) => format!("type\n{id}\n{t}"),
            twila_host::Drive::Toggle(id) => format!("toggle\n{id}"),
            twila_host::Drive::Relaunch => "relaunch".into(),
            twila_host::Drive::SelectTab(id, i) => format!("tab\n{id}\n{i}"),
            twila_host::Drive::ScrollTo(list, i) => format!("scroll\n{list}\n{i}"),
        };
        DRIVE.set(reply);
    })
}

#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "C" fn twila_drive_reply() -> *mut c_char {
    owned(Some(DRIVE.with_borrow(|d| d.clone())))
}

/// A person chose tab `index` of the `Tabs` node `tabs`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_tab_shown(tabs: u32, index: u32) -> TwilaBytes {
    frame(|app| app.tab_shown(tabs, index as usize))
}

/// A person tapped the tab already showing of the `Tabs` node `tabs`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_tab_again(tabs: u32) -> TwilaBytes {
    frame(|app| app.tab_again(tabs))
}

/// After a `relaunch` reply, once the host has cleared its views: the app
/// starts over (`twila test` on a device).
#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
pub extern "C" fn twila_relaunch() -> TwilaBytes {
    frame(|app| app.relaunch())
}

/// Release builds: nothing drives them, but the host's code links the same.
#[cfg(not(feature = "dev"))]
#[unsafe(no_mangle)]
pub extern "C" fn twila_drive(_command: *const c_char) -> TwilaBytes {
    NONE
}

#[cfg(not(feature = "dev"))]
#[unsafe(no_mangle)]
pub extern "C" fn twila_relaunch() -> TwilaBytes {
    NONE
}

#[cfg(not(feature = "dev"))]
#[unsafe(no_mangle)]
pub extern "C" fn twila_drive_reply() -> *mut c_char {
    owned(Some(
        "err\nrelease builds can't be driven: use `twila dev`".into(),
    ))
}

// ------------------------------------------------------------------ games

/// The folder with the app's images and sounds; before `twila_start`.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_assets_dir(path: *const c_char) {
    let _ = ASSETS.set(std::path::PathBuf::from(text(path)));
}

/// Draw game `game` (a `Canvas` node's `game`) into the `CAMetalLayer`
/// `layer`: `width` x `height` pixels, `scale` pixels a point.
#[unsafe(no_mangle)]
pub extern "C" fn twila_canvas_attach(
    game: u32,
    layer: *mut c_void,
    width: f32,
    height: f32,
    scale: f32,
) -> bool {
    #[cfg(all(feature = "game", target_vendor = "apple"))]
    return game::attach(game, layer, width, height, scale);
    #[cfg(not(all(feature = "game", target_vendor = "apple")))]
    {
        let _ = (game, layer, width, height, scale);
        false
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_canvas_resize(game: u32, width: f32, height: f32, scale: f32) {
    #[cfg(all(feature = "game", target_vendor = "apple"))]
    game::resize(game, width, height, scale);
    #[cfg(not(all(feature = "game", target_vendor = "apple")))]
    let _ = (game, width, height, scale);
}

/// Every display refresh: run the game on by `dt` seconds and draw it.
/// Ops when the game changed the rest of the app.
#[unsafe(no_mangle)]
pub extern "C" fn twila_canvas_frame(game: u32, dt: f64) -> TwilaBytes {
    #[cfg(all(feature = "game", target_vendor = "apple"))]
    return game::frame_of(game, dt);
    #[cfg(not(all(feature = "game", target_vendor = "apple")))]
    {
        let _ = (game, dt);
        NONE
    }
}

/// A finger in the canvas view, in points: phase 0 down, 1 moved, 2 up.
#[unsafe(no_mangle)]
pub extern "C" fn twila_canvas_touch(game: u32, phase: i32, id: u64, x: f32, y: f32) {
    #[cfg(all(feature = "game", target_vendor = "apple"))]
    game::touch(game, phase, id, x, y);
    #[cfg(not(all(feature = "game", target_vendor = "apple")))]
    let _ = (game, phase, id, x, y);
}

#[unsafe(no_mangle)]
pub extern "C" fn twila_canvas_detach(game: u32) {
    #[cfg(all(feature = "game", target_vendor = "apple"))]
    game::detach(game);
    #[cfg(not(all(feature = "game", target_vendor = "apple")))]
    let _ = game;
}

/// Where the phone leans: x and y of gravity, -1 to 1.
#[unsafe(no_mangle)]
pub extern "C" fn twila_set_tilt(x: f64, y: f64) {
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.rt.set_tilt(x, y);
        }
    });
}

/// A line from the host for the app's log (`twila drive logs`).
#[unsafe(no_mangle)]
pub extern "C" fn twila_note(line: *const c_char) {
    let line = text(line);
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.rt.log.push(line);
        }
    });
}

/// Free a string this library gave the host.
///
/// # Safety
///
/// `s` is null or a string from this library, not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn twila_free_string(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: `s` came from `CString::into_raw` in this library and the
        // host gives it back once.
        drop(unsafe { CString::from_raw(s) });
    }
}
