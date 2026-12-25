//! `twila test`: runs each `test` block. `launch(...)` starts the app on
//! the headless host, or on a phone (`twila test --ios`), and gives a
//! `TestApp`; a test passes when it ends without crashing.

use std::rc::Rc;
use std::time::Instant;

use twila_vm::bytecode::Module;
use twila_vm::mir::{Nav, Program, UiId};
use twila_vm::{Crash, Host, InstanceId, Native, Object, Outcome, Value, Vm};

use crate::headless::Headless;
use crate::{MemoryStorage, Mock};

pub struct TestResult {
    pub name: String,
    /// The file the test is written in.
    pub file: String,
    /// Why it failed.
    pub failure: Option<String>,
    pub ms: u128,
    /// `app.snapshot(name)`: the name and the screen as text, in order. The
    /// runner compares them with the ones saved beside the test file.
    pub snapshots: Vec<(String, String)>,
}

/// Run every test in the program, each with fresh apps and storage.
pub fn run_tests(module: Rc<Module>, mocks: &[Mock], only: Option<&str>) -> Vec<TestResult> {
    run_tests_native(module, &[], mocks, only)
}

/// [`run_tests`] with a release build's native code, for both test
/// code and the apps it launches.
pub fn run_tests_native(
    module: Rc<Module>,
    natives: &[Option<Native>],
    mocks: &[Mock],
    only: Option<&str>,
) -> Vec<TestResult> {
    run(module, natives, mocks, None, only)
}

/// A phone that runs the app for `twila test --ios` and `--android`: it
/// answers `twila drive` commands (`["tap", "Add"]`) with text, or with
/// why it couldn't.
pub trait Device {
    fn drive(&mut self, args: &[&str]) -> Result<String, String>;
}

/// [`run_tests`] with the apps on a phone: the test code runs here, and
/// each `launch(...)` starts the app afresh there (`["launch", ...]`).
pub fn run_tests_on(
    module: Rc<Module>,
    device: &mut dyn Device,
    only: Option<&str>,
) -> Vec<TestResult> {
    run(module, &[], &[], Some(device), only)
}

/// The command that starts the app on a phone at `at`: `["launch"]` for
/// its first screen, else `["launch", "Checkout", <each argument as
/// tagged JSON>]`. In a language other than the phone's, `--locale fr`
/// comes first; with no connection from the start, `--offline`.
pub fn launch_command(
    p: &Program,
    at: Option<&Value>,
    locale: Option<&str>,
    offline: bool,
) -> Vec<String> {
    let mut cmd = vec!["launch".to_string()];
    if let Some(l) = locale {
        cmd.extend(["--locale".to_string(), l.to_string()]);
    }
    if offline {
        cmd.push("--offline".to_string());
    }
    if let Some(Value::Ui(r)) = at
        && Some(r.ui) != p.app
    {
        cmd.push(p.ui(r.ui).name.clone());
        cmd.extend(r.args.iter().map(|a| crate::persist::encode(p, a)));
    }
    cmd
}

