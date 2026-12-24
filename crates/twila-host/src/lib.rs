//! One running app on a device host: the runtime plus layout, crash log
//! and `twila drive`, with no platform code. The Android (JNI) and iOS
//! (C ABI) hosts wrap it, and it's tested on the desktop.

pub mod updates;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::JoinHandle;

use twila_layout::{Layout, Measure};
use twila_runtime::{MemoryStorage, Runtime};
use twila_std::storage::SqliteStorage;
use twila_vm::bytecode::Module;

/// The app's private files folder, where stored state lives: set by the
/// host before the app starts.
pub static FILES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Stored state, being opened by [`set_files`] for the first app.
static OPENING: Mutex<Option<JoinHandle<SqliteStorage>>> = Mutex::new(None);

/// The app's private files folder; before the app starts. Its stored state
/// starts opening now, on another thread, while the platform is still
/// making the window: a few ms of disk that launch needn't wait for.
pub fn set_files(dir: PathBuf) {
    if FILES.set(dir.clone()).is_err() {
        return;
    }
    let open = std::thread::Builder::new()
        .name("twila-open".into())
        .spawn(move || SqliteStorage::open(state_db(&dir)));
    *OPENING.lock().unwrap_or_else(|e| e.into_inner()) = open.ok();
}

fn state_db(files: &Path) -> PathBuf {
    files.join("twila").join("state.db")
}

fn open_storage(files: &Path) -> SqliteStorage {
    let opening = (OPENING.lock().unwrap_or_else(|e| e.into_inner())).take();
    opening
        .and_then(|t| t.join().ok())
        .unwrap_or_else(|| SqliteStorage::open(state_db(files)))
}

/// Check and compile a dev build on the device.
#[cfg(not(feature = "dev"))]
pub fn compile(_: &str) -> Result<Module, String> {
    Err("this is a release build: it runs the program it was built with".into())
}