/// The locale a `["launch", ...]` command asks for, and the rest of it.
pub fn launch_locale<'a, 'b>(args: &'a [&'b str]) -> (Option<&'b str>, &'a [&'b str]) {
    let (locale, _, rest) = launch_options(args);
    (locale, rest)
}

/// A `["launch", ...]` command's options: its locale, whether it starts
/// with no connection, and the rest of it.
pub fn launch_options<'a, 'b>(mut args: &'a [&'b str]) -> (Option<&'b str>, bool, &'a [&'b str]) {
    let (mut locale, mut offline) = (None, false);
    loop {
        match args {
            ["--locale", l, rest @ ..] => {
                locale = Some(*l);
                args = rest;
            }
            ["--offline", rest @ ..] => {
                offline = true;
                args = rest;
            }
            _ => return (locale, offline, args),
        }
    }
}

/// Where a `["launch", ...]` command starts the app (see
/// [`launch_command`]): `None` for its first screen.
pub fn launch_target(p: &Program, args: &[&str]) -> Result<Option<Value>, String> {
    let (_, args) = launch_locale(args);
    let Some((name, rest)) = args.split_first() else {
        return Ok(None);
    };
    let ui = p
        .uis
        .iter()
        .position(|u| u.name == *name)
        .ok_or_else(|| format!("this build has no screen `{name}`"))?;
    let args = rest
        .iter()
        .map(|a| {
            crate::persist::decode(p, a)
                .ok_or_else(|| format!("`{name}`'s arguments don't fit this build"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Value::Ui(Rc::new(twila_vm::UiRef {
        ui: UiId(ui as u32),
        args,
        props: Vec::new(),
    }))))
}

fn run(
    module: Rc<Module>,
    natives: &[Option<Native>],
    mocks: &[Mock],
    mut device: Option<&mut dyn Device>,
    only: Option<&str>,
) -> Vec<TestResult> {
    let vm = Vm::with_natives(module.clone(), natives);
    let mut out = Vec::new();
    for t in &module.program.tests {
        if only.is_some_and(|f| !t.name.contains(f)) {
            continue;
        }
        let start = Instant::now();
        // The last test may have launched its app in another language.
        vm.set_locale("en");
        let mut host = TestHost {
            module: module.clone(),
            natives: natives.to_vec(),
            mocks: mocks.to_vec(),
            apps: Vec::new(),
            device: match &mut device {
                Some(d) => Some(&mut **d),
                None => None,
            },
            launched: 0,
            snapshots: Vec::new(),
        };
        let failure = match vm.start_fn(t.func, Vec::new(), &mut host) {
            Ok(Outcome::Done(Value::Err(e))) => Some(format!("it failed: {}", Value::Err(e))),
            Ok(Outcome::Done(_)) => None,
            Ok(Outcome::Waiting(..)) => {
                Some("a test can't `await`; use `app.waitFor(text:)`".to_string())
            }
            Err(c) => Some(show_crash(&c)),
        };
        out.push(TestResult {
            name: t.name.clone(),
            file: t.file.clone(),
            failure,
            ms: start.elapsed().as_millis(),
            snapshots: std::mem::take(&mut host.snapshots),
        });
    }
    out
}

fn show_crash(c: &Crash) -> String {
    let mut s = c.message.clone();
    for f in c.trace.iter().take(5) {
        s.push_str(&format!("\n    in {f}"));
    }
    s
}

struct TestHost<'d> {
    module: Rc<Module>,
    natives: Vec<Option<Native>>,
    mocks: Vec<Mock>,
    apps: Vec<Headless>,
    /// The phone the apps run on, instead of the headless host.
    device: Option<&'d mut (dyn Device + 'd)>,
    /// Apps launched on the phone: only the last one is still there.
    launched: usize,
    /// `app.snapshot(name)` so far in this test.
    snapshots: Vec<(String, String)>,
}

fn app_index(recv: &Value) -> i64 {
    match recv {
        Value::Object(o) => o.borrow().get("app").and_then(Value::as_int).unwrap_or(-1),
        _ => -1,
    }
}

impl TestHost<'_> {
    fn app(&mut self, recv: &Value) -> twila_vm::Result<&mut Headless> {
        self.apps
            .get_mut(app_index(recv) as usize)
            .ok_or_else(|| Crash::new("not a launched app"))
    }

    fn test_app(&mut self, name: &str, args: &[Value]) -> twila_vm::Result<Value> {
        // An argument left to its default comes as `Missing`: "".
        let text = |i: usize| match args.get(i) {
            Some(Value::Str(s)) => s.to_string(),
            Some(Value::Missing) | None => String::new(),
            Some(v) => v.to_string(),
        };
        // `swipe(label, to:)`: which way, `left` when not said.
        let dir = |i: usize| match text(i).trim_start_matches('.') {
            "" => "left".to_string(),
            d => d.to_string(),
        };
        // An enum argument's case: `.camera` is `camera`.
        let case = |i: usize| text(i).trim_start_matches('.').to_string();
        // The screen as text, to compare with the saved one after the test.
        if name == "snapshot" {
            let shot = text(1);
            if shot.is_empty() || shot.contains(['/', '\\']) || shot.starts_with('.') {
                return Err(Crash::new(format!(
                    "a snapshot needs a plain name, like \"home\", not \"{shot}\""
                )));
            }
            if self.snapshots.iter().any(|s| s.0 == shot) {
                return Err(Crash::new(format!(
                    "this test takes the snapshot \"{shot}\" twice: give each its own name"
                )));
            }
            let screen = match self.device.as_deref_mut() {
                Some(d) => d.drive(&["tree"]).map_err(Crash::new)?,
                None => self.app(&args[0])?.screen().dump(&|_| String::new()),
            };
            self.snapshots.push((shot, without_ids(&screen)));
            return Ok(Value::Unit);
        }
        if let Some(d) = self.device.as_deref_mut() {
            if app_index(&args[0]) != self.launched as i64 - 1 {
                return Err(Crash::new(
                    "on a phone only the app launched last is still running",
                ));
            }
            return on_device(d, name, &text, args);
        }
        let h = self.app(&args[0])?;
        let crashed = |h: &Headless| -> twila_vm::Result<()> {
            match &h.rt.crash {
                Some(c) => Err(Crash::new(format!("the app crashed: {c}"))),
                None => Ok(()),
            }
        };
        match name {
            "tap" => {
                h.tap(&text(1)).map_err(|e| shown(h, e))?;
                // What the tap started that's due at once (an `await` the
                // stand-in answers) finishes first, as a phone's drive does.
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "enter" => {
                h.set(&text(2), twila_ui_proto::Prop::Str(text(1)))
                    .map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "resize" => {
                let n = |i: usize| match args.get(i) {
                    Some(Value::Float(x)) => *x as f32,
                    Some(Value::Int(x)) => *x as f32,
                    _ => 0.0,
                };
                h.resize(n(1), n(2));
                crashed(h)?;
                Ok(Value::Unit)
            }
            "submit" => {
                h.submit(&text(1)).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "refresh" => {
                h.refresh().map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "scrollTo" => {
                let row = args.get(1).and_then(Value::as_int).unwrap_or(0);
                h.scroll_to(row).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "scrollToEnd" => {
                h.scroll_to_end().map_err(|e| shown(h, e))?;
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "swipe" if text(2).is_empty() => {
                h.gesture(&text(1), "swipe", &[&dir(3)])
                    .map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "swipe" => {
                h.swipe(&text(1), &text(2)).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "menu" => {
                h.menu(&text(1), &text(2)).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "longPress" | "doubleTap" | "drag" | "pinch" | "rotate" => {
                let words = gesture_words(name, args);
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                h.gesture(&text(1), name, &words).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "goBack" => {
                h.back().map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "open" => {
                h.open(&text(1)).map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "dismiss" => {
                h.dismiss().map_err(|e| shown(h, e))?;
                crashed(h)?;
                Ok(Value::Unit)
            }
            "setPermission" => {
                let (kind, to) = (case(1), case(2));
                h.rt.set_permission(&kind, &to).map_err(Crash::new)?;
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            // What's due now has run first, as on a phone by the time a
            // test looks: an `await Permissions.ask(...)` answered at once.
            "handedOff" => {
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::list(
                    h.rt.handed_off().iter().map(|s| Value::str(s)).collect(),
                ))
            }
            "goOffline" | "goOnline" => {
                h.rt.set_offline(name == "goOffline");
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            "wait" => {
                let secs = args.get(1).and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
                h.rt.skip(secs);
                h.pass(secs);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "receive" => {
                h.rt.receive(&text(1), &text(2), &text(3))
                    .map_err(|e| shown(h, e))?;
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            "setLocation" => {
                let (lat, lng, acc) = place(args.get(1))?;
                h.rt.set_location(lat, lng, acc);
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "willPick" => {
                h.rt.will_pick(texts(args.get(1)));
                Ok(Value::Unit)
            }
            "willScan" => {
                h.rt.will_scan(match args.get(1) {
                    Some(Value::Str(s)) => Some(s.to_string()),
                    _ => None,
                });
                Ok(Value::Unit)
            }
            "biometrics" => {
                let (passes, kind) = biometrics(&text(1), &text(2))?;
                h.rt.set_biometrics(passes, kind);
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            "willSignIn" => {
                h.rt.will_sign_in(&text(1), &case(2), &text(3), &text(4))
                    .map_err(Crash::new)?;
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            // Payment sheets and checkout pages (ADR-043).
            "willPay" => {
                h.rt.will_pay(&case(1), &text(2)).map_err(Crash::new)?;
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            "willCheckout" => {
                h.rt.will_checkout(returning(args.get(1)))
                    .map_err(Crash::new)?;
                Ok(Value::Unit)
            }
            "tracked" => Ok(Value::list(
                h.rt.tracked().iter().map(|s| Value::str(s)).collect(),
            )),
            "flags" => {
                let values = crate::hooks::flag_pairs(args.get(1).unwrap_or(&Value::Unit));
                h.rt.set_flags(&values);
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            // In-app purchases and the contact picker (ADR-036).
            "products" => {
                h.rt.set_products(texts(args.get(1)));
                Ok(Value::Unit)
            }
            "willBuy" => {
                h.rt.set_will_buy(&case(1)).map_err(Crash::new)?;
                Ok(Value::Unit)
            }
            "completePurchase" => {
                h.rt.complete_purchase(&text(1)).map_err(|e| shown(h, e))?;
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "push" => {
                let message = crate::push::Push::from_test(args);
                let tapped = matches!(args.get(4), Some(Value::Bool(true)));
                h.rt.push(&message, tapped).map_err(|e| shown(h, e))?;
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "addEvent" | "setPlace" => {
                let words = stand_in_words(name, args);
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                h.rt.stand_in_word(&words).map_err(Crash::new)?;
                Ok(Value::Unit)
            }
            "willPickContact" => {
                h.rt.set_will_pick(&text(1), &text(2));
                Ok(Value::Unit)
            }
            // eSIMs and visits (ADR-044).
            "willInstallESim" => {
                h.rt.will_install_esim(&case(1)).map_err(Crash::new)?;
                h.sync();
                crashed(h)?;
                Ok(Value::Unit)
            }
            "visit" => {
                h.rt.visit(&text(1), &text(2), &text(3));
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            // Stops (ADR-059).
            "stopHere" => {
                h.rt.stop_here(args.get(1).and_then(Value::as_f64).unwrap_or(10.0));
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            "leaveHere" => {
                h.rt.leave_here();
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            // Bluetooth devices nearby (ADR-056).
            "willFind" | "setCharacteristic" | "setBluetooth" | "loseDevice" => {
                let words = crate::bluetooth::drive_words(name, args).map_err(Crash::new)?;
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                crate::bluetooth::drive(&mut h.rt, &words)
                    .unwrap_or_else(|| Err(format!("no `{name}`")))
                    .map_err(|e| shown(h, e))?;
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::Unit)
            }
            // The refresh runs to the end on the test's clock, as the
            // phone gives it time.
            "backgroundRefresh" => {
                h.rt.background_refresh();
                let mut waited = 0.0;
                while h.rt.refreshing() && waited < REFRESH_TIME {
                    h.pass(0.05);
                    waited += 0.05;
                }
                h.pass(0.0);
                crashed(h)?;
                if h.rt.refreshing() {
                    return Err(Crash::new(format!(
                        "`on backgroundRefresh` didn't finish within {REFRESH_TIME} s: a phone stops it after about 30"
                    )));
                }
                Ok(Value::Unit)
            }
            "sees" => Ok(Value::Bool(h.sees(&text(1)))),
            // Widgets and Live Activities (ADR-045): what the app last drew.
            "widget" => {
                h.pass(0.0);
                crashed(h)?;
                let size = match case(2) {
                    s if s.is_empty() => "small".to_string(),
                    s => s,
                };
                Ok(Value::str(&h.rt.widget_words(&text(1), &size)))
            }
            "liveActivities" => {
                h.pass(0.0);
                crashed(h)?;
                Ok(Value::list(
                    h.rt.live_activities()
                        .iter()
                        .map(|s| Value::str(s))
                        .collect(),
                ))
            }
            "rightToLeft" => {
                h.sync();
                Ok(Value::Bool(h.layout.rtl()))
            }
            "spoken" => Ok(Value::list(
                h.spoken().iter().map(|s| Value::str(s)).collect(),
            )),
            "waitFor" => {
                let secs = args.get(2).and_then(Value::as_f64).unwrap_or(5.0);
                let what = text(1);
                if h.wait_for(&what, secs) {
                    crashed(h)?;
                    Ok(Value::Unit)
                } else {
                    crashed(h)?;
                    Err(shown(h, format!("\"{what}\" didn't show within {secs} s")))
                }
            }
            _ => Err(Crash::new(format!("a TestApp has no `{name}`"))),
        }
    }
}

/// A gesture call's arguments past the label, as driver words:
/// `drag("Card", by: (0, 120))` is `0 120`.
fn gesture_words(name: &str, args: &[Value]) -> Vec<String> {
    match (name, args.get(2)) {
        ("drag", Some(Value::Point(x, y))) => vec![x.to_string(), y.to_string()],
        ("pinch", Some(v)) => vec![v.as_f64().unwrap_or(1.0).to_string()],
        ("rotate", Some(v)) => vec![v.as_f64().unwrap_or(0.0).to_string()],
        _ => Vec::new(),
    }
}

/// `app.addEvent(...)` and `app.setPlace(...)` as driver words: dates as
/// seconds since 1970.
fn stand_in_words(name: &str, args: &[Value]) -> Vec<String> {
    let mut out = vec![name.to_string()];
    out.extend(args.iter().skip(1).map(|a| match a {
        Value::Date(t) => t.to_string(),
        a => a.to_string(),
    }));
    out
}

/// `app.biometrics(outcome, kind:)` as what `biometrics` answers: whether
/// the check passes, and the kind set up (`None` for `.unavailable`).
pub fn biometrics(outcome: &str, kind: &str) -> twila_vm::Result<(bool, Option<String>)> {
    let kind = match kind.trim_start_matches('.') {
        "" => "face",
        k @ ("face" | "fingerprint") => k,
        k => {
            return Err(Crash::new(format!(
                "biometrics are `.face` or `.fingerprint`, not `{k}`"
            )));
        }
    };
    match outcome.trim_start_matches('.') {
        "pass" => Ok((true, Some(kind.into()))),
        "reject" => Ok((false, Some(kind.into()))),
        "unavailable" => Ok((false, None)),
        o => Err(Crash::new(format!(
            "a biometric check is `.pass`, `.reject` or `.unavailable`, not `{o}`"
        ))),
    }
}

/// A test that can't run where it's run starts its failure with this: the
/// runner counts it as skipped, not failed.
pub const SKIPPED: &str = "skipped: ";

/// A `TestApp` call on the phone, as `twila drive` commands.
fn on_device(
    d: &mut dyn Device,
    name: &str,
    text: &dyn Fn(usize) -> String,
    args: &[Value],
) -> twila_vm::Result<Value> {
    // A failure with the screen it happened on, as on the headless host.
    let fail = |d: &mut dyn Device, msg: String| -> Crash {
        if msg.contains("The screen shows:") || msg.starts_with("the app crashed") {
            let (msg, tree) = msg
                .split_once(". The screen shows:\n")
                .unwrap_or((&msg, ""));
            return with_tree(msg.to_string(), tree);
        }
        let tree = d.drive(&["tree"]).unwrap_or_default();
        with_tree(msg, &tree)
    };
    match name {
        "tap" => match act(d, &["tap", &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "enter" => match act(d, &["type", &text(2), &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        // A phone's window is its screen: the test can't run here.
        "resize" => Err(Crash::new(format!(
            "{SKIPPED}`resize` needs `twila test` without a phone"
        ))),
        "submit" => match act(d, &["submit", &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "refresh" => match act(d, &["refresh"]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "scrollTo" => match act(d, &["scrollTo", &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "scrollToEnd" => match act(d, &["scrollToEnd"]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "swipe" if text(2).is_empty() => {
            let dir = match text(3).trim_start_matches('.') {
                "" => "left".to_string(),
                d => d.to_string(),
            };
            match act(d, &["swipe", &text(1), &dir]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "swipe" => match act(d, &["swipe", &text(1), &text(2)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "menu" => match act(d, &["menu", &text(1), &text(2)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "longPress" | "doubleTap" | "drag" | "pinch" | "rotate" => {
            let mut cmd = vec![name.to_string(), text(1)];
            cmd.extend(gesture_words(name, args));
            let cmd: Vec<&str> = cmd.iter().map(String::as_str).collect();
            match act(d, &cmd) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "open" => match act(d, &["open", &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "goBack" | "dismiss" => match act(d, &[if name == "goBack" { "back" } else { name }]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "setPermission" => {
            let case = |i: usize| text(i).trim_start_matches('.').to_string();
            match d.drive(&["permission", &case(1), &case(2)]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "setLocation" => {
            let (lat, lng, acc) = place(args.get(1))?;
            let words = [lat, lng, acc].map(|x| x.to_string());
            match act(d, &["location", &words[0], &words[1], &words[2]]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willPick" => {
            let files = texts(args.get(1));
            let mut cmd = vec!["pick"];
            cmd.extend(files.iter().map(String::as_str));
            match d.drive(&cmd) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willScan" => {
            let reply = match args.get(1) {
                Some(Value::Str(s)) => d.drive(&["scan", s]),
                _ => d.drive(&["scan"]),
            };
            match reply {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "goOffline" | "goOnline" => {
            let on = if name == "goOffline" { "on" } else { "off" };
            match d.drive(&["offline", on]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "wait" => {
            let secs = args.get(1).and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
            match d.drive(&["pass", &secs.to_string()]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "receive" => {
            let event = match text(3) {
                e if e.is_empty() => "message".to_string(),
                e => e,
            };
            match d.drive(&["receive", &text(2), &text(1), &event]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "handedOff" => match d.drive(&["handedOff"]) {
            Ok(lines) => Ok(Value::list(
                crate::handed_off_from_lines(&lines)
                    .iter()
                    .map(|s| Value::str(s))
                    .collect(),
            )),
            Err(e) => Err(fail(d, e)),
        },
        "biometrics" => {
            let outcome = text(1);
            let kind = text(2);
            biometrics(&outcome, &kind)?;
            let outcome = outcome.trim_start_matches('.');
            let kind = match kind.trim_start_matches('.') {
                "" => "face",
                k => k,
            };
            match act(d, &["biometrics", outcome, kind]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willSignIn" => {
            let outcome = text(2).trim_start_matches('.').to_string();
            crate::standin::StandIn::default()
                .will_sign_in("", &outcome, "", "")
                .map_err(Crash::new)?;
            match act(d, &["willSignIn", &text(1), &outcome, &text(3), &text(4)]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        // Payment sheets and checkout pages (ADR-043): `willPay pass tok_1`,
        // `willCheckout shop://payment/success` (no address: closed).
        "willPay" => {
            let outcome = match text(1).trim_start_matches('.') {
                "" => "pass".to_string(),
                o => o.to_string(),
            };
            if !crate::pay::PAY_OUTCOMES.contains(&outcome.as_str()) {
                return Err(Crash::new(format!(
                    "a payment turns out `.pass`, `.cancel`, `.decline` or `.unavailable`, not `{outcome}`"
                )));
            }
            let token = match text(2) {
                t if t.is_empty() => "tok_test".to_string(),
                t => t,
            };
            match act(d, &["willPay", &outcome, &token]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willCheckout" => {
            let reply = match returning(args.get(1)) {
                Some(url) => d.drive(&["willCheckout", &url]),
                None => d.drive(&["willCheckout"]),
            };
            match reply {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "tracked" => match d.drive(&["tracked"]) {
            Ok(lines) => Ok(Value::list(lines.lines().map(Value::str).collect())),
            Err(e) => Err(fail(d, e)),
        },
        "flags" => {
            let mut cmd = vec!["flags".to_string()];
            for (k, v) in crate::hooks::flag_pairs(args.get(1).unwrap_or(&Value::Unit)) {
                cmd.push(format!("{k}={}", if v { "on" } else { "off" }));
            }
            let cmd: Vec<&str> = cmd.iter().map(String::as_str).collect();
            match act(d, &cmd) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        // In-app purchases and the contact picker (ADR-036).
        "products" => {
            let mut cmd = vec!["products".to_string()];
            cmd.extend(texts(args.get(1)));
            let cmd: Vec<&str> = cmd.iter().map(String::as_str).collect();
            match d.drive(&cmd) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "push" => {
            let message = crate::push::Push::from_test(args);
            let tap = if matches!(args.get(4), Some(Value::Bool(true))) {
                "tap"
            } else {
                "open"
            };
            match act(d, &["push", tap, &message.to_json()]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willBuy" => match d.drive(&["willBuy", text(1).trim_start_matches('.')]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "completePurchase" => match d.drive(&["completePurchase", &text(1)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "addEvent" | "setPlace" => {
            let words = stand_in_words(name, args);
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            match d.drive(&words) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "willPickContact" => match d.drive(&["willPickContact", &text(1), &text(2)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "willInstallESim" => match d.drive(&["willInstallESim", text(1).trim_start_matches('.')]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "stopHere" => {
            let minutes = args.get(1).and_then(Value::as_f64).unwrap_or(10.0);
            match act(d, &["stopHere", &minutes.to_string()]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        "leaveHere" => match act(d, &["leaveHere"]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "visit" => match act(d, &["visit", &text(1), &text(2), &text(3)]) {
            Ok(_) => Ok(Value::Unit),
            Err(e) => Err(fail(d, e)),
        },
        "willFind" | "setCharacteristic" | "setBluetooth" | "loseDevice" => {
            let words = crate::bluetooth::drive_words(name, args).map_err(Crash::new)?;
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            match act(d, &words) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        // Start it, then wait for it to end on the phone's own clock.
        "backgroundRefresh" => {
            if let Err(e) = d.drive(&["backgroundRefresh"]) {
                return Err(fail(d, e));
            }
            let until = Instant::now() + std::time::Duration::from_secs_f64(REFRESH_TIME);
            loop {
                match d.drive(&["refreshing"]) {
                    Ok(r) if r.trim() == "no" => return Ok(Value::Unit),
                    Ok(_) if Instant::now() < until => {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    Ok(_) => {
                        return Err(fail(
                            d,
                            format!("`on backgroundRefresh` didn't finish within {REFRESH_TIME} s"),
                        ));
                    }
                    Err(e) => return Err(fail(d, e)),
                }
            }
        }
        "rightToLeft" => match d.drive(&["locale"]) {
            Ok(text) => Ok(Value::Bool(text.contains("right to left"))),
            Err(e) => Err(fail(d, e)),
        },
        "widget" => {
            let size = match text(2).trim_start_matches('.') {
                "" => "small".to_string(),
                s => s.to_string(),
            };
            match d.drive(&["widget", &text(1), &size]) {
                Ok(words) => Ok(Value::str(words.trim_end_matches('\n'))),
                Err(e) => Err(fail(d, e)),
            }
        }
        "liveActivities" => match d.drive(&["liveActivities"]) {
            Ok(lines) => Ok(Value::list(lines.lines().map(Value::str).collect())),
            Err(e) => Err(fail(d, e)),
        },
        "spoken" => match d.drive(&["spoken"]) {
            Ok(lines) => Ok(Value::list(lines.lines().map(Value::str).collect())),
            Err(e) => Err(fail(d, e)),
        },
        // A phone draws a list's rows a frame or two after the screen
        // changes, and a removed row slides away: ask until the answer
        // holds for 400 ms (up to two seconds), so `sees`
        // means what the screen shows once it has settled, as headless.
        "sees" => {
            let mut last: Option<bool> = None;
            let mut same = 0;
            for _ in 0..40 {
                let now = match d.drive(&["sees", &text(1)]) {
                    Ok(_) => true,
                    Err(e) if e.starts_with("the app crashed") => return Err(fail(d, e)),
                    Err(_) => false,
                };
                if last == Some(now) {
                    same += 1;
                    if same >= 8 {
                        break;
                    }
                } else {
                    last = Some(now);
                    same = 0;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Ok(Value::Bool(last.unwrap_or(false)))
        }
        "waitFor" => {
            let secs = args.get(2).and_then(Value::as_f64).unwrap_or(5.0);
            match d.drive(&["wait", &text(1), &secs.to_string()]) {
                Ok(_) => Ok(Value::Unit),
                Err(e) => Err(fail(d, e)),
            }
        }
        _ => Err(Crash::new(format!("a TestApp has no `{name}`"))),
    }
}

/// How long a test gives `on backgroundRefresh`, in seconds: about what
/// iOS gives an app refresh.
pub const REFRESH_TIME: f64 = 30.0;

/// How long an action on a phone waits for what it acts on.
pub const ACT_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// An action on a phone (tap, type, swipe, refresh), tried again until
/// [`ACT_WAIT`] passes: a phone draws the screen a frame or more after the
/// runtime changes it (a list binds its rows as they show), so the target
/// may not be there yet. A miss changes nothing, so trying again is safe;
/// a crash fails at once.
/// `app.setLocation(to)`'s place: latitude, longitude, accuracy.
fn place(v: Option<&Value>) -> twila_vm::Result<(f64, f64, f64)> {
    let Some(Value::Object(o)) = v else {
        return Err(Crash::new("`setLocation` needs a Location"));
    };
    let o = o.borrow();
    let num = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    Ok((num("latitude"), num("longitude"), num("accuracy")))
}

/// A list of text, as Rust strings.
fn texts(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// `app.willCheckout(returning:)`'s address; none closes the page.
fn returning(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Str(s)) => Some(s.to_string()),
        _ => None,
    }
}

fn act(d: &mut dyn Device, args: &[&str]) -> Result<String, String> {
    let until = Instant::now() + ACT_WAIT;
    loop {
        match d.drive(args) {
            Ok(r) => return Ok(r),
            Err(e) if e.starts_with("the app crashed") || Instant::now() >= until => {
                return Err(e);
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

fn with_tree(msg: String, tree: &str) -> Crash {
    if tree.is_empty() {
        return Crash::new(msg);
    }
    let tree: String = tree.lines().map(|l| format!("\n      {l}")).collect();
    Crash::new(format!("{msg}\n    the screen shows:{tree}"))
}

/// A failure with the screen it happened on.
fn shown(h: &Headless, msg: String) -> Crash {
    let tree: String = h.dump().lines().map(|l| format!("\n      {l}")).collect();
    let note = h
        .collapsed_note()
        .map(|n| format!("\n    {n}"))
        .unwrap_or_default();
    Crash::new(format!("{msg}\n    the screen shows:{tree}{note}"))
}

const NOT_HERE: &str = "a test can only reach the app through `launch(...)`";

impl Host for TestHost<'_> {
    fn member(&mut self, _: &Vm, _: InstanceId, _: u32) -> twila_vm::Result<Value> {
        Err(Crash::new(NOT_HERE))
    }
    fn set_member(&mut self, _: &Vm, _: InstanceId, _: u32, _: Value) -> twila_vm::Result<()> {
        Err(Crash::new(NOT_HERE))
    }
    fn ui_param(&mut self, _: InstanceId, _: u32) -> twila_vm::Result<Value> {
        Err(Crash::new(NOT_HERE))
    }
    fn app(&mut self) -> twila_vm::Result<Value> {
        Err(Crash::new(NOT_HERE))
    }
    fn nav(&mut self, _: Nav, _: Vec<Value>) -> twila_vm::Result<Value> {
        Err(Crash::new(NOT_HERE))
    }
    fn back_to(&mut self, _: UiId) -> twila_vm::Result<()> {
        Err(Crash::new(NOT_HERE))
    }
    fn global(&mut self, _: &str) -> Option<Value> {
        None
    }
    fn call(
        &mut self,
        vm: &Vm,
        module: &str,
        name: &str,
        args: &[Value],
    ) -> Option<twila_vm::Result<Value>> {
        match (module, name) {
            ("global", "launch") if self.device.is_some() => {
                let p = &self.module.program;
                let locale = match args.get(1) {
                    Some(Value::Str(l)) => Some(l.to_string()),
                    _ => None,
                };
                let offline = matches!(args.get(2), Some(Value::Bool(true)));
                let cmd = launch_command(p, args.first(), locale.as_deref(), offline);
                let cmd: Vec<&str> = cmd.iter().map(String::as_str).collect();
                let d = self.device.as_deref_mut()?;
                if let Err(e) = d.drive(&cmd) {
                    return Some(Err(Crash::new(format!("the app didn't start: {e}"))));
                }
                // The test writes dates and numbers as the phone's app does.
                if let Ok(l) = d.drive(&["locale"])
                    && let Some(code) = l.split_whitespace().next()
                {
                    vm.set_locale(code);
                }
                self.launched += 1;
                Some(Ok(Object::value(
                    "TestApp",
                    vec![("app", Value::Int(self.launched as i64 - 1))],
                )))
            }
            ("global", "launch") => {
                let mut h = Headless::with_vm(
                    Vm::with_natives(self.module.clone(), &self.natives),
                    Box::new(MemoryStorage::default()),
                    self.mocks.clone(),
                );
                let at = match args.first() {
                    // `launch(Shop())`, the app itself, starts it as usual.
                    Some(Value::Ui(r)) if Some(r.ui) == self.module.program.app => None,
                    Some(v @ Value::Ui(_)) => Some(v.clone()),
                    _ => None,
                };
                if let Some(Value::Str(l)) = args.get(1) {
                    h.rt.set_locale(l);
                }
                if matches!(args.get(2), Some(Value::Bool(true))) {
                    h.rt.set_offline(true);
                }
                h.launch_at(at);
                vm.set_locale(&h.rt.locale().code);
                let crash = h.rt.crash.as_ref().map(|c| c.to_string());
                self.apps.push(h);
                if let Some(c) = crash {
                    return Some(Err(Crash::new(format!("the app crashed at launch: {c}"))));
                }
                Some(Ok(Object::value(
                    "TestApp",
                    vec![("app", Value::Int(self.apps.len() as i64 - 1))],
                )))
            }
            ("global", "forAll") => Some(crate::property::for_all(vm, self, args)),
            ("TestApp", _) => Some(self.test_app(name, args)),
            // Records live in an app's storage, and each launch has its own.
            ("table", _) => Some(Err(Crash::new(
                "a test reaches stored records through an app: `launch(...)` it and use its screens",
            ))),
            _ => None,
        }
    }
}

/// A screen dump without node ids (`Text #12`): they shift whenever a view
/// is added elsewhere, which isn't a change a snapshot should report.
fn without_ids(dump: &str) -> String {
    let mut out = String::with_capacity(dump.len());
    for line in dump.lines() {
        // "    Text #12 value=..." : the id follows the kind, the first word.
        let indent = line.len() - line.trim_start().len();
        let kind_end = line[indent..].find(' ').map_or(line.len(), |i| indent + i);
        let rest = &line[kind_end..];
        let digits = rest
            .strip_prefix(" #")
            .map_or(0, |r| r.chars().take_while(char::is_ascii_digit).count());
        if digits > 0 {
            out.push_str(&line[..kind_end]);
            out.push_str(&rest[2 + digits..]);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod snapshot_tests {
    #[test]
    fn snapshots_leave_node_ids_out() {
        assert_eq!(
            super::without_ids("Text #12 value=\"Room #4\"\n  Button #3\n"),
            "Text value=\"Room #4\"\n  Button\n"
        );
    }
}