/// Check and compile a dev build on the device: one file, or a
/// [`twila_types::bundle`] of the program's files.
#[cfg(feature = "dev")]
pub fn compile(source: &str) -> Result<Module, String> {
    let checked = twila_types::check_bundle(source);
    let mut errors = String::new();
    for (id, file) in checked.user_files() {
        for d in checked.diagnostics(id) {
            let line = file.text[..d.span.start as usize].matches('\n').count() + 1;
            let path = file.path.display();
            errors.push_str(&format!("{path}:{line}: {}: {}\n", d.code, d.message));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut program = twila_mir::lower(&checked);
    // `env.<name>`: the values `twila dev` resolved (ADR-028).
    if let Some(files) = twila_types::bundle::decode(source)
        && let Some((_, text)) = files
            .iter()
            .find(|(p, _)| p == std::path::Path::new(twila_types::env::BUNDLE_PATH))
    {
        program.set_env(&twila_types::env::decode(text));
    }
    Ok(twila_vm::bytecode::compile(program))
}

pub struct App {
    pub rt: Runtime,
    pub layout: Layout,
    /// Crash reports stored but not yet given to the host's log.
    pub unlogged: Vec<String>,
    /// Dev builds: the tree the ops built, so `twila drive` can find
    /// views by what they show.
    #[cfg(feature = "dev")]
    pub mirror: twila_ui_proto::Tree,
    /// Dev builds: log lines given to the host's log, not yet to
    /// `twila drive logs`.
    #[cfg(feature = "dev")]
    pub drive_log: Vec<String>,
    /// Dev builds: where a `twila test` `launch(...)` starts the app over,
    /// once the host has cleared its views (see [`App::relaunch`]).
    #[cfg(feature = "dev")]
    relaunch_at: Option<Option<twila_vm::Value>>,
    /// Dev builds: the language a test's `launch(..., locale:)` asked for.
    #[cfg(feature = "dev")]
    relaunch_locale: Option<String>,
    /// Dev builds: `launch(..., offline: true)` starts with no connection.
    #[cfg(feature = "dev")]
    relaunch_offline: bool,
    /// Dev builds: the list and row count a `scrollToEnd` scrolled to, so
    /// the host's second run of it loads more instead of scrolling again.
    #[cfg(feature = "dev")]
    scrolled_to_end: Option<(u32, usize)>,
    /// The phone's language, as the host last said.
    phone_locale: String,
}

/// What a `twila drive` command does on the device.
#[cfg(feature = "dev")]
#[derive(Debug, PartialEq)]
pub enum Drive {
    /// Done; the answer.
    Done(String),
    /// The host types this into the field, as a person would.
    Type(u32, String),
    /// The host flips this checkbox or toggle, as a person's tap would.
    Toggle(u32),
    /// The host clears its views, then calls [`App::relaunch`].
    Relaunch,
    /// The host's tab bar (this `Tabs` node) shows this tab.
    SelectTab(u32, usize),
    /// The host scrolls this native list to this row, as a person would to
    /// reach it, then runs the same command again.
    ScrollTo(u32, usize),
    Failed(String),
}

impl App {
    pub fn new(module: Module, width: f32, height: f32) -> App {
        App::with_vm(twila_vm::Vm::new(module), width, height)
    }

    /// A release build's app, with its native code.
    pub fn with_vm(vm: twila_vm::Vm, width: f32, height: f32) -> App {
        let mut problem = None;
        let storage: Box<dyn twila_runtime::Storage> = match FILES.get() {
            Some(dir) => {
                let s = open_storage(dir);
                problem = s.problem.clone();
                Box::new(s)
            }
            None => Box::new(MemoryStorage::default()),
        };
        let mut rt = Runtime::with_vm(vm, storage);
        rt.set_window(width, height);
        rt.files_dir = FILES.get().map(|d| d.join("files"));
        rt.log.extend(problem);
        rt.start_workers();
        // Lists are RecyclerViews: rows are bound as they show.
        rt.virtual_lists = true;
        // The phone answers permissions and hand-offs itself, except in
        // `twila test` (`relaunch`), where the runtime stands in (ADR-025).
        rt.stand_in = None;
        App {
            rt,
            layout: Layout::new(width, height),
            unlogged: Vec::new(),
            #[cfg(feature = "dev")]
            mirror: Default::default(),
            #[cfg(feature = "dev")]
            drive_log: Vec::new(),
            #[cfg(feature = "dev")]
            relaunch_at: None,
            #[cfg(feature = "dev")]
            scrolled_to_end: None,
            #[cfg(feature = "dev")]
            relaunch_locale: None,
            #[cfg(feature = "dev")]
            relaunch_offline: false,
            phone_locale: "en".into(),
        }
    }

    /// The phone's language ("fr-FR"): before launch, the one to start in;
    /// after, the person changed it, and the app shows itself in the new
    /// one (ADR-024).
    pub fn set_locale(&mut self, code: &str) {
        self.phone_locale = code.to_string();
        self.rt.set_locale(code);
    }

    /// The window changed size: layout fills it, and views that ask
    /// `device.window()` draw again.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.layout.resize(width, height);
        self.rt.set_window(width, height);
    }

    /// New crash reports go to `twila/crashes.log` in the app's files
    /// (the last 64 KB are kept) and wait for the host's log.
    fn store_crashes(&mut self) {
        if self.rt.crash_reports.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.rt.crash_reports);
        if let Some(dir) = FILES.get() {
            let path = dir.join("twila").join("crashes.log");
            let mut text = std::fs::read_to_string(&path).unwrap_or_default();
            for r in &new {
                text.push_str(r);
                text.push_str("\n\n");
            }
            const KEEP: usize = 64 * 1024;
            if text.len() > KEEP {
                // Drop whole reports from the front.
                let cut = text.len() - KEEP;
                let at = text[cut..].find("\n\n").map_or(text.len(), |i| cut + i + 2);
                text.drain(..at);
            }
            let _ = std::fs::create_dir_all(path.parent().expect("has a parent"));
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, &text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        self.unlogged.extend(new);
    }

    pub fn launch(&mut self) {
        self.rt.launch(None);
    }

    /// Start with no screen: the phone woke the app in the background
    /// (ADR-034). The host then sends the event it woke it for
    /// (`backgroundRefresh`, `region`) as a device event.
    pub fn launch_in_background(&mut self) {
        self.rt.launch_in_background();
    }

    pub fn reload(&mut self, module: Module) {
        let placeholder = Runtime::new(
            twila_vm::bytecode::compile(Default::default()),
            Box::new(MemoryStorage::default()),
        );
        let old = std::mem::replace(&mut self.rt, placeholder);
        self.rt = old.reload(module);
    }

    /// A control's new value from the person using it. Dev builds note it in
    /// the mirror too: the runtime doesn't send back what a control shows.
    pub fn change(&mut self, id: u32, value: twila_ui_proto::Prop) {
        #[cfg(feature = "dev")]
        for name in self.rt.bound_props(id) {
            if let Some(n) = self.mirror.nodes.get_mut(&id) {
                n.props.insert(name, value.clone());
            }
        }
        self.event(|rt| rt.change(id, value));
    }

    /// The person (or `twila drive`) chose tab `index` of the `Tabs` node
    /// `tabs`: with `Tabs(stacks: true)` that tab's stack shows. Dev builds
    /// note it, so the driver sees only that tab.
    pub fn tab_shown(&mut self, tabs: u32, index: usize) {
        #[cfg(feature = "dev")]
        twila_runtime::headless::show_tab(&mut self.mirror, tabs, index);
        self.event(|rt| rt.tab_shown(tabs, index));
    }

    /// The person tapped the tab already showing: with `Tabs(stacks:
    /// true)`, that tab goes back to its first screen.
    pub fn tab_again(&mut self, tabs: u32) {
        self.event(|rt| rt.tab_again(tabs));
    }

    /// A user event. Its failure (a stale node) is logged, not fatal.
    pub fn event(&mut self, f: impl FnOnce(&mut Runtime) -> Result<(), String>) {
        if let Err(e) = f(&mut self.rt) {
            self.rt.log.push(format!("event: {e}"));
        }
    }

    /// Ops since the last flush, with frames for what moved, encoded.
    pub fn flush(&mut self, m: &mut dyn Measure) -> Vec<u8> {
        self.store_crashes();
        let mut ops = self.rt.take_ops();

        #[cfg(feature = "dev")]
        if let Err(e) = self.mirror.apply_all(&ops) {
            for line in e.0.lines() {
                self.rt.log.push(format!("host: {line}"));
            }
        }
        self.layout.apply(&ops);
        self.layout.compute(m);
        // Each row a list holds is laid out on its own at the list's width
        // (a column's, in a grid).
        for (cell, list) in self.rt.bound_cells() {
            if let Some(w) = self.layout.cell_width(list) {
                self.layout.compute_root(cell, w, m);
            }
        }
        ops.extend(self.layout.frame_ops());
        twila_ui_proto::encode(&ops)
    }
}

#[cfg(feature = "dev")]
impl App {
    /// A driver's gesture on the node `id` found: each step its handler hears.
    fn gesture(
        &mut self,
        id: &Result<twila_ui_proto::NodeId, String>,
        verb: &str,
        args: &[&str],
    ) -> Result<String, String> {
        let id = id.clone()?;
        for g in twila_runtime::headless::gesture_steps(verb, args)? {
            if self.rt.handler(id, g.event()).is_some() {
                self.rt.gesture(id, g)?;
            }
        }
        Ok(format!("{verb} #{id}\n"))
    }

    /// One `twila drive` command, run on the device's own runtime: what a
    /// tap or a field shows is what the phone shows. What it starts that's
    /// due at once (a call answered right away, as a test's stand-ins do)
    /// finishes before the reply, as in a headless test, instead of on the
    /// phone's next frame, after the test's next step.
    pub fn drive(&mut self, args: &[String]) -> Drive {
        let reply = self.drive_one(args);
        self.rt.finish_due();
        reply
    }

    fn drive_one(&mut self, args: &[String]) -> Drive {
        use twila_runtime::headless::{Screen, Tap};
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        let screen = Screen {
            rt: &self.rt,
            tree: &self.mirror,
            collapsed: &[],
        };
        // The crash view's own buttons can be tapped, as a person would.
        let recovering = matches!(a.as_slice(), ["tap", "Try again" | "Go back"]);
        if let Some(c) = &self.rt.crash
            && !recovering
            && matches!(
                a.first(),
                Some(
                    &("tap"
                        | "type"
                        | "sees"
                        | "swipe"
                        | "refresh"
                        | "scrollToEnd"
                        | "scrollTo"
                        | "submit"
                        | "back"
                        | "dismiss"
                        | "open"
                        | "longPress"
                        | "doubleTap"
                        | "drag"
                        | "pinch"
                        | "rotate"
                        | "menu")
                )
            )
        {
            return Drive::Failed(format!(
                "the app crashed: {c}. The screen shows:\n{}",
                screen.dump(&|_| String::new())
            ));
        }
        let r =
            match a.as_slice() {
                ["tree"] => Ok(screen.dump(&|_| String::new())),
                ["launch", at @ ..] => {
                    return match twila_runtime::testing::launch_target(self.rt.program(), at) {
                        Ok(target) => {
                            let (locale, offline, _) = twila_runtime::testing::launch_options(at);
                            self.relaunch_locale = locale.map(str::to_string);
                            self.relaunch_offline = offline;
                            self.relaunch_at = Some(target);
                            Drive::Relaunch
                        }
                        Err(e) => Drive::Failed(e),
                    };
                }
                ["tree", "--frames"] => {
                    let layout = &self.layout;
                    Ok(screen.dump(&|id| match layout.frame(id) {
                        Some(f) => format!(" {f}"),
                        None => String::new(),
                    }))
                }
                // `twila test`: what the app handed to the phone, a line each,
                // and where the person stands on a permission (ADR-025).
                ["handedOff"] => Ok(self.rt.handed_off_lines()),
                // A widget's words as the app last drew it, and the Live
                // Activities showing, a line each (ADR-045).
                ["widget", name, size] => Ok(format!("{}\n", self.rt.widget_words(name, size))),
                ["liveActivities"] => Ok(self
                    .rt
                    .live_activities()
                    .iter()
                    .map(|s| format!("{s}\n"))
                    .collect()),
                ["permission", kind, status] => self
                    .rt
                    .set_permission(kind, status)
                    .map(|()| format!("{kind} is {status}\n")),
                // The store and the contact picker in `twila test` (ADR-036).
                ["products", ids @ ..] => {
                    self.rt
                        .set_products(ids.iter().map(|s| s.to_string()).collect());
                    Ok(format!("the store sells {}\n", ids.join(", ")))
                }
                ["willBuy", outcome] => self
                    .rt
                    .set_will_buy(outcome)
                    .map(|()| format!("buying is {outcome}\n")),
                ["completePurchase", product] => self
                    .rt
                    .complete_purchase(product)
                    .map(|()| format!("bought {product}\n")),
                words @ ["addEvent" | "setPlace", ..] => self.rt.stand_in_word(words),
                ["willPickContact", name, phone] => {
                    self.rt.set_will_pick(name, phone);
                    Ok(format!("picks {name}\n"))
                }
                // Bluetooth devices nearby in `twila test` (ADR-056).
                words @ [
                    "willFind" | "setCharacteristic" | "setBluetooth" | "loseDevice",
                    ..,
                ] => twila_runtime::bluetooth::drive(&mut self.rt, words)
                    .unwrap_or_else(|| Err(format!("`{}` needs its arguments", words[0]))),
                // eSIM installs and visits in `twila test` (ADR-044).
                ["willInstallESim", outcome] => self
                    .rt
                    .will_install_esim(outcome)
                    .map(|()| format!("eSIM installs are {outcome}\n")),
                ["visit", city, country, code @ ..] => {
                    self.rt
                        .visit(city, country, code.first().copied().unwrap_or(""));
                    Ok(format!("at {city}, {country}\n"))
                }
                // Stopping somewhere and leaving in `twila test` (ADR-059).
                ["stopHere", minutes] => {
                    self.rt.stop_here(minutes.parse().unwrap_or(10.0));
                    Ok("stopped here\n".into())
                }
                ["leaveHere"] => {
                    self.rt.leave_here();
                    Ok("left\n".into())
                }
                // `twila test`: where the phone is, what the pickers give and
                // the code the scanner reads (ADR-032).
                ["location", lat, lng, rest @ ..] => twila_runtime::standin::place(lat, lng, rest)
                    .map(|(a, b, c)| {
                        self.rt.set_location(a, b, c);
                        format!("at {a}, {b}\n")
                    }),
                // The phone crossed a watched region (ADR-037), as it says
                // with the app behind or closed.
                ["region", how @ ("enter" | "leave"), id] => self
                    .rt
                    .cross(id, *how == "enter")
                    .map(|()| format!("{how} {id}\n")),
                // A test's `app.push(...)` (ADR-034): a message as the phone
                // gives it, with the app open, or tapped by the person.
                ["push", how @ ("open" | "tap"), json] => twila_runtime::Push::parse(json)
                    .and_then(|m| {
                        self.rt
                            .push(&m, *how == "tap")
                            .map(|()| format!("pushed \"{}\"\n", m.title))
                    }),
                // A test's `app.backgroundRefresh()`: start it, then ask
                // `refreshing` until it's done.
                ["backgroundRefresh"] => {
                    self.rt.background_refresh();
                    Ok("refreshing\n".to_string())
                }
                ["refreshing"] => Ok(if self.rt.refreshing() {
                    "yes\n"
                } else {
                    "no\n"
                }
                .to_string()),
                ["pick", files @ ..] => {
                    self.rt
                        .will_pick(files.iter().map(|f| f.to_string()).collect());
                    Ok(format!("picks {}\n", files.len()))
                }
                ["scan", code @ ..] => {
                    let code = code.first().map(|c| c.to_string());
                    let said = format!("scans {}\n", code.as_deref().unwrap_or("nothing"));
                    self.rt.will_scan(code);
                    Ok(said)
                }
                // A test's `app.willSignIn(...)`: sign-ins with the provider
                // turn out as told, without a browser (ADR-033).
                ["willSignIn", provider, rest @ ..] => {
                    let at = |i: usize| rest.get(i).copied().unwrap_or("");
                    self.rt
                        .will_sign_in(provider, at(0), at(1), at(2))
                        .map(|_| format!("willSignIn {provider}\n"))
                }
                // A test's `app.willPay(...)` and `app.willCheckout(...)`:
                // payment sheets and checkout pages turn out as told,
                // without a wallet or a browser (ADR-043).
                ["willPay", outcome, rest @ ..] => {
                    let token = rest.first().copied().unwrap_or("");
                    self.rt
                        .will_pay(outcome, token)
                        .map(|()| format!("willPay {outcome}\n"))
                }
                ["willCheckout", rest @ ..] => {
                    let to = rest.first().map(|s| s.to_string());
                    let said = format!(
                        "checkout comes back to {}\n",
                        to.as_deref().unwrap_or("nothing")
                    );
                    self.rt.will_checkout(to).map(|()| said)
                }
                // What a screen reader says, a line per stop.
                ["spoken"] => Ok(screen.spoken().iter().map(|s| format!("{s}\n")).collect()),
                // Requests get no answer, as with no connection, until `off`.
                ["offline", on @ ("on" | "off")] => {
                    self.rt.set_offline(*on == "on");
                    Ok(format!("offline {on}\n"))
                }
                // Move the clock on, as if this long went by (a test's `wait`).
                ["pass", secs] => match secs.trim_end_matches('s').parse::<f64>() {
                    Ok(s) if s >= 0.0 => {
                        self.rt.pass_time(s);
                        Ok(format!("passed {s} s\n"))
                    }
                    _ => Err(format!("`{secs}` isn't a number of seconds")),
                },
                // The server sends a message on an open socket or event stream.
                ["receive", from, text, event @ ..] => self
                    .rt
                    .receive(text, from, event.first().copied().unwrap_or("message"))
                    .map(|()| format!("{from} sent {text}\n")),
                ["sees", text] => {
                    if screen.sees(text) {
                        Ok(format!("saw \"{text}\"\n"))
                    } else {
                        Err(screen.dump(&|_| String::new()))
                    }
                }
                ["tap", q] => match screen.tap_target(q) {
                    Ok(Tap::Flip(id, _)) => return Drive::Toggle(id),
                    Ok(Tap::Tab(id, i)) => {
                        let again = self
                            .mirror
                            .nodes
                            .get(&id)
                            .is_some_and(|n| twila_runtime::headless::shown_tab(n) == i);
                        if again {
                            self.tab_again(id);
                        } else {
                            self.tab_shown(id, i);
                        }
                        return Drive::SelectTab(id, i);
                    }
                    Ok(Tap::Tap(id)) => {
                        let what = screen.describe(id);
                        self.rt.tap(id).map(|()| format!("tapped {what}\n"))
                    }
                    Ok(Tap::Link(url)) => {
                        self.rt.link_tapped(&url);
                        Ok(format!("opened {url}\n"))
                    }
                    Ok(Tap::Open(id, url)) => self
                        .rt
                        .open_link(id, &url)
                        .map(|()| format!("tapped the link {url}\n")),
                    Ok(Tap::Pin(id, i)) => self
                        .rt
                        .native_event(id, "pick", &format!("[{i}]"))
                        .map(|()| format!("tapped the pin \"{q}\"\n")),
                    // The runtime sends the pick back: the chart shows it.
                    Ok(Tap::Pick(id, i)) => self
                        .rt
                        .change(id, twila_ui_proto::Prop::Num(i as f64))
                        .map(|()| format!("picked \"{q}\" on the chart\n")),
                    Err(e) => {
                        // A row of a list showing, not drawn yet: scroll to it.
                        let lists: Vec<u32> = self
                            .mirror
                            .nodes
                            .iter()
                            .filter(|(id, n)| n.kind == "List" && !screen.hidden(**id))
                            .map(|(id, _)| *id)
                            .collect();
                        for list in lists {
                            if let Some(i) = self.rt.find_row(list, q) {
                                return Drive::ScrollTo(list, i);
                            }
                        }
                        Err(e)
                    }
                },
                ["back"] => match screen.stacked() {
                    Ok(()) => {
                        self.rt.back();
                        Ok("went back\n".to_string())
                    }
                    Err(e) => Err(e),
                },
                ["open", url] => self.rt.open(url).map(|()| format!("opened {url}\n")),
                ["dismiss"] => match screen.presented() {
                    Ok(()) => {
                        self.rt.back();
                        Ok("dismissed\n".to_string())
                    }
                    Err(e) => Err(e),
                },
                // Return pressed on a field: its `submit:`.
                ["submit", q] => match screen.find(q, "event") {
                    Ok(id) => self
                        .rt
                        .native_event(id, "submit", "")
                        .map(|()| "submitted\n".to_string()),
                    Err(e) => Err(e),
                },
                ["refresh"] => match screen.refreshable() {
                    Ok(list) => self
                        .rt
                        .pull_refresh(list)
                        .map(|()| "refreshed\n".to_string()),
                    Err(e) => Err(e),
                },
                ["scrollTo", row] => match row.parse::<i64>() {
                    Ok(i) => screen
                        .placed_list()
                        .and_then(|l| self.rt.scroll_to(l, i))
                        .map(|()| format!("scrolled to {row}\n")),
                    Err(_) => Err(format!("\"{row}\" isn't an item's number")),
                },
                // The list's end (ADR-041): the phone scrolls its real list
                // to the last row first, as a finger would, then runs this
                // again and `more` runs. A bound row isn't proof it shows:
                // lists bind rows just below the screen too.
                ["scrollToEnd"] => match screen.more_list() {
                    Ok(list) => {
                        let count = match self
                            .mirror
                            .nodes
                            .get(&list)
                            .and_then(|n| n.props.get("count"))
                        {
                            Some(twila_ui_proto::Prop::Num(n)) => *n as usize,
                            _ => 0,
                        };
                        // A person waits for the spinner before scrolling on;
                        // `twila test` asks again until it's gone.
                        if self.rt.loading_more(list) {
                            return Drive::Failed(
                                "the list is still loading its next page; try again".into(),
                            );
                        }
                        if count > 0 && self.scrolled_to_end.take() != Some((list, count)) {
                            self.scrolled_to_end = Some((list, count));
                            return Drive::ScrollTo(list, count - 1);
                        }
                        self.rt
                            .load_more(list)
                            .map(|()| "scrolled to the end\n".to_string())
                    }
                    Err(e) => Err(e),
                },
                // A swipe gesture (`on swipe(dir)`), when something shows `row`
                // and handles it; else a list row's swipe action.
                ["swipe", q, dir @ ("left" | "right" | "up" | "down")]
                    if screen.gesture_target(q, "swipe").is_ok() =>
                {
                    self.gesture(&screen.gesture_target(q, "swipe"), "swipe", &[dir])
                }
                ["menu", q, action] => match screen.menu_item(q, action) {
                    Ok(id) => self
                        .rt
                        .tap(id)
                        .map(|()| format!("chose \"{action}\" in the menu of \"{q}\"\n")),
                    Err(e) => Err(e),
                },
                [
                    verb @ ("longPress" | "doubleTap" | "drag" | "pinch" | "rotate"),
                    q,
                    rest @ ..,
                ] => self.gesture(&screen.gesture_target(q, verb), verb, rest),
                ["swipe", row, action] => match screen.row(row) {
                    Ok((list, index)) => self
                        .rt
                        .row_actions(list, index)
                        .and_then(|a| twila_runtime::headless::swipe_index(&a, row, action))
                        .and_then(|k| self.rt.row_action(list, index, k))
                        .map(|()| format!("swiped \"{row}\": {action}\n")),
                    Err(e) => Err(e),
                },
                ["type", q, text] => {
                    return match screen.find(q, "change") {
                        Ok(id) => Drive::Type(id, text.to_string()),
                        Err(e) => Drive::Failed(e),
                    };
                }
                // A test's `app.tracked()`: what the app gave `track(...)`.
                ["tracked"] => Ok(self.rt.tracked().iter().map(|s| format!("{s}\n")).collect()),
                // A test's `app.flags([...])`: `name=on` or `name=off` each.
                ["flags", values @ ..] => {
                    let values: Vec<(String, bool)> = values
                        .iter()
                        .filter_map(|v| {
                            let (k, on) = v.rsplit_once('=')?;
                            Some((k.to_string(), on == "on"))
                        })
                        .collect();
                    self.rt.set_flags(&values);
                    Ok(format!("flags {}\n", values.len()))
                }
                // A test's `app.biometrics(...)`: Face ID or the fingerprint
                // reader answer as told, without asking the person.
                ["biometrics", outcome, kind] => {
                    match twila_runtime::testing::biometrics(outcome, kind) {
                        Ok((passes, kind)) => {
                            self.rt.set_biometrics(passes, kind);
                            Ok(format!("biometrics {outcome}\n"))
                        }
                        Err(e) => Err(e.to_string()),
                    }
                }
                ["describe", n] => Ok(n.parse().map(|id| screen.describe(id)).unwrap_or_default()),
                ["state"] => Ok(twila_runtime::headless::state(&mut self.rt)),
                // Show the app in another language, as if the phone's changed.
                ["locale"] => Ok(format!(
                    "{}{}\n",
                    self.rt.locale().code,
                    if self.layout.rtl() {
                        " (right to left)"
                    } else {
                        ""
                    }
                )),
                ["locale", code] => {
                    self.set_locale(code);
                    Ok(format!("now in {}\n", self.rt.locale().code))
                }
                ["logs"] => {
                    let lines = std::mem::take(&mut self.drive_log);
                    Ok(lines.iter().map(|l| format!("{l}\n")).collect())
                }
                [] => Err("no command".into()),
                [cmd, ..] => Err(format!(
                    "`twila drive` doesn't understand `{cmd}` on a device"
                )),
            };
        match r {
            Ok(t) => Drive::Done(t),
            Err(e) => Drive::Failed(e),
        }
    }

    /// Start the app over for a `twila test` `launch(...)`, as if just
    /// installed: state in memory, at the screen the command gave.
    pub fn relaunch(&mut self) {
        let Some(at) = self.relaunch_at.take() else {
            return;
        };
        let placeholder = Runtime::new(
            twila_vm::bytecode::compile(Default::default()),
            Box::new(MemoryStorage::default()),
        );
        let old = std::mem::replace(&mut self.rt, placeholder);
        let locale = self
            .relaunch_locale
            .take()
            .unwrap_or_else(|| self.phone_locale.clone());
        self.rt = old.restart(Box::new(MemoryStorage::default()), at, &locale);
        if std::mem::take(&mut self.relaunch_offline) {
            self.rt.set_offline(true);
        }
        self.mirror = Default::default();
        let (w, h) = self.layout.size();
        self.layout = Layout::new(w, h);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn list_rows_get_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bench/list10k.twl"
        ))
        .unwrap();
        let mut app = App::new(crate::compile(&src).unwrap(), 360.0, 640.0);
        app.launch();
        let mut tree = Tree::default();
        tree.apply_all(&decode(&app.flush(&mut twila_layout::Approx)).unwrap())
            .unwrap();
        let list = tree
            .walk()
            .into_iter()
            .find(|i| tree.nodes[i].kind == "List")
            .unwrap();
        // The list fills the screen below the toolbar.
        let f = tree.nodes[&list].frame.unwrap();
        assert!(f[3] > 400.0, "{f:?}");
        let cell = app.rt.bind_row(list, 5, None).unwrap();
        tree.apply_all(&decode(&app.flush(&mut twila_layout::Approx)).unwrap())
            .unwrap();
        let c = tree.nodes[&cell].frame.unwrap();
        assert_eq!(c[2], 360.0);
        assert!(c[3] >= 44.0 && c[3] < 80.0, "{c:?}");
    }

    /// Rows a native list holds stay as a fresh draw would show them while
    /// the list changes around them: a row's own item, another row's, rows
    /// added, state the rows read, and a list given as a value.
    #[test]
    fn bound_rows_follow_every_change() {
        use twila_ui_proto::Prop;
        let src = r#"
type Item {
  id: Int
  title: String
  done: Bool = false
}

app Rows {
  state items = [Item(id: 1, title: "a"), Item(id: 2, title: "b"), Item(id: 3, title: "c")]
  state mark = "*"
  state flat = ["x", "y"]

  view {
    Screen(title: "Rows") {
      Button("Add") { items.append(Item(id: items.count + 1, title: "new")) }
      Button("Mark") { mark = mark + "*" }
      Button("Rename") { items[1].title = "B" }
      Button("Flat") { flat.append("z") }
      Button("Shift") { flat = ["w", "x", "y", "z"] }
      List($items) { $item in
        Row {
          Checkbox(checked: $item.done)
          Text("{mark} {item.title} {items.count}")
        }
      }
      List(flat) { f in
        Text("{f} {mark}")
      }
    }
  }
}
"#;
        let mut app = App::new(crate::compile(src).unwrap(), 360.0, 640.0);
        app.rt.check_plans = true;
        app.launch();
        let mut tree = Tree::default();
        let sync = |app: &mut App, tree: &mut Tree| {
            tree.apply_all(&decode(&app.flush(&mut twila_layout::Approx)).unwrap())
                .unwrap();
        };
        sync(&mut app, &mut tree);
        let lists: Vec<u32> = tree
            .walk()
            .into_iter()
            .filter(|i| tree.nodes[i].kind == "List")
            .collect();
        for &l in &lists {
            for i in 0..2 {
                app.rt.bind_row(l, i, None).unwrap();
            }
        }
        sync(&mut app, &mut tree);
        let button = |tree: &Tree, label: &str| {
            *tree
                .nodes
                .iter()
                .find(|(_, n)| {
                    n.kind == "Button" && n.props.get("label") == Some(&Prop::Str(label.into()))
                })
                .unwrap()
                .0
        };
        let check = *tree
            .nodes
            .iter()
            .find(|(_, n)| n.kind == "Checkbox")
            .unwrap()
            .0;
        // Each step checks every bound row against a fresh draw
        // (`check_plans`), and the tree takes the ops.
        app.change(check, Prop::Bool(true));
        sync(&mut app, &mut tree);
        for label in ["Add", "Mark", "Rename", "Flat", "Shift", "Add", "Mark"] {
            let b = button(&tree, label);
            app.event(|rt| rt.tap(b));
            sync(&mut app, &mut tree);
        }
        let shown: Vec<String> = tree
            .nodes
            .values()
            .filter_map(|n| match n.props.get("value") {
                Some(Prop::Str(s)) if n.kind == "Text" => Some(s.clone()),
                _ => None,
            })
            .collect();
        assert!(shown.contains(&"*** B 5".to_string()), "{shown:?}");
        assert!(shown.contains(&"x ***".to_string()), "{shown:?}");
        assert!(!shown.contains(&"y ***".to_string()), "{shown:?}");
        assert!(app.rt.crash.is_none(), "{:?}", app.rt.crash);
    }

    /// A phone's dev build reads `env.<name>` from the bundle `twila dev`
    /// sends (ADR-028).
    #[test]
    fn a_dev_bundle_carries_the_env() {
        use twila_types::env::{EnvKind, EnvValue};
        let env = twila_types::env::encode(&[EnvValue {
            name: "apiBase".into(),
            kind: EnvKind::Text,
            text: "https://dev.example".into(),
            secret: false,
        }]);
        let bundle = twila_types::bundle::encode(&[
            (
                "demo/main.twl".into(),
                "use env\n\napp Demo {\n  view {\n    Text(env.apiBase)\n  }\n}\n".into(),
            ),
            ("demo/twila.toml".into(), "[env]\napiBase = \"x\"\n".into()),
            (
                std::path::Path::new("demo").join(twila_types::env::BUNDLE_PATH),
                env,
            ),
        ]);
        let mut app = App::new(crate::compile(&bundle).unwrap(), 360.0, 640.0);
        app.launch();
        app.flush(&mut twila_layout::Approx);
        let Drive::Done(tree) = app.drive(&["tree".to_string()]) else {
            panic!("tree failed")
        };
        assert!(tree.contains("https://dev.example"), "{tree}");
    }

    use super::*;
    use twila_runtime::testing::launch_target;
    use twila_ui_proto::{Op, Tree, decode};

    /// What a tap's `await` got at once is done when the drive answers, not
    /// on the phone's next frame, however long ago the last one was.
    #[test]
    fn a_driven_tap_finishes_what_is_due() {
        let src = "screen Home {\n  view {\n    Button(\"Turn on\") { await allow() }\n  }\n\n  fn allow() async {\n    if !(await Permissions.ask(.notifications)) {\n      Permissions.openSettings()\n    }\n  }\n}\n\napp Demo {\n  start Home()\n}\n";
        let mut app = App::new(crate::compile(src).unwrap(), 360.0, 640.0);
        app.launch();
        app.rt.stand_in = Some(Default::default());
        app.rt.set_permission("notifications", "denied").unwrap();
        app.flush(&mut twila_layout::Approx);
        app.rt.host_tick(0.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.rt.call_began();
        let tap = ["tap".to_string(), "Turn on".to_string()];
        assert!(matches!(app.drive(&tap), Drive::Done(_)));
        app.rt.call_ended();
        assert_eq!(app.rt.handed_off(), ["opened settings"]);
    }

    #[test]
    fn drive_finds_and_taps_what_the_phone_shows() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/todos.twl"
        ))
        .unwrap();
        let mut app = App::new(crate::compile(&src).unwrap(), 360.0, 640.0);
        app.launch();
        app.flush(&mut twila_layout::Approx);
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let Drive::Done(tree) = app.drive(&args(&["tree"])) else {
            panic!("tree failed")
        };
        assert!(tree.contains("TextField"), "{tree}");
        // Typing is left to the host, so the real field shows the text.
        let Drive::Type(id, text) = app.drive(&args(&["type", "What needs doing?", "milk"])) else {
            panic!("type failed")
        };
        assert_eq!(text, "milk");
        app.event(|rt| rt.change(id, twila_ui_proto::Prop::Str(text)));
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(app.drive(&args(&["tap", "Add"])), Drive::Done(_)));
        app.flush(&mut twila_layout::Approx);
        // The new row shows once the RecyclerView binds it.
        let list = app
            .mirror
            .walk()
            .into_iter()
            .find(|i| app.mirror.nodes[i].kind == "List")
            .unwrap();
        app.rt.bind_row(list, 0, None).unwrap();
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(
            app.drive(&args(&["sees", "milk"])),
            Drive::Done(_)
        ));
        assert!(matches!(
            app.drive(&args(&["tap", "Nope"])),
            Drive::Failed(_)
        ));
        // A row the list hasn't drawn yet: the phone scrolls to it first.
        let Drive::Type(id, _) = app.drive(&args(&["type", "What needs doing?", "eggs"])) else {
            panic!("type failed")
        };
        app.event(|rt| rt.change(id, twila_ui_proto::Prop::Str("eggs".into())));
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(app.drive(&args(&["tap", "Add"])), Drive::Done(_)));
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(
            app.drive(&args(&["tap", "eggs"])),
            Drive::ScrollTo(l, 1) if l == list
        ));
    }

    #[test]
    fn todos_flush_with_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/todos.twl"
        ))
        .unwrap();
        let module = crate::compile(&src).unwrap();
        let mut app = App::new(module, 360.0, 640.0);
        app.launch();
        let ops = decode(&app.flush(&mut twila_layout::Approx)).unwrap();
        let mut tree = Tree::default();
        tree.apply_all(&ops).unwrap();
        assert!(ops.iter().any(|o| matches!(o, Op::Frame { .. })));
        // Every node got a frame.
        assert!(tree.nodes.values().all(|n| n.frame.is_some()));
        assert!(crate::compile("app A { view { Text(1 + ) } }").is_err());
    }

    /// A phone for `twila test --ios`, in process: it answers drive
    /// commands as the iOS and Android hosts do (typing into the field,
    /// flipping the control, clearing views on launch, binding the rows a
    /// list shows, waiting on its own clock).
    struct Phone {
        app: App,
        rows: std::collections::HashMap<(u32, usize), u32>,
    }

    impl Phone {
        fn settle(&mut self) {
            use twila_ui_proto::Prop;
            self.app.flush(&mut twila_layout::Approx);
            let lists: Vec<(u32, usize)> = self
                .app
                .mirror
                .nodes
                .iter()
                .filter(|(_, n)| n.kind == "List")
                .map(|(id, n)| match n.props.get("count") {
                    Some(Prop::Num(c)) => (*id, *c as usize),
                    _ => (*id, 0),
                })
                .collect();
            for (list, count) in lists {
                for i in 0..count {
                    let old = self.rows.get(&(list, i)).copied();
                    if let Some(c) = self.app.rt.bind_row(list, i, old) {
                        self.rows.insert((list, i), c);
                    }
                }
            }
            self.app.flush(&mut twila_layout::Approx);
        }
    }

    impl twila_runtime::testing::Device for Phone {
        fn drive(&mut self, args: &[&str]) -> Result<String, String> {
            use twila_ui_proto::Prop;
            if let ["wait", text, secs] = args {
                let secs: f64 = secs.parse().unwrap();
                let mut waited = 0.0;
                loop {
                    match self.drive(&["sees", text]) {
                        Ok(r) => return Ok(r),
                        Err(e) if e.starts_with("the app crashed") => return Err(e),
                        Err(e) if waited >= secs => {
                            return Err(format!(
                                "\"{text}\" didn't show within {secs} s. The screen shows:\n{e}"
                            ));
                        }
                        Err(_) => {}
                    }
                    self.app.rt.advance(0.05);
                    waited += 0.05;
                    self.settle();
                }
            }
            let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let r = match self.app.drive(&owned) {
                Drive::Done(t) => Ok(t),
                Drive::Failed(e) => Err(e),
                Drive::Type(id, text) => {
                    self.app.change(id, Prop::Str(text));
                    Ok("typed".into())
                }
                Drive::Toggle(id) => {
                    let on = self.app.mirror.nodes[&id]
                        .props
                        .values()
                        .any(|p| *p == Prop::Bool(true));
                    self.app.change(id, Prop::Bool(!on));
                    Ok("flipped".into())
                }
                Drive::SelectTab(..) => Ok("tab".into()),
                // Every row is bound here: a phone would scroll, then run the
                // command again; only `scrollToEnd` asks when rows are bound.
                Drive::ScrollTo(..) if args == ["scrollToEnd"] => {
                    self.settle();
                    return self.drive(args);
                }
                Drive::ScrollTo(..) => Err("the row isn't drawn".into()),
                Drive::Relaunch => {
                    self.rows.clear();
                    self.app.relaunch();
                    Ok("launched".into())
                }
            };
            self.settle();
            r
        }
    }

    /// Every example's tests pass on a phone as they do headless, and
    /// each `launch(...)` starts afresh.
    #[test]
    fn example_tests_pass_on_a_phone() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        let mut ran = 0;
        for name in ["counter", "todos", "checkout", "notes"] {
            let src = std::fs::read_to_string(format!("{dir}/{name}.twl")).unwrap();
            let module = crate::compile(&src).unwrap();
            let mut app = App::new(module.clone(), 390.0, 844.0);
            if let Ok(m) = std::fs::read_to_string(format!("{dir}/{name}.mocks.json")) {
                for m in twila_runtime::Mock::parse_list(&m).unwrap() {
                    app.rt.add_mock(m);
                }
            }
            app.launch();
            let mut phone = Phone {
                app,
                rows: Default::default(),
            };
            phone.settle();
            // Run twice: the second run starts from nothing too.
            for _ in 0..2 {
                let rs = twila_runtime::testing::run_tests_on(
                    std::rc::Rc::new(module.clone()),
                    &mut phone,
                    None,
                );
                for r in rs {
                    assert!(r.failure.is_none(), "{name}: {}: {:?}", r.name, r.failure);
                    ran += 1;
                }
            }
        }
        assert_eq!(ran, 18);

        // A failure says what the phone showed.
        let src = "app A {\n  view { Button(\"Go\") { } }\n}\n\ntest \"waits\" {\n  let a = launch(A())\n  a.tap(\"Go\")\n  a.waitFor(text: \"Gone\", timeout: 0.2)\n}\n";
        let module = crate::compile(src).unwrap();
        let mut app = App::new(module.clone(), 390.0, 844.0);
        app.launch();
        let mut phone = Phone {
            app,
            rows: Default::default(),
        };
        let rs = twila_runtime::testing::run_tests_on(std::rc::Rc::new(module), &mut phone, None);
        let why = rs[0].failure.as_deref().unwrap_or_default();
        assert!(why.contains("didn't show within 0.2 s"), "{why}");
        assert!(
            why.contains("the screen shows:") && why.contains("Go"),
            "{why}"
        );
    }

    #[test]
    fn biometrics_and_secure_state_on_a_phone() {
        // Each launch starts with nothing kept and no Face ID, as installed.
        let src = "app A {\n  secure stored state token: String? = none\n  state open = false\n\n  view {\n    Text(\"Token {token ?? \"none\"}\")\n    Text(if open { \"Open\" } else { \"Shut\" })\n    Button(\"Save\") { token = \"t\" }\n    Button(\"Unlock\") { open = await Biometrics.check(reason: \"Open\") }\n  }\n}\n\ntest \"unlocks\" {\n  let a = launch(A())\n  a.waitFor(text: \"Token none\")\n  a.tap(\"Unlock\")\n  a.waitFor(text: \"Shut\")\n  a.biometrics(.pass)\n  a.tap(\"Save\")\n  a.tap(\"Unlock\")\n  a.waitFor(text: \"Open\")\n}\n";
        let module = crate::compile(src).unwrap();
        let mut app = App::new(module.clone(), 390.0, 844.0);
        app.launch();
        let mut phone = Phone {
            app,
            rows: Default::default(),
        };
        for _ in 0..2 {
            let rs = twila_runtime::testing::run_tests_on(
                std::rc::Rc::new(module.clone()),
                &mut phone,
                None,
            );
            assert!(rs[0].failure.is_none(), "{:?}", rs[0].failure);
        }
        assert!(matches!(
            phone
                .app
                .drive(&["biometrics", "maybe", "face"].map(String::from)),
            Drive::Failed(_)
        ));
    }

    #[test]
    fn sign_in_is_driven_on_a_phone() {
        let bundle = twila_types::bundle::encode(&[
            (
                std::path::PathBuf::from("app.twl"),
                "app A {\n  state who = \"nobody\"\n\n  view {\n    Text(who)\n    Button(\"Google\") {\n      let c = await Auth.signIn(\"google\") catch {\n        return\n      }\n      who = c?.email ?? \"cancelled\"\n    }\n  }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("twila.toml"),
                "[auth.google]\nclient = \"1-a.apps.googleusercontent.com\"\n".to_string(),
            ),
        ]);
        let mut app = App::new(crate::compile(&bundle).unwrap(), 360.0, 640.0);
        app.launch();
        app.flush(&mut twila_layout::Approx);
        let drive = |app: &mut App, line: &str| {
            app.drive(&line.split(' ').map(String::from).collect::<Vec<_>>())
        };
        assert_eq!(
            drive(&mut app, "willSignIn google pass kofi@example.com"),
            Drive::Done("willSignIn google\n".into())
        );
        assert!(matches!(
            drive(&mut app, "willSignIn google maybe"),
            Drive::Failed(_)
        ));
        assert!(matches!(drive(&mut app, "tap Google"), Drive::Done(_)));
        app.rt.advance(0.1);
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(
            drive(&mut app, "sees kofi@example.com"),
            Drive::Done(_)
        ));
    }

    #[test]
    fn pay_and_checkout_are_driven_on_a_phone() {
        let bundle = twila_types::bundle::encode(&[(
            std::path::PathBuf::from("app.twl"),
            "use money\n\napp A {\n  state said = \"nothing\"\n\n  view {\n    Text(said)\n    Button(\"Wallet\") {\n      let p = await Pay.request(GHS(5), label: \"Data\") catch e {\n        said = e.message\n        return\n      }\n      said = p?.token ?? \"closed\"\n    }\n    Button(\"Card\") {\n      let l = await Browser.checkout(\"https://pay.example.com/c\", returnsTo: \"a://pay\")\n      said = l?.path ?? \"closed page\"\n    }\n  }\n}\n".to_string(),
        )]);
        let mut app = App::new(crate::compile(&bundle).unwrap(), 360.0, 640.0);
        app.launch();
        app.flush(&mut twila_layout::Approx);
        let drive = |app: &mut App, line: &str| {
            app.drive(&line.split(' ').map(String::from).collect::<Vec<_>>())
        };
        assert_eq!(
            drive(&mut app, "willPay pass tok_9"),
            Drive::Done("willPay pass\n".into())
        );
        assert!(matches!(drive(&mut app, "willPay maybe"), Drive::Failed(_)));
        assert!(matches!(
            drive(&mut app, "willCheckout https://x"),
            Drive::Failed(_)
        ));
        assert!(matches!(drive(&mut app, "tap Wallet"), Drive::Done(_)));
        app.rt.advance(0.1);
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(drive(&mut app, "sees tok_9"), Drive::Done(_)));
        assert!(matches!(
            drive(&mut app, "willCheckout a://pay/success"),
            Drive::Done(_)
        ));
        assert!(matches!(drive(&mut app, "tap Card"), Drive::Done(_)));
        app.rt.advance(0.1);
        app.flush(&mut twila_layout::Approx);
        assert!(matches!(
            drive(&mut app, "sees pay/success"),
            Drive::Done(_)
        ));
    }

    #[test]
    fn launch_names_a_screen_of_this_build() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/checkout.twl"
        ))
        .unwrap();
        let module = crate::compile(&src).unwrap();
        let p = &module.program;
        // (Arguments that fit are covered by `example_tests_pass_on_a_phone`.)
        assert!(launch_target(p, &["Nowhere"]).is_err());
        assert!(launch_target(p, &["Checkout", "{not json"]).is_err());
        assert!(matches!(launch_target(p, &[]), Ok(None)));
    }
}
