//! Reactive cells, end-of-event flush, navigation stack, screen lifecycle
//! and crash boundaries (docs/03 §2), on the dev VM.
//!
//! A [`Runtime`] owns the instances of the app and its screens and
//! components. Events come in ([`Runtime::tap`], [`Runtime::change`],
//! [`Runtime::advance`]); handlers run on the VM; when they changed state,
//! the end of the event re-renders and queues mount ops for the host
//! ([`Runtime::take_ops`]). Async work (`http`, `time.sleep`) runs on a
//! virtual clock, so headless runs and tests are repeatable.

mod appearance;
pub mod auth;
pub mod bluetooth;
mod crash;
mod device;
mod game;
pub mod graphics;
pub mod headless;
mod hooks;
pub mod html;
mod http;
mod mock;
mod native;
pub mod net;
pub mod pay;
mod persist;
pub mod pool;
mod property;
mod purchases;
mod push;
mod region;
mod render;
mod rich;
mod snapshot;
pub mod standin;
mod stops;
mod stored;
mod stream;
pub mod table;
mod tabs;
pub mod testing;
pub mod theme;
mod visits;
pub mod widgets;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_places;
#[cfg(test)]
mod tests_rich;
#[cfg(test)]
mod tests_widgets;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use twila_ui_proto::{NodeId, Op, Prop};
use twila_vm::bytecode::Module;
use twila_vm::mir::{FnId, Nav, UiId, UiKind, UiMember};
use twila_vm::{Crash, Fiber, Host, InstanceId, Object, Outcome, Root, Seg, UiRef, Value, Vm};

pub use game::{GameState, Touch};
pub use native::{Answer as NativeAnswer, Native};
pub use net::{HttpReply, HttpRequest, Net, NetEvent, StreamEvent, StreamRequest};
pub use push::{Push, TEST_TOKEN};
pub use render::Mounted;
use render::{Differ, Part, RNode, Region, Subs};
pub use twila_canvas as canvas;

/// Where `stored state` lives between launches.
pub trait Storage {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: String);
    fn clear(&mut self);
    /// Make the `set`s since the last commit durable, all or none. Called
    /// once at the end of each event that changed stored state.
    fn commit(&mut self) {}

    // The tables of `stored entity`s (ADR-027). Changes to them are part
    // of the same commits; `clear` empties them too.

    /// What `table` was made with ([`Storage::make_table`]), if it exists.
    fn table_schema(&mut self, _table: &str) -> Option<String> {
        None
    }
    /// Make `table` anew, empty, with a column for each of `keys` (the
    /// `indexed` fields), remembering `schema` (its fields as declared).
    fn make_table(&mut self, _table: &str, _schema: &str, _keys: &[String]) {}
    /// The rows of `table` where every condition holds, oldest first. It
    /// may give rows where one doesn't hold (never fewer).
    fn rows(&mut self, _table: &str, _conds: &[table::Cond]) -> Vec<table::Row> {
        Vec::new()
    }
    /// The row with this id.
    fn row(&mut self, table: &str, id: &str) -> Option<table::Row> {
        self.rows(table, &[]).into_iter().find(|r| r.id == id)
    }
    fn count_rows(&mut self, table: &str) -> usize {
        self.rows(table, &[]).len()
    }
    /// Add a row, or replace the row with its id, which keeps its place.
    fn put_row(&mut self, _table: &str, _row: table::Row) {}
    fn delete_row(&mut self, _table: &str, _id: &str) {}
    fn clear_table(&mut self, _table: &str) {}
    /// Every table, copied (tests that restart an app).
    fn copy_tables(&mut self) -> table::MemTables {
        table::MemTables::new()
    }
}

/// Storage in memory (tests, headless runs): stored state, and the tables
/// of stored entities.
#[derive(Default, Clone)]
pub struct MemoryStorage(pub BTreeMap<String, String>, pub table::MemTables);

impl Storage for MemoryStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn clear(&mut self) {
        self.0.clear();
        self.1.clear();
    }
    fn table_schema(&mut self, table: &str) -> Option<String> {
        self.1.get(table).map(|t| t.schema.clone())
    }
    fn make_table(&mut self, table: &str, schema: &str, keys: &[String]) {
        self.1.insert(
            table.into(),
            table::MemTable {
                schema: schema.into(),
                keys: keys.to_vec(),
                rows: Vec::new(),
            },
        );
    }
    fn rows(&mut self, table: &str, conds: &[table::Cond]) -> Vec<table::Row> {
        self.1.get(table).map(|t| t.rows(conds)).unwrap_or_default()
    }
    fn put_row(&mut self, table: &str, row: table::Row) {
        if let Some(t) = self.1.get_mut(table) {
            t.put(row);
        }
    }
    fn delete_row(&mut self, table: &str, id: &str) {
        if let Some(t) = self.1.get_mut(table) {
            t.delete(id);
        }
    }
    fn clear_table(&mut self, table: &str) {
        if let Some(t) = self.1.get_mut(table) {
            t.rows.clear();
        }
    }
    fn copy_tables(&mut self) -> table::MemTables {
        self.1.clone()
    }
}

/// A canned HTTP response for headless runs: the first mock whose method
/// and URL match answers, after `delay` seconds of virtual time. Status 0
/// is no answer at all, as when offline.
#[derive(Clone, Debug, Default)]
pub struct Mock {
    pub method: String,
    pub url: String,
    pub status: i64,
    pub body: String,
    pub delay: f64,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Answers only this many requests, then lets the next match answer:
    /// a 503 `times: 1` before a 200 tests a retry.
    pub times: Option<u32>,
    /// A socket's or event stream's (`method` "SOCKET" or "EVENTS"): what
    /// the server sends once connected, in order. Each is sent once, so a
    /// stream that connects again carries on where it was.
    pub messages: Vec<MockMessage>,
    /// Answers only requests whose JSON body has these top-level fields
    /// with these values (each value as JSON text): `"request":
    /// {"email": "taken@example.com"}` gives one account its own answer.
    pub request: Vec<(String, String)>,
}

/// The entries [`Runtime::handed_off_lines`] wrote.
pub fn handed_off_from_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| {
            let mut out = String::new();
            let mut chars = l.chars();
            while let Some(c) = chars.next() {
                match (c, c == '\\') {
                    (_, true) => match chars.next() {
                        Some('n') => out.push('\n'),
                        Some(o) => out.push(o),
                        None => out.push('\\'),
                    },
                    (c, false) => out.push(c),
                }
            }
            out
        })
        .collect()
}

/// Of the mocks that match a request, given as (index, length of the
/// address they match on), the one that answers: the longest address, so
/// `/recipes/2` beats `/recipes` whatever their order; the first of equals,
/// so a `times:` answer comes before the one after it.
pub fn most_specific(matches: impl IntoIterator<Item = (usize, usize)>) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for (i, len) in matches {
        if best.is_none_or(|(_, l)| len > l) {
            best = Some((i, len));
        }
    }
    best.map(|(i, _)| i)
}

/// A message a mocked socket or event stream sends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MockMessage {
    /// Seconds after the one before (or after connecting).
    pub delay: f64,
    /// An event stream's event name.
    pub event: String,
    pub body: String,
}

#[derive(Debug)]
enum Slot {
    /// Not computed yet: `state` and `let` start on first use.
    Fresh,
    Value(Value),
    /// A `derived` with its cached value (cleared when state changes).
    Derived(Option<Value>),
    None,
}

struct Instance {
    ui: UiId,
    params: Vec<Value>,
    slots: Vec<Slot>,
    /// The screen it belongs to (itself, for screens).
    screen: InstanceId,
    /// Components inside it, by where they are in its view.
    components: HashMap<String, InstanceId>,
    /// What each `on change(...)` read last (ADR-048); empty until first
    /// read, at the end of the event that made it.
    watched: Vec<Option<Vec<Value>>>,
}

/// A `state` kept across a reload: name, type, value as tagged JSON.
type Saved = (String, String, String);

/// A screen kept across a reload: its id, name, arguments and `state`.
type SavedScreen = (InstanceId, String, Vec<String>, Vec<Saved>);

struct Task {
    fiber: Fiber,
    screen: InstanceId,
    /// A pulled list's `refresh`, or a list's `more` (ADR-041): the list
    /// and the prop that tells the host it's done.
    refresh: Option<(NodeId, &'static str)>,
    /// An `http.client`'s `refresh` (the client, by address): the calls
    /// waiting on it go again when it's done.
    then: Option<usize>,
    /// The app's `on crash`, handling this report (see `crash.rs`).
    crash: Option<u64>,
    /// An `on change` run (its instance and which): a newer change
    /// cancels it (ADR-048).
    watch: Option<(InstanceId, usize)>,
}

enum Timer {
    /// A try of an `http` call answered (a mock, offline, or no network).
    Http(HttpReply),
    /// A mock answered a `download`: its body goes to the file.
    Saved(HttpReply),
    /// An `http` call's next try.
    Retry,
    /// How far an `http` call (its id) has got: mocks move along too.
    Progress(u64, f64),
    Sleep,
    /// A native call's answer (mocked, or given at once to an `async` fn).
    Native(Result<Value, String>),
    /// An answer known now: a cached response, or a queued write's.
    Ready(Value),
    /// A stale cached response, while call `.1` asks the server again: the
    /// waiting task is kept to hear the fresh answer too.
    Stale(Value, u64),
    /// A socket or event stream: a mock's step, or the wait to connect again.
    Stream(u64, stream::Step),
    /// Send the oldest queued write again.
    Replay,
}

pub struct Runtime {
    vm: Rc<Vm>,
    instances: HashMap<InstanceId, Instance>,
    next_instance: u32,
    /// Screens opened with `go ... as`: how, instead of as they say.
    shown_as: HashMap<InstanceId, String>,
    app: Option<InstanceId>,
    /// The navigation stack; the last one is showing. With
    /// `Tabs(stacks: true)` in the first screen it holds the first screen,
    /// the stack of the tab showing, then what covers the tab bar
    /// (ADR-020; see `tabs.rs`).
    screens: Vec<InstanceId>,
    /// Screens pushed inside a tab: the tab showing's (on `screens`) and
    /// the other tabs' (`parked`).
    tabbed: HashSet<InstanceId>,
    /// Opened since the last render: they go with the tab showing then.
    fresh: HashSet<InstanceId>,
    /// The stacks of the tabs not showing, by tab.
    parked: BTreeMap<usize, Vec<InstanceId>>,
    /// The tab showing, of the first screen's `Tabs(stacks: true)`.
    tab: usize,
    /// `stored state` and their keys, saved at the end of each event.
    storage: Box<dyn Storage>,
    /// `secure stored state` when the host's keystore isn't used: tests,
    /// previews, and a device's `twila test` runs.
    secure: MemoryStorage,
    /// Keep `secure stored state` in the host's Keychain / Keystore
    /// (through [`Native`]) when it answers.
    secure_native: bool,
    /// What `biometrics` answers in a test (`app.biometrics(.pass)`): the
    /// check passes, and the kind the phone has (`None`: none set up).
    pub fake_biometrics: Option<(bool, Option<String>)>,
    unsaved: HashSet<(InstanceId, u32)>,
    /// The tables of `stored entity`s used this launch (ADR-027), by type.
    tables: HashMap<u32, stored::Table>,
    /// Records were written since the last commit.
    records_unsaved: bool,
    /// Tables changed since the last render, by type.
    changed_tables: HashSet<u32>,
    /// While an update runs: the tables it brings views up to date with.
    hit_tables: HashSet<u32>,
    mocks: Vec<Mock>,
    /// How many requests each mock has answered (for `times`).
    mock_used: Vec<u32>,
    /// Where requests go when no mock answers them.
    net: Option<Box<dyn Net>>,
    /// `http` calls in flight, by the id their task waits on.
    calls: HashMap<u64, http::Call>,
    /// Clients whose `refresh` is running, and the calls waiting on it.
    refreshing: HashMap<usize, (Rc<std::cell::RefCell<Object>>, Vec<u64>)>,
    /// Lists whose `more` is running (ADR-041).
    loading_more: HashSet<NodeId>,
    /// No requests get an answer, as with no connection (tests'
    /// `goOffline()`, `twila drive offline on`): see `set_offline`.
    offline: bool,
    /// The phone has a connection, as its host says (`set_connected`).
    connected: bool,
    /// Sockets and event streams the app keeps open, by id.
    streams: HashMap<u64, stream::Stream>,
    /// Each try to connect one (a wire's id) and its stream.
    wires: HashMap<u64, u64>,
    /// `queue: true` writes waiting for the connection, oldest first.
    queue: Vec<http::Queued>,
    /// The queued write going now, and the wait before the next try.
    replaying: Option<u64>,
    replay_backoff: f64,
    /// Seconds a test moved the clock on (`app.wait(30)`): `date.now()`
    /// and cached answers' ages count them.
    skipped: f64,
    /// Where `date.now()` starts instead of the wall clock: two runs
    /// that must match (the VM and the native backend) share one moment.
    pub clock: Option<f64>,
    /// The screen whose code is running (a handler, a resumed task), for
    /// what it opens (a socket belongs to it).
    acting: Option<InstanceId>,
    /// A cached answer asked again that came before its stale one was
    /// handed on: the task gets this instead.
    early: HashMap<u64, Value>,
    /// Workers for `background { }`; without them it runs inline.
    pool: Option<pool::Pool>,
    /// `background { }` runs on workers, which start with the first one.
    workers: bool,
    /// URL prefixes to send elsewhere (dev builds against a local server).
    pub rewrites: Vec<(String, String)>,
    /// Virtual seconds since launch.
    now: f64,
    /// When the host last ticked, while something waits; none when the
    /// host isn't ticking.
    ticked: Option<std::time::Instant>,
    /// Seconds from that tick to the host call being answered: `now` stands
    /// still between ticks, and a timer starts from the real time.
    late: f64,
    next_pending: u64,
    /// Asking whether to leave the top screen (`Screen(confirmLeave:)`).
    confirming: Option<String>,
    /// `await confirm(...)`: the task waiting on the person, and the question.
    asking: Option<(u64, RNode)>,
    /// What leaving does once confirmed: back to the first screen of the
    /// tab (its tab tapped again), not one screen back.
    leave_tab: bool,
    /// Screens opened by `await go`, and the pending result each fills.
    waits: HashMap<InstanceId, u64>,
    /// Results of screens that closed, for [`Runtime::end_event`] to hand on.
    results: Vec<(u64, Value)>,
    timers: BTreeMap<u64, (f64, Timer)>,
    tasks: HashMap<u64, Task>,
    /// Derived values being computed, to catch cycles.
    computing: HashSet<(InstanceId, u32)>,
    dirty: bool,
    /// Handlers to run once the current one returns (`on appear`).
    queued: Vec<(InstanceId, FnId, Vec<Value>)>,
    /// `animate(style, duration) { }` ran since the host last took ops.
    animation: Option<(String, f32)>,
    // Rendering
    mounted: Option<Mounted>,
    handlers: HashMap<NodeId, Vec<(&'static str, Value)>>,
    /// Native lists ask for rows as they show them (Android's RecyclerView)
    /// instead of getting every row up front.
    pub virtual_lists: bool,
    /// Rows a native list holds: cell root -> (list node, index, nodes).
    bound: HashMap<NodeId, (NodeId, usize, Mounted)>,
    /// What each bound row was drawn from. A change to the list that leaves
    /// a row's item as it was updates that row by its plans, not by
    /// drawing it again (a message arriving in a chat).
    drawn_from: HashMap<NodeId, RowInputs>,
    next_node: NodeId,
    ops: Vec<Op>,
    /// Per mounted node, what brings it up to date (update plans).
    subs: HashMap<NodeId, Rc<Subs>>,
    /// The `state` written since the last render: (instance, member).
    changed: HashSet<(InstanceId, u32)>,
    /// What the last full render showed: the screen, and whether a crash.
    shown: Option<(Option<InstanceId>, bool)>,
    /// The next render runs every view (after a reload).
    full: bool,
    /// The app's window, in points: `device.window()`.
    window: (f32, f32),
    /// `toast("Saved")`: its message, and when it goes.
    toast: Option<(String, f64)>,
    /// Views are being drawn (nested: a full render inside an update).
    drawing: u32,
    /// A view read the clock as it drew (`date.format(.relative)`,
    /// `Date.now()`): "5 min ago" goes stale as time passes.
    clock_shown: bool,
    /// When views that read the clock draw again: a minute after they
    /// last did, while the app is on screen.
    clock_tick: Option<f64>,
    /// The app went behind (`on background`): no clock ticks till it's back.
    behind: bool,
    /// After each update, render everything afresh too and panic if the
    /// two differ (tests: the update plans must miss nothing).
    pub check_plans: bool,
    /// The last crash, shown in place of the screen until the next event.
    pub crash: Option<Crash>,
    /// Lines for `twila drive logs`.
    pub log: Vec<String>,
    /// How many times a `derived` was computed (for tests and budgets).
    pub derived_runs: u64,
    /// Where `files.read` and `files.write` work; `None` keeps them in
    /// memory (tests, previews).
    pub files_dir: Option<std::path::PathBuf>,
    mem_files: BTreeMap<String, String>,
    theme: theme::Theme,
    /// The device is in dark mode (the host says).
    dark: bool,
    /// A release build: a crash shows "Something went wrong" and a way to
    /// try the screen again, not the message and trace.
    pub release: bool,
    /// Crash reports not yet taken by the host, newest last.
    pub crash_reports: Vec<String>,
    /// The last lines the app wrote with `log(...)`, oldest first.
    logs: std::collections::VecDeque<String>,
    /// Reports made this launch, to tell them apart.
    next_report: u64,
    /// The app's `on crash` is running: a crash in it isn't reported to it.
    delivering: bool,
    /// Reports an `on crash` is sending now (or gave up on this launch).
    sending: HashSet<u64>,
    /// Reports may wait for `on crash`: look at the end of the event.
    deliver: bool,
    /// `track(...)` names since launch, oldest first (`app.tracked()`).
    tracked: Vec<String>,
    /// `flags.set(...)`'s flags, read from storage when first asked.
    flags: Option<BTreeMap<String, bool>>,
    /// A crash view is showing, so a tap on it tries again.
    crash_shown: bool,
    // Games
    games: HashMap<InstanceId, GameState>,
    /// The game whose `on tick` is running (`input` is its input).
    ticking: Option<InstanceId>,
    tilt: (f64, f64),
    /// What `canvas(...)` gave, while a game's settings are read.
    canvas_args: Option<Vec<Value>>,
    /// A game's images and sounds (`Sprite("ship.png", ...)`).
    pub assets: Option<Rc<dyn twila_canvas::Assets>>,
    /// The host's native code (ADR-017); none in previews and tests.
    pub native: Option<Box<dyn Native>>,
    /// `async` native calls out, by id, with what their reply decodes into.
    native_waits: HashMap<u64, Option<twila_vm::mir::Shape>>,
    /// Native functions already warned about (nothing answers them).
    native_warned: HashSet<String>,
    /// Plays the phone's permissions and hand-offs where no phone does
    /// (ADR-025). A phone's host sets it to `None`; `twila test` on a
    /// phone puts it back for each `launch(...)`.
    pub stand_in: Option<standin::StandIn>,
    /// Sign-ins under way, and where they may go (ADR-033).
    pub auth: auth::AuthState,
    /// Browser and payment sheets out on the phone (ADR-043).
    pay: pay::PayState,
    /// Bluetooth calls out and the scan (ADR-056).
    ble: bluetooth::BleState,
    image_sizes: HashMap<String, Option<(f64, f64)>>,
    /// The phone is asked for location updates: something mounted has
    /// `on location` (ADR-032).
    watching_location: bool,
    /// The last place the phone gave: latitude, longitude, accuracy.
    last_location: Option<(f64, f64, f64)>,
    /// What has heard `last_location` already (a newly shown screen with
    /// `on location` hears it at once).
    location_heard: HashSet<InstanceId>,
    /// Handlers the phone woke the app for, running: `on
    /// backgroundRefresh` (ADR-034), `on region` (ADR-037).
    woken: Vec<push::Woken>,
    /// The regions the phone watches (ADR-037), read from storage when
    /// first needed.
    regions: Option<Vec<region::Watched>>,
    /// Views waiting to be drawn as pictures and shared (`Share.view`,
    /// ADR-044).
    snaps: Vec<snapshot::Snap>,
    /// The last place `on visit` heard (ADR-044), read from storage when
    /// first needed.
    last_visit: Option<String>,
    /// Light or dark as the phone is, and as the person picked for the
    /// app (`Appearance`, ADR-060); `dark` is what comes of the two.
    phone_dark: bool,
    mode: appearance::Mode,
    /// The colors changed: the next render starts over.
    look_changed: bool,
    /// Started in the background with no screen (`launch_in_background`):
    /// nothing is drawn.
    quiet: bool,
    /// What each widget shows, as the app last drew it (ADR-045).
    widgets: BTreeMap<String, widgets::Timeline>,
    /// The Live Activities showing, oldest first.
    activities: Vec<widgets::Activity>,
    next_activity: u32,
    /// `LiveActivity.start` calls the phone will answer: the activity.
    starting: HashMap<u64, String>,
    /// A widget's view is being drawn for the phone, not the screen.
    drawing_widget: bool,
}

impl Runtime {
    pub fn new(module: impl Into<Rc<Module>>, storage: Box<dyn Storage>) -> Runtime {
        Runtime::with_vm(Vm::new(module), storage)
    }

    /// A runtime on a given VM (a release build's, with native code).
    pub fn with_vm(vm: Vm, storage: Box<dyn Storage>) -> Runtime {
        Runtime::on(Rc::new(vm), storage)
    }

    fn on(vm: Rc<Vm>, storage: Box<dyn Storage>) -> Runtime {
        let theme = theme::Theme::new(&vm.module.program.theme);
        Runtime {
            theme,
            dark: false,
            vm,
            instances: HashMap::new(),
            next_instance: 0,
            shown_as: HashMap::new(),
            app: None,
            screens: Vec::new(),
            tabbed: HashSet::new(),
            fresh: HashSet::new(),
            parked: BTreeMap::new(),
            tab: 0,
            storage,
            secure: MemoryStorage::default(),
            secure_native: true,
            fake_biometrics: None,
            unsaved: HashSet::new(),
            tables: HashMap::new(),
            records_unsaved: false,
            changed_tables: HashSet::new(),
            hit_tables: HashSet::new(),
            mocks: Vec::new(),
            mock_used: Vec::new(),
            net: None,
            calls: HashMap::new(),
            refreshing: HashMap::new(),
            loading_more: HashSet::new(),
            offline: false,
            connected: true,
            streams: HashMap::new(),
            wires: HashMap::new(),
            queue: Vec::new(),
            replaying: None,
            replay_backoff: http::REPLAY_BACKOFF,
            skipped: 0.0,
            clock: None,
            acting: None,
            early: HashMap::new(),
            pool: None,
            workers: false,
            rewrites: Vec::new(),
            now: 0.0,
            ticked: None,
            late: 0.0,
            next_pending: 0,
            confirming: None,
            asking: None,
            leave_tab: false,
            waits: HashMap::new(),
            results: Vec::new(),
            timers: BTreeMap::new(),
            tasks: HashMap::new(),
            computing: HashSet::new(),
            dirty: true,
            queued: Vec::new(),
            animation: None,
            window: (390.0, 844.0),
            toast: None,
            drawing: 0,
            clock_shown: false,
            clock_tick: None,
            behind: false,
            mounted: None,
            handlers: HashMap::new(),
            virtual_lists: false,
            bound: HashMap::new(),
            drawn_from: HashMap::new(),
            next_node: 0,
            ops: Vec::new(),
            subs: HashMap::new(),
            changed: HashSet::new(),
            shown: None,
            full: true,
            check_plans: false,
            crash: None,
            log: Vec::new(),
            derived_runs: 0,
            files_dir: None,
            mem_files: BTreeMap::new(),
            release: false,
            crash_reports: Vec::new(),
            logs: std::collections::VecDeque::new(),
            next_report: 0,
            delivering: false,
            sending: HashSet::new(),
            deliver: true,
            tracked: Vec::new(),
            flags: None,
            crash_shown: false,
            games: HashMap::new(),
            ticking: None,
            tilt: (0.0, 0.0),
            canvas_args: None,
            assets: None,
            native: None,
            native_waits: HashMap::new(),
            native_warned: HashSet::new(),
            stand_in: Some(standin::StandIn::default()),
            auth: auth::AuthState::default(),
            pay: pay::PayState::default(),
            ble: bluetooth::BleState::default(),
            image_sizes: HashMap::new(),
            watching_location: false,
            last_location: None,
            location_heard: HashSet::new(),
            woken: Vec::new(),
            regions: None,
            snaps: Vec::new(),
            last_visit: None,
            phone_dark: false,
            mode: appearance::Mode::default(),
            look_changed: false,
            quiet: false,
            widgets: BTreeMap::new(),
            activities: Vec::new(),
            next_activity: 0,
            starting: HashMap::new(),
            drawing_widget: false,
        }
    }

    /// The crash view, made of plain views so every host shows it alike
    /// and a screen reader reads its buttons: what happened (in a dev
    /// build, the message and where), **Try again**, and **Go back** when
    /// there's a screen to go back to.
    fn crash_node(&mut self, c: &Crash) -> RNode {
        self.crash_shown = true;
        let text = |key: &str, value: String, style: &str| {
            let mut t = RNode::new("Text", format!("crash/{key}"));
            t.props.insert("value".into(), Prop::Str(value));
            t.props.insert("style".into(), Prop::Token(style.into()));
            t
        };
        let button = |label: &str, then: &str, style: &str| {
            let mut b = RNode::new("Button", format!("crash/{then}"));
            b.props.insert("label".into(), Prop::Str(label.into()));
            b.props.insert("style".into(), Prop::Token(style.into()));
            b.handlers.push(("tap", Value::Token(then.into())));
            b
        };
        let mut n = RNode::new("Column", "crash".into());
        for (k, v) in [("grow", 1.0), ("padding", 24.0), ("gap", 12.0)] {
            n.props.insert(k.into(), Prop::Num(v));
        }
        n.props.insert("align".into(), Prop::Token("center".into()));
        n.props
            .insert("justify".into(), Prop::Token("center".into()));
        n.children
            .push(text("title", "Something went wrong".into(), "headline"));
        n.children.push(if self.release {
            text(
                "detail",
                "This part of the app ran into a problem. Try again, or go back.".into(),
                "muted",
            )
        } else {
            let mut said = c.message.clone();
            if !c.trace.is_empty() {
                said = format!("{said}\n  in {}", c.trace.join("\n  in "));
            }
            text("detail", said, "caption")
        });
        n.children.push(button("Try again", "retry", "primary"));
        if self.screens.len() > 1 {
            n.children.push(button("Go back", "back", "plain"));
        }
        n
    }

    /// "Try again": the crashed screen starts over, from its arguments;
    /// the rest of the app (other screens, stored state) is as it was.
    pub fn retry(&mut self) {
        self.crash = None;
        if let Some(top) = self.screens.pop_if(|t| Some(*t) != self.app) {
            let (ui, params) = {
                let i = &self.instances[&top];
                (i.ui, i.params.clone())
            };
            let tabbed = self.tabbed.contains(&top);
            self.leave(top);
            let id = self.create(ui, params, None);
            self.screens.push(id);
            if tabbed {
                self.tabbed.insert(id);
            }
            self.appear(id);
        }
        self.dirty = true;
        self.end_event();
    }

    /// The app from the start, as if just installed, with `storage`: the
    /// same build and settings (mocks, network, rewrites, dark mode), new
    /// state, at `at` or the first screen. Node ids and request numbers
    /// carry on, so nothing left over from before is taken for new.
    /// (`twila test` on a device: each `launch(...)`, in `locale`.)
    pub fn restart(
        mut self,
        storage: Box<dyn Storage>,
        at: Option<Value>,
        locale: &str,
    ) -> Runtime {
        self.close_streams();
        self.vm.set_locale(locale);
        let mut new = Runtime::on(self.vm.clone(), storage);
        // A test's app starts with nothing kept, and leaves the phone's
        // keystore as it was. No Face ID either, as in a headless test,
        // until the test says (`app.biometrics(.pass)`).
        new.secure_native = false;
        new.fake_biometrics = Some((false, None));
        new.mocks = self.mocks;
        new.net = self.net;
        // A launch starts online: a test's `goOffline()` ends with its app.
        // The phone's own connection is as it was.
        new.connected = self.connected;
        new.window = self.window;
        new.dark = self.dark;
        new.phone_dark = self.phone_dark;
        if self.workers {
            new.start_workers();
        }
        new.rewrites = self.rewrites;
        new.now = self.now;
        new.ticked = self.ticked;
        new.late = self.late;
        new.next_pending = self.next_pending;
        new.next_node = self.next_node;
        new.log = self.log;
        new.virtual_lists = self.virtual_lists;
        new.check_plans = self.check_plans;
        new.release = self.release;
        new.assets = self.assets;
        new.native = self.native;
        // The phone stops following the old app's location.
        if self.watching_location
            && self.stand_in.is_none()
            && let Some(n) = new.native.as_mut()
        {
            n.call(0, "location", "watch", "{\"on\":false}");
        }
        // A test: the stand-in answers, not the phone, from the start. Its
        // sample files go in the app's folder, where the phone can show them.
        let samples = self
            .files_dir
            .map(|d| d.join("twila-samples"))
            .or_else(|| self.stand_in.and_then(|s| s.samples));
        let mut stand_in = standin::StandIn::default();
        stand_in.samples = samples;
        new.stand_in = Some(stand_in);
        // A sign-in the test didn't answer is cancelled, not opened.
        new.auth.browser = false;
        new.launch(at);
        new
    }

    /// The program this runs.
    pub fn program(&self) -> &twila_vm::mir::Program {
        &self.vm.module.program
    }

    /// A copy of what's in storage (for tests that restart the app).
    pub fn storage_snapshot(&mut self) -> MemoryStorage {
        self.save_records();
        let mut m = MemoryStorage(BTreeMap::new(), self.storage.copy_tables());
        let regions = [
            region::KEY,
            visits::KEY,
            visits::LAST,
            stops::KEY,
            stops::NOW,
            appearance::KEY,
        ]
        .map(str::to_string);
        for key in self
            .stored_keys()
            .into_iter()
            .chain(self.http_keys())
            .chain(regions)
        {
            if let Some(v) = self.storage.get(&key) {
                m.set(&key, v);
            }
        }
        m
    }

    /// Every key `stored state` can use.
    fn stored_keys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for u in &self.vm.module.program.uis {
            for m in &u.members {
                if let UiMember::State {
                    stored: true,
                    secure: false,
                    name,
                    ..
                } = m
                {
                    out.push(format!("{}.{name}", u.name));
                }
            }
        }
        out
    }

    pub fn module(&self) -> &Module {
        &self.vm.module
    }

    pub fn add_mock(&mut self, m: Mock) {
        self.mocks.push(m);
    }

    /// Run `background { }` blocks on these workers.
    pub fn set_pool(&mut self, pool: pool::Pool) {
        self.pool = Some(pool);
    }

    /// Run `background { }` on worker threads, as many as the device has
    /// spare cores (devices and previews; tests run it inline). They start
    /// with the first one: each reads the whole program, and an app may
    /// never need them.
    pub fn start_workers(&mut self) {
        self.workers = true;
    }

    fn need_workers(&mut self) {
        if self.workers && self.pool.is_none() {
            let bytes = std::sync::Arc::new(self.vm.module.to_bytes());
            self.pool = Some(pool::Pool::sized(bytes, self.vm.natives().to_vec()));
        }
    }

    /// Send requests no mock answers over the network.
    pub fn set_net(&mut self, net: Box<dyn Net>) {
        self.net = Some(net);
    }

    /// Start the app: its own view, or the screen its `start` names. With
    /// `at`, start at that screen instead (`launch(Checkout(cart: c))`).
    pub fn launch(&mut self, at: Option<Value>) {
        self.launch_appearance();
        // Writes a run before left waiting go when the phone is online.
        self.load_queue();
        self.replay();
        let vm = self.vm.clone();
        let program = &vm.module.program;
        let app_ui = program.app;
        if let Some(app) = app_ui {
            let id = self.create(app, Vec::new(), None);
            self.app = Some(id);
            self.appear(id);
        }
        let first = match at {
            Some(v) => Some(v),
            None => self.first_screen(),
        };
        if let Some(Value::Ui(r)) = first {
            let id = self.create(r.ui, r.args.clone(), None);
            self.screens.push(id);
            self.appear(id);
        } else if let Some(app) = self.app {
            // The app's own `view` is the first screen: what `go` stacks
            // on, and what `back` comes back to.
            self.screens.push(app);
        }
        self.ask_phone();
        self.launch_regions();
        self.launch_visits();
        self.launch_stops();
        self.end_event();
    }

    /// The screen an app starts on: its `start`, or with no `app`, the
    /// first `screen`. None for an app that is its own view.
    fn first_screen(&mut self) -> Option<Value> {
        let vm = self.vm.clone();
        let program = &vm.module.program;
        match program.app.and_then(|a| program.ui(a).start) {
            Some(start) => {
                let app = Value::Instance(self.app?);
                self.guard(|rt| rt.vm.clone().call_fn(start, vec![app], rt))
            }
            None if program.app.is_none() => program
                .uis
                .iter()
                .position(|u| matches!(u.kind, UiKind::Screen | UiKind::Game))
                .map(|i| {
                    Value::Ui(Rc::new(UiRef {
                        ui: UiId(i as u32),
                        args: Vec::new(),
                        props: Vec::new(),
                    }))
                }),
            None => None,
        }
    }

    fn create(&mut self, ui: UiId, params: Vec<Value>, screen: Option<InstanceId>) -> InstanceId {
        let id = InstanceId(self.next_instance);
        self.next_instance += 1;
        self.create_as(id, ui, params, screen)
    }

    /// [`Self::create`] under a given id: a reload keeps each screen's id,
    /// since its node's key holds it (see [`Self::reload`]).
    fn create_as(
        &mut self,
        id: InstanceId,
        ui: UiId,
        mut params: Vec<Value>,
        screen: Option<InstanceId>,
    ) -> InstanceId {
        let def = self.vm.module.program.ui(ui);
        params.resize(def.params.len(), Value::None);
        let slots = def
            .members
            .iter()
            .map(|m| match m {
                UiMember::State { .. } | UiMember::Let { .. } => Slot::Fresh,
                UiMember::Derived { .. } => Slot::Derived(None),
                _ => Slot::None,
            })
            .collect();
        self.instances.insert(
            id,
            Instance {
                ui,
                params,
                slots,
                screen: screen.unwrap_or(id),
                components: HashMap::new(),
                watched: Vec::new(),
            },
        );
        id
    }

    fn appear(&mut self, id: InstanceId) {
        let ui = self.instances[&id].ui;
        if let Some(h) = self.vm.module.program.ui(ui).handler("appear") {
            self.queued.push((id, h, Vec::new()));
        }
    }

    /// Run `f`, turning a crash into the crash screen.
    fn guard(&mut self, f: impl FnOnce(&mut Runtime) -> twila_vm::Result<Value>) -> Option<Value> {
        match f(self) {
            Ok(v) => Some(v),
            Err(c) => {
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                self.crash = Some(c);
                self.dirty = true;
                None
            }
        }
    }

    /// A task went on after its own screen closed (`back`, then more): it
    /// ends there, as one waiting would have.
    fn ended(&self, c: &Crash, screen: InstanceId) -> bool {
        c.message == GONE && !self.instances.contains_key(&screen)
    }

    /// Run a handler (a function value with its arguments) as a task of
    /// the showing screen.
    /// The task's id while it waits.
    fn run_handler(&mut self, f: Value, args: Vec<Value>) -> Option<u64> {
        let vm = self.vm.clone();
        let screen = self.screens.last().copied().or(self.app);
        match vm.start(&f, args, self) {
            Ok(Outcome::Done(_)) => None,
            Ok(Outcome::Waiting(fiber, id)) => {
                let screen = screen?;
                {
                    self.tasks.insert(
                        id,
                        Task {
                            fiber,
                            screen,
                            refresh: None,
                            then: None,
                            crash: None,
                            watch: None,
                        },
                    );
                }
                Some(id)
            }
            Err(c) if screen.is_some_and(|s| self.ended(&c, s)) => None,
            Err(c) => {
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                self.crash = Some(c);
                self.dirty = true;
                None
            }
        }
    }

    fn run_queued(&mut self) {
        let mut rounds = 0;
        while !self.queued.is_empty() && rounds < 100 {
            rounds += 1;
            for (inst, f, args) in std::mem::take(&mut self.queued) {
                if !self.instances.contains_key(&inst) {
                    continue;
                }
                let mut all = vec![Value::Instance(inst)];
                all.extend(args);
                let vm = self.vm.clone();
                let screen = self.instances[&inst].screen;
                let before = self.acting.replace(screen);
                let started = vm.start_fn(f, all, self);
                self.acting = before;
                match started {
                    Ok(Outcome::Done(_)) => {}
                    Ok(Outcome::Waiting(fiber, id)) => {
                        self.tasks.insert(
                            id,
                            Task {
                                fiber,
                                screen,
                                refresh: None,
                                then: None,
                                crash: None,
                                watch: None,
                            },
                        );
                    }
                    Err(c) if self.ended(&c, screen) => {}
                    Err(c) => {
                        self.log.push(format!("crash: {c}"));
                        self.report(&c);
                        self.crash = Some(c);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    /// The end of an event: run what's queued, save stored state, and if
    /// anything changed, render. Views that drawing brings in queue their
    /// `on appear`: those run now too, not at whatever event comes next.
    fn end_event(&mut self) {
        let mut rounds = 0;
        loop {
            self.settle();
            // A component's parameters change as it's drawn, so look after.
            let changed = self.check_watches();
            rounds += 1;
            if (!changed && self.queued.is_empty() && self.results.is_empty()) || rounds >= 10 {
                if changed {
                    self.settle();
                }
                break;
            }
        }
    }

    /// `on change(...)` (ADR-048): read what each watches, and run the
    /// handlers whose values differ from last time. A run of the same
    /// handler that's still waiting is cancelled first, so a handler that
    /// starts with `await time.sleep(0.3)` only goes on once the values
    /// stop changing. True when one ran.
    fn check_watches(&mut self) -> bool {
        let program = &self.vm.module.program;
        let mut ids: Vec<InstanceId> = self
            .instances
            .iter()
            .filter(|(_, i)| !program.ui(i.ui).watches.is_empty())
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            return false;
        }
        ids.sort_by_key(|id| id.0);
        let vm = self.vm.clone();
        let mut ran = false;
        for id in ids {
            // Its `on appear` hasn't run yet: start watching after it.
            if self.queued.iter().any(|q| q.0 == id) {
                continue;
            }
            let Some(ui) = self.instances.get(&id).map(|i| i.ui) else {
                continue;
            };
            let watches = vm.module.program.ui(ui).watches.clone();
            for (k, w) in watches.iter().enumerate() {
                let mut now = Vec::with_capacity(w.values.len());
                for f in &w.values {
                    let read = self.guard(|rt| vm.call_fn(*f, vec![Value::Instance(id)], rt));
                    let Some(v) = read else { return ran };
                    now.push(vm.deref(v, self).unwrap_or(Value::None));
                }
                let Some(inst) = self.instances.get_mut(&id) else {
                    break;
                };
                inst.watched.resize(watches.len(), None);
                let before = inst.watched[k].replace(now.clone());
                if before.is_none() || before.as_ref() == Some(&now) {
                    continue;
                }
                // The newest change wins: the last run stops where it waits.
                let had = self.tasks.len();
                self.tasks.retain(|_, t| t.watch != Some((id, k)));
                if self.tasks.len() != had {
                    self.drop_calls();
                }
                ran = true;
                let screen = self.instances[&id].screen;
                let before = self.acting.replace(screen);
                let started = vm.start_fn(w.handler, vec![Value::Instance(id)], self);
                self.acting = before;
                match started {
                    Ok(Outcome::Done(_)) => {}
                    Ok(Outcome::Waiting(fiber, t)) => {
                        self.tasks.insert(
                            t,
                            Task {
                                fiber,
                                screen,
                                refresh: None,
                                then: None,
                                crash: None,
                                watch: Some((id, k)),
                            },
                        );
                    }
                    Err(c) => {
                        self.log.push(format!("crash: {c}"));
                        self.report(&c);
                        self.crash = Some(c);
                        self.dirty = true;
                        return ran;
                    }
                }
            }
        }
        ran
    }

    fn settle(&mut self) {
        // Screens that closed hand their results to whoever waits on them;
        // that can open or close more.
        let mut rounds = 0;
        while !self.results.is_empty() && rounds < 100 {
            rounds += 1;
            for (id, v) in std::mem::take(&mut self.results) {
                self.complete(id, v);
            }
        }
        self.run_queued();
        if std::mem::take(&mut self.deliver) {
            self.deliver_crashes();
        }
        let mut saved = false;
        for (inst, k) in std::mem::take(&mut self.unsaved) {
            if let Some((key, secure)) = self.stored_key(inst, k)
                && let Some(Slot::Value(v)) =
                    self.instances.get(&inst).map(|i| &i.slots[k as usize])
            {
                let text = persist::encode(&self.vm.module.program, v);
                if secure {
                    self.secure_set(&key, Some(text));
                } else {
                    self.storage.set(&key, text);
                    saved = true;
                }
            }
        }
        self.save_records();
        if saved || std::mem::take(&mut self.records_unsaved) {
            self.storage.commit();
        }
        if self.dirty && !self.quiet {
            self.dirty = false;
            let showing = (self.screen(), self.crash.is_some());
            if std::mem::take(&mut self.look_changed) && self.mounted.is_some() {
                // Other colors (`Appearance`): the host starts over.
                crate::invalidate(&mut self.instances);
                self.full = true;
                self.ops.clear();
                self.remount();
            } else if self.full
                || self.mounted.is_none()
                || self.shown != Some(showing)
                || self.sharing_views()
            {
                self.render();
            } else {
                self.update();
            }
            // Code set `Tabs(selection:)`: each tab's stack goes with it.
            if self.follow_tab() {
                self.render();
                self.dirty = false;
            }
            self.fresh.clear();
            if self.check_plans {
                self.check();
            }
            self.send_snapshots();
        }
        self.plan_clock();
        self.follow_bluetooth();
        if self.follow_location() | self.follow_regions() {
            self.end_event();
        }
    }

    /// Where state `k` is kept, and whether it's `secure`.
    fn stored_key(&self, inst: InstanceId, k: u32) -> Option<(String, bool)> {
        let i = self.instances.get(&inst)?;
        let def = self.vm.module.program.ui(i.ui);
        match &def.members[k as usize] {
            UiMember::State {
                stored: true,
                secure,
                name,
                ..
            } => Some((format!("{}.{name}", def.name), *secure)),
            _ => None,
        }
    }

    /// Every `secure stored state` key.
    fn secure_keys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for u in &self.vm.module.program.uis {
            for m in &u.members {
                if let UiMember::State {
                    secure: true, name, ..
                } = m
                {
                    out.push(format!("{}.{name}", u.name));
                }
            }
        }
        out
    }

    /// Call the host's keystore (`secure.get` / `set`), if it answers now.
    fn keystore(&mut self, name: &str, args: String) -> Option<String> {
        if !self.secure_native {
            return None;
        }
        self.next_pending += 1;
        let id = self.next_pending;
        match self.native.as_mut()?.call(id, "secure", name, &args) {
            native::Answer::Now(reply) => Some(reply),
            native::Answer::Later => {
                self.log
                    .push("warning: the keystore must answer at once; kept in memory".into());
                None
            }
            native::Answer::Missing => None,
        }
    }

    /// A `secure stored state` value as saved, from the host's keystore
    /// (Keychain, Keystore) or, without one, from memory.
    fn secure_get(&mut self, key: &str) -> Option<String> {
        let args = format!("{{\"key\":{}}}", twila_vm::json::quote(key));
        match self.keystore("get", args) {
            Some(reply) => match twila_vm::json::parse(&reply)? {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            },
            None => self.secure.get(key),
        }
    }

    /// Save (or with `None`, remove) a `secure stored state` value. Never
    /// logged: it's a secret.
    fn secure_set(&mut self, key: &str, text: Option<String>) {
        // `none` is removed rather than kept.
        let text = text.filter(|t| t != "null");
        let value = match &text {
            Some(t) => twila_vm::json::quote(t),
            None => "null".into(),
        };
        let args = format!(
            "{{\"key\":{},\"value\":{value}}}",
            twila_vm::json::quote(key)
        );
        if let Some(reply) = self.keystore("set", args) {
            if reply != "true" {
                self.log.push(format!(
                    "warning: the keystore couldn't save `{key}`: {reply}"
                ));
            }
            return;
        }
        match text {
            Some(t) => self.secure.set(key, t),
            None => {
                self.secure.0.remove(key);
            }
        }
    }

    // ------------------------------------------------------------ hot reload

    /// Swap in a new build of the program, keeping what the user sees: the
    /// app's and each screen's `state` stay when they keep their name and
    /// type, the navigation stack is rebuilt by screen name, and the host
    /// gets only the ops for what the new code draws differently.
    pub fn reload(mut self, module: Module) -> Runtime {
        // Screens start over with their state: what they opened opens again.
        self.close_streams();
        let old = &self.vm.module.program;
        // Values move between builds as tagged JSON, so types are matched
        // by name, not by their (changed) numbers.
        let states = |rt: &Runtime, inst: InstanceId| -> Vec<Saved> {
            let Some(i) = rt.instances.get(&inst) else {
                return Vec::new();
            };
            old.ui(i.ui)
                .members
                .iter()
                .zip(&i.slots)
                .filter_map(|(m, s)| match (m, s) {
                    // A socket or client isn't data: it starts again from
                    // its declaration (its socket closed with the old build).
                    (UiMember::State { .. }, Slot::Value(Value::Object(_))) => None,
                    (UiMember::State { name, ty, .. }, Slot::Value(v)) => {
                        Some((name.clone(), ty.clone(), persist::encode(old, v)))
                    }
                    _ => None,
                })
                .collect()
        };
        let app_state = self.app.map(|a| states(&self, a)).unwrap_or_default();
        let app_id = self.app;
        let saved = |ids: &[InstanceId]| -> Vec<SavedScreen> {
            ids.iter()
                .filter_map(|s| {
                    let i = self.instances.get(s)?;
                    Some((
                        *s,
                        old.ui(i.ui).name.clone(),
                        i.params.iter().map(|p| persist::encode(old, p)).collect(),
                        states(&self, *s),
                    ))
                })
                .collect()
        };
        let screens = saved(&self.screens);
        // Each tab's stack too (`Tabs(stacks: true)`).
        let parked: Vec<(usize, Vec<SavedScreen>)> = self
            .parked
            .iter()
            .map(|(t, ids)| (*t, saved(ids)))
            .collect();
        let (tabbed, tab) = (self.tabbed.clone(), self.tab);

        let mut new = Runtime::new(module, self.storage);
        new.secure = self.secure;
        new.secure_native = self.secure_native;
        new.fake_biometrics = self.fake_biometrics;
        new.vm.set_locale(&self.vm.locale().code);
        new.mocks = self.mocks;
        new.net = self.net;
        new.offline = self.offline;
        new.connected = self.connected;
        new.queue = self.queue;
        new.skipped = self.skipped;
        new.clock = self.clock;
        new.files_dir = self.files_dir;
        new.window = self.window;
        new.dark = self.dark;
        new.phone_dark = self.phone_dark;
        new.mem_files = self.mem_files;
        // Workers run the old code: new ones for the new build.
        if self.workers {
            new.start_workers();
        }
        new.rewrites = self.rewrites;
        new.now = self.now;
        new.ticked = self.ticked;
        new.late = self.late;
        new.log = self.log;
        new.log.push("reloaded".into());
        new.next_node = self.next_node;
        // New instances get new ids; the app and screens keep theirs (below).
        new.next_instance = self.next_instance;
        new.mounted = self.mounted;
        new.virtual_lists = self.virtual_lists;
        new.bound = self.bound;
        new.check_plans = self.check_plans;
        new.assets = self.assets.clone();
        new.native = self.native;
        new.stand_in = self.stand_in;
        // The phone keeps following; screens with `on location` hear the
        // last place again.
        new.watching_location = self.watching_location;
        new.last_location = self.last_location;
        new.auth = self.auth.carried();
        new.read_appearance();
        let vm = new.vm.clone();
        let program = &vm.module.program;
        let restore = |rt: &mut Runtime, inst: InstanceId, saved: &[Saved]| {
            let ui = rt.instances[&inst].ui;
            for (k, m) in program.ui(ui).members.iter().enumerate() {
                if let UiMember::State { name, ty, .. } = m
                    && let Some((_, old_ty, text)) = saved.iter().find(|s| s.0 == *name)
                    && old_ty == ty
                    && let Some(v) = persist::decode(program, text)
                    && let Some(i) = rt.instances.get_mut(&inst)
                {
                    i.slots[k] = Slot::Value(v);
                }
            }
        };
        if let Some(app) = program.app {
            let id = match app_id {
                Some(old_id) => new.create_as(old_id, app, Vec::new(), None),
                None => new.create(app, Vec::new(), None),
            };
            new.app = Some(id);
            restore(&mut new, id, &app_state);
        }
        // Each screen keeps its id, so its node keeps its key and the host
        // keeps what it holds there: a tab bar's chosen tab, a scroll spot.
        // A stack stops at the first screen that changed too much.
        let carry = |new: &mut Runtime, stack: &[SavedScreen]| -> Vec<InstanceId> {
            let mut out = Vec::new();
            for (old_id, name, params, saved) in stack {
                let Some(ui) = program.ui_named(name) else {
                    break;
                };
                if program.ui(ui).params.len() != params.len() {
                    break;
                }
                let Some(args) = params
                    .iter()
                    .map(|p| persist::decode(program, p))
                    .collect::<Option<Vec<Value>>>()
                else {
                    break;
                };
                let id = new.create_as(*old_id, ui, args, None);
                out.push(id);
                restore(new, id, saved);
            }
            out
        };
        new.screens = carry(&mut new, &screens);
        if !new.screens.is_empty() {
            for (t, stack) in &parked {
                let ids = carry(&mut new, stack);
                if !ids.is_empty() {
                    new.parked.insert(*t, ids);
                }
            }
            new.tabbed = tabbed;
            new.tab = tab;
        }
        if new.screens.is_empty() {
            // No screen carried over (the screens changed too much, or the
            // old app was its own view): start where the app starts.
            if let Some(Value::Ui(r)) = new.first_screen() {
                let id = new.create(r.ui, r.args.clone(), None);
                new.screens.push(id);
                new.appear(id);
            }
        }
        new.dirty = true;
        new.full = true;
        new.end_event();
        new
    }

    // ------------------------------------------------------------ events

    /// Tap a node: its `tap` handler runs.
    pub fn tap(&mut self, node: NodeId) -> Result<(), String> {
        // A `RichText`'s video card: it opens its address (ADR-040).
        if let Some(Value::Token(t)) = self.handler(node, "tap")
            && &*t == "link"
        {
            let url = self
                .handler(node, "url")
                .and_then(|u| u.as_str().map(str::to_string))
                .unwrap_or_default();
            return self.open_link(node, &url);
        }
        // The crash view's buttons.
        if let Some(Value::Token(t)) = self.handler(node, "tap")
            && (&*t == "retry" || &*t == "back")
        {
            if &*t == "retry" {
                self.retry();
                return Ok(());
            }
            self.crash = None;
            self.full = true;
            self.dirty = true;
            if let Err(c) = self.nav(Nav::Back, Vec::new()) {
                self.report(&c);
                self.crash = Some(c);
            }
            self.end_event();
            return Ok(());
        }
        // `await confirm(...)`: the answer goes to the task that asked.
        if let Some(Value::Token(t)) = self.handler(node, "tap")
            && matches!(&*t, "yes" | "no")
        {
            if let Some((id, _)) = self.asking.take() {
                self.results.push((id, Value::Bool(&*t == "yes")));
            }
            self.crash = None;
            self.full = true;
            self.dirty = true;
            self.end_event();
            return Ok(());
        }
        // The leave guard's buttons: go back after all, or stay.
        if let Some(Value::Token(t)) = self.handler(node, "tap") {
            let leave = &*t == "leave";
            self.confirming = None;
            let whole_tab = std::mem::take(&mut self.leave_tab);
            self.full = true;
            self.dirty = true;
            if leave && whole_tab {
                self.crash = None;
                self.pop_tab(false);
            } else if leave {
                self.crash = None;
                if let Err(c) = self.nav(Nav::Back, Vec::new()) {
                    self.report(&c);
                    self.crash = Some(c);
                }
            }
            self.end_event();
            return Ok(());
        }
        let Some(f) = self.handler(node, "tap") else {
            if self.release && self.crash_shown {
                self.retry();
                return Ok(());
            }
            return Err(format!("node {node} can't be tapped"));
        };
        self.crash = None;
        self.run_handler(f, Vec::new());
        self.end_event();
        Ok(())
    }

    /// A `Link` view was tapped: the phone opens it. Where the runtime
    /// stands in for the phone, it's noted with the app's other hand-offs.
    pub fn link_tapped(&mut self, url: &str) {
        self.log.push(format!("link {url}"));
        if let Some(s) = self.stand_in.as_mut() {
            s.handed_off.push(standin::HandOff::Opened(url.to_string()));
        }
    }

    /// A link in a `RichText` was tapped (ADR-040): its `open:` runs with
    /// it, or without one the phone opens it, as `Link.open(url)` would.
    pub fn open_link(&mut self, node: NodeId, url: &str) -> Result<(), String> {
        let open = self
            .handler(node, "link")
            .ok_or_else(|| format!("node {node} has no links"))?;
        self.crash = None;
        self.log.push(format!("link {url}"));
        if is_fn(&open) {
            self.run_handler(open, vec![link(url)]);
        } else {
            let vm = self.vm.clone();
            match vm.module.program.native("link", "open").cloned() {
                Some(def) => {
                    if let Err(c) = self.native_call(&vm, &def, &[Value::str(url)]) {
                        self.log.push(format!("link: {c}"));
                    }
                }
                None => self.link_tapped(url),
            }
        }
        self.end_event();
        Ok(())
    }

    /// What the app handed to the phone so far (tests: `app.handedOff()`).
    pub fn handed_off(&self) -> Vec<String> {
        self.stand_in
            .as_ref()
            .map(|s| s.handed_off.iter().map(|h| h.to_string()).collect())
            .unwrap_or_default()
    }

    /// [`Runtime::handed_off`] as the driver sends it: a line each, with
    /// `\` and line breaks escaped, so shared text of several lines stays
    /// one entry. [`handed_off_from_lines`] reads it back.
    pub fn handed_off_lines(&self) -> String {
        self.handed_off()
            .iter()
            .map(|s| format!("{}\n", s.replace('\\', "\\\\").replace('\n', "\\n")))
            .collect()
    }

    /// A test sets where the person stands on a permission, as if they
    /// changed it in Settings and came back: the app's `on resume` runs.
    pub fn set_permission(&mut self, kind: &str, status: &str) -> Result<(), String> {
        self.stand_in
            .get_or_insert_with(Default::default)
            .set_permission(kind, status)?;
        self.lifecycle("resume");
        Ok(())
    }

    /// A gesture on a component: its `on doubleTap`, `on drag(d)`... runs.
    pub fn gesture(&mut self, node: NodeId, g: Gesture) -> Result<(), String> {
        let Some(f) = self.handler(node, g.event()) else {
            return Err(format!("node {node} doesn't handle `on {}`", g.event()));
        };
        self.crash = None;
        self.run_handler(f, g.arg().into_iter().collect());
        self.end_event();
        Ok(())
    }

    /// The user changed a control's value (typed, toggled, picked).
    pub fn change(&mut self, node: NodeId, value: Prop) -> Result<(), String> {
        let b = self
            .handler(node, "change")
            .ok_or_else(|| format!("node {node} can't be changed"))?;
        // `TextField(mask: "### ### ####")`: the text as the mask shapes it.
        // The field shows what was typed: when that differs, the next render
        // sends the shaped text back.
        let typed = value.clone();
        let value = match (
            &value,
            self.mounted_mut(node)
                .and_then(|m| m.props.get("mask").cloned()),
        ) {
            (Prop::Str(s), Some(Prop::Str(mask))) => Prop::Str(masked(&mask, s)),
            _ => value,
        };
        if typed != value {
            self.full = true;
            self.dirty = true;
        }
        let value_shown = typed;
        // The control shows the new value already: no need to send it back.
        // A chart hears its pick back, so a test's or a driver's pick shows.
        let names = self.bound_props(node);
        if let Some(m) = self.mounted_mut(node)
            && m.kind != "Chart"
        {
            for n in names {
                m.props.insert(n, value_shown.clone());
            }
        }
        let mut v = match value {
            Prop::Str(s) => Value::str(&s),
            Prop::Num(n) => Value::Float(n),
            Prop::Bool(b) => Value::Bool(b),
            Prop::Color(c) => Value::Color(c.into()),
            Prop::Token(t) => Value::Token(t.into()),
            Prop::Point(x, y) => Value::Point(x, y),
        };
        // A picker answers with an index; a date picker with seconds.
        if let (Some(Value::List(options)), Value::Str(s)) = (self.handler(node, "options"), &v) {
            let locale = self.vm.locale();
            let i = options
                .iter()
                .position(|o| {
                    let t = self.vm.show(o);
                    t == **s || locale.translate(&t) == Some(&**s)
                })
                .ok_or_else(|| format!("there's no option \"{s}\""))?;
            v = Value::Float(i as f64);
        }
        if let (Some(Value::List(options)), Value::Float(i)) = (self.handler(node, "options"), &v) {
            v = options
                .get(*i as usize)
                .cloned()
                .ok_or_else(|| format!("option {i} isn't there"))?;
        }
        // A test's `enter("1100", into: "Daily limit")` on a whole-number
        // control (a `Stepper`): the text as the number.
        if let (Some(Value::Token(t)), Value::Str(s)) = (self.handler(node, "as"), &v)
            && &*t == "int"
        {
            let x: f64 = s
                .trim()
                .parse()
                .map_err(|_| format!("\"{s}\" isn't a whole number"))?;
            v = Value::Float(x);
        }
        if let (Some(Value::Token(t)), Value::Float(x)) = (self.handler(node, "as"), &v) {
            match &*t {
                "date" => v = Value::Date(*x),
                "int" => v = Value::Int(x.round() as i64),
                // A chart's pick: an index, or below 0 for none.
                "index" if *x < 0.0 => v = Value::None,
                "index" => v = Value::Int(x.round() as i64),
                _ => {}
            }
        }
        self.crash = None;
        let vm = self.vm.clone();
        if let Err(c) = vm.set_binding(&b, v, self) {
            self.report(&c);
            self.crash = Some(c);
            self.dirty = true;
        }
        self.end_event();
        Ok(())
    }

    /// A driver scrolls `list` to item `row`: its `at:` says so, and the
    /// host scrolls there (a person's own scrolling comes as a `change`).
    pub fn scroll_to(&mut self, list: NodeId, row: i64) -> Result<(), String> {
        let b = self
            .handler(list, "change")
            .ok_or_else(|| format!("the list {list} has no `at:`"))?;
        self.crash = None;
        let vm = self.vm.clone();
        if let Err(c) = vm.set_binding(&b, Value::Int(row), self) {
            self.report(&c);
            self.crash = Some(c);
            self.dirty = true;
        }
        self.end_event();
        Ok(())
    }

    /// The properties of node `id` bound to a place (`text: $draft`): a
    /// change from the host shows there already.
    pub fn bound_props(&self, id: NodeId) -> Vec<String> {
        self.subs
            .get(&id)
            .map(|s| s.binds.iter().map(|b| b.0.clone()).collect())
            .unwrap_or_default()
    }

    /// How many screens are on the navigation stack.
    pub fn depth(&self) -> usize {
        self.screens.len()
    }

    /// A link opened the app (`ridge://card/9967`): run the app's
    /// `on open(link)`.
    pub fn open(&mut self, url: &str) -> Result<(), String> {
        let app = self.app.ok_or("the app hasn't started")?;
        let ui = self.instances[&app].ui;
        let Some(h) = self.vm.module.program.ui(ui).handler("open") else {
            return Err("the app has no `on open(link)` to open a link with".into());
        };
        self.crash = None;
        self.queued.push((app, h, vec![link(url)]));
        self.end_event();
        Ok(())
    }

    /// The app came back to the front (`"resume"`: from Settings, another
    /// app, the lock screen) or went behind (`"background"`): the app's and
    /// the top screen's `on resume` or `on background`.
    pub fn lifecycle(&mut self, event: &str) {
        match event {
            "background" => {
                self.behind = true;
                self.clock_tick = None;
            }
            // Back on screen: "5 min ago" may be an hour old by now.
            "resume" if self.behind => {
                self.behind = false;
                self.clock_due();
            }
            _ => {}
        }
        let ids: Vec<InstanceId> = self
            .app
            .into_iter()
            .chain(self.screens.last().copied())
            .collect();
        for id in ids {
            let ui = self.instances[&id].ui;
            if let Some(h) = self.vm.module.program.ui(ui).handler(event) {
                self.queued.push((id, h, Vec::new()));
            }
        }
        self.crash = None;
        self.end_event();
    }

    /// The platform's back gesture or button.
    pub fn back(&mut self) {
        self.crash = None;
        // `Screen(confirmLeave:)`: ask first. A `back` in code doesn't.
        if self.screens.len() > 1
            && self.confirming.is_none()
            && let Some(text) = self.leave_guard()
        {
            self.confirming = Some(text);
            self.leave_tab = false;
            // The dialog is a child of the app: draw it all again.
            self.full = true;
            self.dirty = true;
            self.end_event();
            return;
        }
        self.confirming = None;
        self.leave_tab = false;
        if let Err(c) = self.nav(Nav::Back, Vec::new()) {
            self.report(&c);
            self.crash = Some(c);
        }
        self.end_event();
    }

    /// The node's handler for `event`, if it has one.
    pub fn handler(&self, node: NodeId, event: &str) -> Option<Value> {
        self.handlers
            .get(&node)?
            .iter()
            .find(|h| h.0 == event)
            .map(|h| h.1.clone())
    }

    /// Let `seconds` of virtual time pass: finished requests and sleeps
    /// resume their tasks.
    pub fn advance(&mut self, seconds: f64) {
        let events = self.net.as_mut().map(|n| n.poll()).unwrap_or_default();
        for (id, e) in events {
            match e {
                NetEvent::Progress(f) => self.progressed(id, f),
                NetEvent::Done(r) => self.answered(id, r),
            }
        }
        let finished = self.pool.as_ref().map(|p| p.poll()).unwrap_or_default();
        for (id, r) in finished {
            let program = &self.vm.module.program;
            let v = r.and_then(|text| {
                persist::decode(program, &text)
                    .ok_or_else(|| "the result didn't survive the trip".into())
            });
            match v {
                Ok(v) => self.complete(id, v),
                Err(e) => self.fail_task(id, Crash::new(format!("in background: {e}"))),
            }
        }
        let until = self.now + seconds.max(0.0);
        loop {
            let next = self
                .timers
                .iter()
                .filter(|(_, (at, _))| *at <= until)
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .map(|(id, (at, _))| (*id, *at));
            let Some((id, at)) = next else { break };
            self.now = self.now.max(at);
            let (_, timer) = self.timers.remove(&id).expect("listed above");
            let result = match timer {
                Timer::Sleep => Value::Unit,
                Timer::Http(r) => {
                    self.answered(id, r);
                    continue;
                }
                Timer::Saved(r) => {
                    self.saved(id, r);
                    continue;
                }
                Timer::Retry => {
                    self.try_call(id);
                    continue;
                }
                Timer::Progress(call, f) => {
                    self.progressed(call, f);
                    continue;
                }
                Timer::Native(Ok(v)) => v,
                Timer::Native(Err(e)) => {
                    self.fail_task(id, Crash::new(e));
                    continue;
                }
                Timer::Ready(v) => v,
                Timer::Stale(v, fresh) => {
                    self.stale(id, v, fresh);
                    continue;
                }
                Timer::Stream(wire, step) => {
                    self.stream_step(wire, step);
                    continue;
                }
                Timer::Replay => {
                    self.replay();
                    continue;
                }
            };
            self.complete(id, result);
        }
        self.now = until;
        if self.toast.as_ref().is_some_and(|t| t.1 <= self.now) {
            self.toast = None;
            self.full = true;
            self.dirty = true;
        }
        if self.clock_tick.is_some_and(|at| at <= self.now) {
            self.clock_tick = None;
            self.clock_due();
        }
        self.end_event();
    }

    /// Views that read the clock draw again, and `derived` values work
    /// again, for the time it is now.
    fn clock_due(&mut self) {
        if self.clock_shown {
            invalidate(&mut self.instances);
            self.full = true;
            self.dirty = true;
        }
    }

    /// Once a minute while views on screen read the clock, they draw
    /// again; nothing ticks when none do, or while the app is behind.
    fn plan_clock(&mut self) {
        if !self.clock_shown || self.behind || self.mounted.is_none() {
            self.clock_tick = None;
        } else if self.clock_tick.is_none() {
            self.clock_tick = Some(self.clock() + CLOCK_TICK);
        }
    }

    /// The work the program has done so far: its functions entered, as
    /// bytecode or native code. Animations, transitions and Lottie play on
    /// the platform, so this stays still while they run (docs/06 §2).
    pub fn work(&self) -> u64 {
        self.vm.work()
    }

    /// A test moved the clock on by `seconds` (`app.wait(30)`): sleeps,
    /// retries and reconnects due by then run, cached answers age, and
    /// `date.now()` moves with it.
    pub fn pass_time(&mut self, seconds: f64) {
        self.skip(seconds);
        // The time since the last tick goes by first, and only once: left in
        // `late`, each sleep of a countdown would take that much longer.
        let (now, late) = (self.now, std::mem::take(&mut self.late));
        self.advance(late + seconds.max(0.0));
        (self.now, self.late) = (now + seconds.max(0.0), late);
    }

    /// `date.now()` and cached answers' ages count `seconds` more; the
    /// caller lets them pass on the clock (a headless host's `pass`).
    pub fn skip(&mut self, seconds: f64) {
        self.skipped += seconds.max(0.0);
    }

    /// Work the app started is still out (a request, a sleep), not counting
    /// sockets that stay open: what a run waits for before it shows the
    /// screen.
    pub fn settling(&self) -> bool {
        self.toast.is_some()
            || self.tasks.keys().any(|id| !self.waits_on_screen(*id))
            || self.background_calls()
    }

    /// Something is still waiting (a request, a sleep, a socket's next
    /// try), so the host must keep time.
    /// A task waiting on a screen to close isn't: the person decides when.
    pub fn busy(&self) -> bool {
        self.toast.is_some()
            || self.clock_tick.is_some()
            || self.tasks.keys().any(|id| !self.waits_on_screen(*id))
            || self.background_calls()
            || self.streams_waiting()
            || self.timers.values().any(|t| matches!(t.1, Timer::Replay))
    }

    fn waits_on_screen(&self, id: u64) -> bool {
        self.waits.values().any(|w| *w == id) || self.asking.as_ref().is_some_and(|a| a.0 == id)
    }

    /// The time a timer set now counts from.
    fn clock(&self) -> f64 {
        self.now + self.late
    }

    /// The host's clock moved on: `advance`, called by a phone's host.
    pub fn host_tick(&mut self, seconds: f64) {
        self.late = 0.0;
        self.ticked = Some(std::time::Instant::now());
        self.advance(seconds);
    }

    /// Finish what's due by now, as the next tick would: a driven tap's
    /// `await` that a test's stand-in answered at once. The clock stays with
    /// the ticks, which count this time themselves.
    pub fn finish_due(&mut self) {
        let (now, late) = (self.now, std::mem::take(&mut self.late));
        self.advance(late);
        (self.now, self.late) = (now, late);
    }

    /// A host call other than a tick begins (a tap, an answer from the
    /// phone), perhaps long after the last tick.
    pub fn call_began(&mut self) {
        self.late = self.ticked.map_or(0.0, |t| t.elapsed().as_secs_f64());
    }

    /// The call is answered. The host counts from its last tick while
    /// something waits, or from when something began to.
    pub fn call_ended(&mut self) {
        self.late = 0.0;
        if self.wake_in().is_none() {
            self.ticked = None;
        } else if self.ticked.is_none() {
            self.ticked = Some(std::time::Instant::now());
        }
    }

    /// How many seconds the host may wait before calling
    /// [`Runtime::advance`] again: `None` when nothing waits, `0` when a
    /// request or `background { }` is out (poll every frame), else until
    /// the next sleep ends. A task waiting on a sleep costs nothing until then.
    pub fn wake_in(&self) -> Option<f64> {
        if !self.busy() {
            return None;
        }
        // Native code answers when it does (`native_reply`): no need to poll.
        if self
            .tasks
            .keys()
            .filter(|id| !self.waits_on_screen(**id))
            .any(|id| {
                !self.timers.contains_key(id)
                    && !self.native_waits.contains_key(id)
                    && !self.auth.waits_on_person(*id)
                    && !self.pay.waits_on_person(*id)
                    && !self.ble.waits_on_phone(*id)
            })
            || self.background_calls_out()
        {
            return Some(0.0);
        }
        // The rest wait on timers, or on native code (which calls back),
        // and a toast on its time to go.
        self.timers
            .values()
            .map(|(at, _)| *at)
            .chain(self.toast.as_ref().map(|t| t.1))
            .chain(self.clock_tick)
            .map(|at| (at - self.now).max(0.0))
            .min_by(f64::total_cmp)
    }

    fn complete(&mut self, id: u64, result: Value) {
        let Some(task) = self.tasks.remove(&id) else {
            return;
        };
        // Tasks belong to their screen: a screen that's gone gets nothing.
        if !self.instances.contains_key(&task.screen) {
            return;
        }
        let vm = self.vm.clone();
        let refresh = task.refresh;
        self.delivering = task.crash.is_some();
        let before = self.acting.replace(task.screen);
        let resumed = vm.resume(task.fiber, result, self);
        self.acting = before;
        self.delivering = false;
        self.woken_step(id, &resumed);
        // The app's `on crash` sending a report: done, or crashed quietly.
        if let Some(report) = task.crash
            && !matches!(resumed, Ok(Outcome::Waiting(..)))
        {
            self.delivered(report, resumed.as_ref().err());
            return;
        }
        match resumed {
            Ok(Outcome::Done(v)) => {
                if let Some((list, prop)) = refresh {
                    self.list_done(list, prop);
                }
                if let Some(client) = task.then {
                    self.refreshed_auth(client, v);
                }
            }
            Ok(Outcome::Waiting(fiber, next)) => {
                self.tasks.insert(
                    next,
                    Task {
                        fiber,
                        screen: task.screen,
                        refresh: task.refresh,
                        then: task.then,
                        crash: task.crash,
                        watch: task.watch,
                    },
                );
            }
            Err(c) => {
                if let Some((list, prop)) = refresh {
                    self.list_done(list, prop);
                }
                // What it belonged to went while it waited: it ends there.
                if c.message == GONE {
                    return;
                }
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                self.crash = Some(c);
                self.dirty = true;
            }
        }
    }

    /// A task's background work crashed: the task crashes with it.
    fn fail_task(&mut self, id: u64, c: Crash) {
        self.woken_step(id, &Err(c.clone()));
        if let Some(task) = self.tasks.remove(&id)
            && self.instances.contains_key(&task.screen)
        {
            if let Some(report) = task.crash {
                self.delivered(report, Some(&c));
                return;
            }
            if let Some((list, prop)) = task.refresh {
                self.list_done(list, prop);
            }
            self.log.push(format!("crash: {c}"));
            self.report(&c);
            self.crash = Some(c);
            self.dirty = true;
        }
    }

    fn pending(&mut self, delay: f64, t: Timer) -> Value {
        self.next_pending += 1;
        let id = self.next_pending;
        self.timers.insert(id, (self.clock() + delay, t));
        Value::Pending(id)
    }

    // ------------------------------------------------------------ queries

    /// The showing screen's instance.
    pub fn screen(&self) -> Option<InstanceId> {
        self.screens.last().copied().or(self.app)
    }

    /// The names and values of an instance's `state` (for `twila drive state`).
    pub fn state_of(&mut self, inst: InstanceId) -> Vec<(String, String)> {
        let Some(i) = self.instances.get(&inst) else {
            return Vec::new();
        };
        let def = self.vm.module.program.ui(i.ui);
        let names: Vec<(u32, String)> = def
            .members
            .iter()
            .enumerate()
            .filter_map(|(k, m)| match m {
                UiMember::State { name, .. } | UiMember::Derived { name, .. } => {
                    Some((k as u32, name.clone()))
                }
                _ => None,
            })
            .collect();
        let vm = self.vm.clone();
        names
            .into_iter()
            .map(|(k, n)| {
                let shown = match self.member(&vm, inst, k) {
                    Ok(v) => persist::show(&vm.module.program, &v),
                    Err(c) => format!("<crash: {}>", c.message),
                };
                (n, shown)
            })
            .collect()
    }

    pub fn ui_name(&self, inst: InstanceId) -> Option<&str> {
        let i = self.instances.get(&inst)?;
        Some(&self.vm.module.program.ui(i.ui).name)
    }

    /// Light or dark mode changed: theme colors resolve again, and the
    /// whole tree is sent fresh, so the host can rebuild its views in the
    /// new mode's colors.
    /// The app's window changed size (the phone turned, split view): views
    /// that ask `device.window()` draw again.
    pub fn set_window(&mut self, width: f32, height: f32) {
        if self.window == (width, height) || width <= 0.0 || height <= 0.0 {
            return;
        }
        self.window = (width, height);
        // Before launch: the first render asks the new size.
        if self.mounted.is_none() {
            return;
        }
        invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
        self.end_event();
    }

    /// The language the app shows changed (the phone's setting, or a
    /// test's `launch(..., locale:)`): views show their words in it, a
    /// right-to-left language lays out from the right, and the whole tree
    /// is sent fresh (ADR-024).
    pub fn set_locale(&mut self, code: &str) {
        let before = self.vm.locale();
        self.vm.set_locale(code);
        let now = self.vm.locale();
        if let Some(p) = &now.problem {
            self.log.push(p.clone());
        }
        if before.code == now.code && before.file == now.file {
            return;
        }
        invalidate(&mut self.instances);
        self.full = true;
        self.remount();
    }

    /// The language the app shows.
    pub fn locale(&self) -> Rc<twila_vm::locale::Locale> {
        self.vm.locale()
    }

    /// The phone's own mode. The app's follows it, unless the person
    /// picked one (`Appearance.setMode`).
    pub fn set_dark(&mut self, dark: bool) {
        self.phone_dark = dark;
        let now = self.mode.dark(dark);
        if self.dark != now {
            self.dark = now;
            self.remount();
        }
    }

    pub fn dark(&self) -> bool {
        self.dark
    }

    /// An `Image`'s asset in dark mode: its `~dark` twin when the app has
    /// one (`logo~dark.png` for `logo.png`, ADR-047), else itself.
    fn scheme_source(&self, p: Option<Prop>) -> Option<Prop> {
        match p {
            Some(Prop::Str(s)) if self.dark => {
                let dark = twila_canvas::dark_name(&s)
                    .filter(|d| self.assets.as_ref().is_some_and(|a| a.has(d)));
                Some(Prop::Str(dark.unwrap_or(s)))
            }
            p => p,
        }
    }

    /// A test's `app.biometrics(outcome, kind:)`: from now on `biometrics`
    /// answers as a phone would with `kind` set up (`None`: nothing set up)
    /// where the person's check `passes` or not. Views that ask draw again.
    pub fn set_biometrics(&mut self, passes: bool, kind: Option<String>) {
        self.fake_biometrics = Some((passes, kind));
        self.full = true;
        self.dirty = true;
        self.end_event();
    }

    /// Send the whole tree again, as if new (the host dropped its views).
    /// Before launch there's nothing shown yet, so nothing to do.
    pub fn remount(&mut self) {
        if self.mounted.is_none() {
            return;
        }
        self.mounted = None;
        self.handlers.clear();
        self.subs.clear();
        self.bound.clear();
        self.drawn_from.clear();
        self.dirty = false;
        self.render();
    }

    /// The theme's colors for the current mode, "name #hex" per line.
    pub fn palette(&self) -> String {
        self.theme.palette(self.dark)
    }

    /// The mount ops since the last call.
    /// Ops or crash reports wait for the host.
    pub fn has_ops(&self) -> bool {
        !self.ops.is_empty() || !self.crash_reports.is_empty()
    }

    pub fn take_ops(&mut self) -> Vec<Op> {
        let mut ops = std::mem::take(&mut self.ops);
        // `animate { }` ran: the host animates this update.
        if let Some((curve, duration)) = self.animation.take()
            && !ops.is_empty()
        {
            ops.insert(0, Op::Animate { curve, duration });
        }
        ops
    }

    pub fn mounted(&self) -> Option<&Mounted> {
        self.mounted.as_ref()
    }

    // ------------------------------------------------------------ rendering

    /// Run every view and diff the result against what's mounted.
    fn render(&mut self) {
        // Every view draws: they say again whether they read the clock.
        self.clock_shown = false;
        let root = self.build();
        // Patch the screen first, so lists' handlers are current, then the
        // rows native lists hold; then components that weren't drawn are gone.
        let mut ops = Vec::new();
        let mut d = Differ {
            next_id: &mut self.next_node,
            ops: &mut ops,
            handlers: &mut self.handlers,
            subs: &mut self.subs,
        };
        let mounted = match self.mounted.take() {
            Some(old) if old.kind == root.kind => d.patch(old, root),
            _ => {
                let m = d.mount(root);
                ops.push(Op::Root { id: m.id });
                m
            }
        };
        self.mounted = Some(mounted);
        self.ops.extend(ops);
        self.shown = Some((self.screen(), self.crash.is_some()));
        self.full = false;
        self.changed.clear();
        self.changed_tables.clear();
        if !self.bound.is_empty() {
            self.rerender_bound(None);
        }
        self.drop_components();
    }

    /// The whole tree, as the views draw it now: every screen on the
    /// navigation stack, bottom first, under the root. Hosts show the last;
    /// the ones below stay mounted, so going back finds them as they were
    /// (their nodes, and what the host keeps on them: a tab bar's chosen
    /// tab, a scroll position).
    fn build(&mut self) -> RNode {
        self.drawing += 1;
        let root = self.build_views();
        self.drawing -= 1;
        root
    }

    fn build_views(&mut self) -> RNode {
        let mut root = RNode::new("App", "app".into());
        // Hosts and layout mirror the screen for a right-to-left language.
        if self.vm.locale().rtl {
            root.props.insert("rtl".into(), Prop::Bool(true));
        }
        self.crash_shown = false;
        if let Some(c) = self.crash.clone() {
            let n = self.crash_node(&c);
            root.children.push(n);
            return root;
        }
        let stack: Vec<InstanceId> = if self.screens.is_empty() {
            self.app.into_iter().collect()
        } else {
            self.screens.clone()
        };
        let mut nodes: Vec<(InstanceId, RNode, bool)> = Vec::new();
        for screen in stack {
            let (n, pushed) = self.screen_node(screen);
            nodes.push((screen, n, pushed));
        }
        // `Tabs(stacks: true)` in the first screen: screens pushed inside
        // the tab showing stay over its content, under its bar; the other
        // tabs' stacks stay mounted, out of sight (ADR-020).
        let stacks = nodes.first().is_some_and(|n| tabs::has_stacks(&n.1));
        let mut in_tab = 0;
        if stacks {
            for (screen, _, pushed) in nodes.iter().skip(1) {
                if !(*pushed && self.tabbed.contains(screen)) {
                    break;
                }
                in_tab += 1;
            }
            // What comes after covers the bar, now and when uncovered.
            for (screen, _, _) in nodes.iter().skip(1 + in_tab) {
                self.tabbed.remove(screen);
            }
        }
        let top = nodes.last().map(|n| n.0);
        let mut nodes = nodes.into_iter().map(|(s, n, _)| (s, n));
        let first = nodes.next();
        let current: Vec<(InstanceId, RNode)> = nodes.by_ref().take(in_tab).collect();
        let covers: Vec<(InstanceId, RNode)> = nodes.collect();
        let mut tabs: BTreeMap<usize, Vec<(InstanceId, RNode)>> = BTreeMap::new();
        if stacks {
            for (t, ids) in self.parked.clone() {
                let shown = ids
                    .into_iter()
                    .map(|s| (s, self.screen_node(s).0))
                    .collect();
                tabs.insert(t, shown);
            }
            tabs.insert(self.tab, current);
        }
        let mut depth = 1;
        if let Some((_, mut n)) = first {
            n.props.insert("depth".into(), Prop::Num(1.0));
            root.children.push(n);
        }
        for (t, screens) in tabs {
            for (i, (_, mut n)) in screens.into_iter().enumerate() {
                // 2 for the first screen over the tab's own.
                n.props.insert("depth".into(), Prop::Num((i + 2) as f64));
                n.props.insert("tab".into(), Prop::Num(t as f64));
                root.children.push(n);
                if t == self.tab {
                    depth = i + 2;
                }
            }
        }
        for (_, mut n) in covers {
            depth += 1;
            n.props.insert("depth".into(), Prop::Num(depth as f64));
            root.children.push(n);
        }
        // Over the screen showing, so it goes along when another opens.
        if let Some((message, _)) = &self.toast
            && let Some(top) = top
            && let Some(n) = root
                .children
                .iter_mut()
                .find(|c| c.key == format!("screen{}", top.0))
        {
            let mut t = RNode::new("Toast", "toast".into());
            t.props.insert("message".into(), Prop::Str(message.clone()));
            n.children.push(t);
        }
        // Views drawn to be shared as pictures (ADR-044): under the screen
        // showing, laid out off the screen.
        if self.sharing_views()
            && let Some(top) = top
        {
            let snaps = self.snapshot_nodes();
            if let Some(n) = root
                .children
                .iter_mut()
                .find(|c| c.key == format!("screen{}", top.0))
            {
                n.children.extend(snaps);
            }
        }
        // Asking before the person leaves a screen (`confirmLeave:`).
        if let Some(text) = &self.confirming {
            let (go, stay) = (
                ("Discard", "leave", "destructive"),
                ("Keep editing", "stay", "cancel"),
            );
            root.children
                .push(confirm_node("confirm", text, [go, stay]));
        }
        if let Some((_, n)) = &self.asking {
            root.children.push(n.clone());
        }
        root
    }

    /// A screen of the navigation stack, drawn, with how it comes on
    /// (`go ... as`, else its `Screen(presentation:, transition:)`); and
    /// whether that's a push.
    fn screen_node(&mut self, screen: InstanceId) -> (RNode, bool) {
        let name = self.ui_name(screen).unwrap_or("Screen");
        let mut n = RNode::new(twila_ui_proto::ui_kind(name), format!("screen{}", screen.0));
        n.subs.region = Some(Region {
            owner: screen,
            parts: vec![Part::View(screen)],
        });
        self.render_instance(screen, &mut n);
        let (shown, moves, expands) = screen_style(&n);
        let shown = self.shown_as.get(&screen).cloned().or(shown);
        // `Screen(expands: true)`: a sheet the person can drag up.
        if expands && shown.as_deref() == Some("sheet") {
            n.props.insert("expands".into(), Prop::Bool(true));
        }
        let pushed = shown.as_deref().is_none_or(|s| s == "push");
        for (name, v) in [("presentation", shown), ("transition", moves)] {
            if let Some(v) = v {
                n.props.insert(name.into(), Prop::Token(v));
            }
        }
        (n, pushed)
    }

    /// A `Bar` holding what `f` makes, at one end of a screen's bar.
    /// (`edge` "menu": a view's `menu:`, a `ContextMenu` the host shows
    /// on a long press.)
    fn bar_node(&mut self, f: &Value, owner: InstanceId, at: &str, edge: &str) -> RNode {
        let mut b = if edge == "menu" {
            RNode::new("ContextMenu", format!("Menu{at}"))
        } else {
            let mut b = RNode::new("Bar", format!("Bar{at}"));
            b.props.insert("edge".into(), Prop::Token(edge.into()));
            b
        };
        let vm = self.vm.clone();
        match vm.call(f, Vec::new(), self) {
            Ok(v) => self.expand(v, owner, at, &mut b.children),
            Err(c) => self.inline_crash(c, &mut b.children),
        }
        b
    }

    /// The top screen's `Screen(confirmLeave:)`, as it shows now.
    fn leave_guard(&self) -> Option<String> {
        fn find(m: &render::Mounted) -> Option<String> {
            if m.kind == "Screen"
                && let Some(Prop::Str(s)) = m.props.get("confirmLeave")
            {
                return Some(s.clone());
            }
            m.children.iter().find_map(find)
        }
        let key = format!("screen{}", self.screen()?.0);
        let top = self
            .mounted
            .as_ref()?
            .children
            .iter()
            .find(|c| c.key == key)?;
        find(top)
    }

    /// An enum case's name: `.sheet` is `sheet`.
    fn case_name(&self, v: &Value) -> Option<String> {
        match v {
            Value::Token(t) => Some(t.to_string()),
            Value::Case(t, k, _) => {
                let ty = self.vm.module.program.types.get(t.index())?;
                ty.cases.get(*k as usize).map(|c| c.name.clone())
            }
            _ => None,
        }
    }

    /// Components whose nodes are gone go too.
    fn drop_components(&mut self) {
        let alive: HashSet<InstanceId> = self
            .subs
            .values()
            .filter_map(|s| s.region.as_ref())
            .flat_map(|r| &r.parts)
            .filter_map(|p| match p {
                Part::View(i) | Part::Game(i) => Some(*i),
                _ => None,
            })
            .collect();
        let program = &self.vm.module.program;
        // A game is a component when it's inside other UI (`Canvas(...)`).
        self.instances.retain(|id, i| {
            let kind = program.ui(i.ui).kind;
            let inside = kind == UiKind::Component || kind == UiKind::Game && i.screen != *id;
            !inside || alive.contains(id)
        });
        for i in self.instances.values_mut() {
            i.components.retain(|_, c| alive.contains(c));
        }
        self.drop_games();
    }

    // ------------------------------------------------------- update plans

    /// After a change: run only what reads it (ADR-005). A spot that
    /// crashes falls back to a full render, which shows the crash in place.
    fn update(&mut self) {
        self.drawing += 1;
        self.update_views();
        self.drawing -= 1;
    }

    fn update_views(&mut self) {
        let changed = std::mem::take(&mut self.changed);
        self.hit_tables = std::mem::take(&mut self.changed_tables);
        let Some(root) = self.mounted.take() else {
            return self.render();
        };
        let mut up = Update {
            changed,
            ok: true,
            rows: false,
        };
        let root = self.refresh(root, &mut up);
        self.mounted = Some(root);
        if up.rows {
            self.rerender_bound(Some(&mut up));
        } else {
            let cells: Vec<NodeId> = self.bound.keys().copied().collect();
            for c in cells {
                if let Some((l, i, m)) = self.bound.remove(&c) {
                    let m = self.refresh(m, &mut up);
                    self.bound.insert(c, (l, i, m));
                }
            }
        }
        if !up.ok {
            self.render();
            return;
        }
        self.drop_components();
    }

    /// Bring node `m` and what's inside it up to date.
    fn refresh(&mut self, mut m: Mounted, up: &mut Update) -> Mounted {
        let Some(subs) = self.subs.get(&m.id).cloned() else {
            m.children = m
                .children
                .into_iter()
                .map(|c| self.refresh(c, up))
                .collect();
            return m;
        };
        let vm = self.vm.clone();
        for (name, f) in &subs.spots {
            if !self.hits_fn(f, &up.changed) {
                continue;
            }
            match vm.call(f, Vec::new(), self) {
                Ok(v) => {
                    let mut props = BTreeMap::new();
                    if let Some(p) = shaped(name, &m.props, view_prop(&vm, &m.kind, &v)) {
                        props.insert(name.clone(), p);
                    }
                    self.theme.apply(&mut props, self.dark);
                    self.set_prop(&mut m, name, props.remove(name));
                }
                Err(_) => up.ok = false,
            }
        }
        for (name, b) in &subs.binds {
            match vm.deref(b.clone(), self) {
                Ok(Value::Date(t)) => self.set_prop(&mut m, name, Some(Prop::Num(t))),
                Ok(v) => {
                    let p = shaped(name, &m.props, view_prop(&vm, &m.kind, &v));
                    self.set_prop(&mut m, name, p)
                }
                Err(_) => up.ok = false,
            }
        }
        if let Some(node) = &subs.picker {
            let mut n = RNode::new("Picker", String::new());
            self.picker(node, &mut n);
            for name in ["options", "selected"] {
                self.set_prop(&mut m, name, n.props.remove(name));
            }
        }
        if let Some(node) = &subs.map {
            let mut n = RNode::new("Map", String::new());
            self.map_view(node, &mut n);
            for name in ["latitude", "longitude", "pins", "route"] {
                self.set_prop(&mut m, name, n.props.remove(name));
            }
        }
        match &subs.region {
            Some(r) if self.hits_region(r, &up.changed) => self.rerun(m, r, up),
            _ => {
                m.children = m
                    .children
                    .into_iter()
                    .map(|c| self.refresh(c, up))
                    .collect();
                m
            }
        }
    }

    /// The mounted node `id`, on the screen or in a list's row.
    /// The list pulled down, `list`, runs its `refresh`; the host hears
    /// `refreshing: false` when that's done.
    pub fn pull_refresh(&mut self, list: NodeId) -> Result<(), String> {
        let f = self
            .handler(list, "refresh")
            .ok_or_else(|| format!("node {list} can't be refreshed"))?;
        self.crash = None;
        match self.run_handler(f, Vec::new()) {
            Some(id) => {
                if let Some(t) = self.tasks.get_mut(&id) {
                    t.refresh = Some((list, "refreshing"));
                }
            }
            None => self.list_done(list, "refreshing"),
        }
        self.end_event();
        Ok(())
    }

    /// The last rows of `list` came near the screen: its `more` runs, and
    /// the host shows `loadingMore` (a spinner under the rows) until it's
    /// done (ADR-041). While it runs, asking again does nothing.
    pub fn load_more(&mut self, list: NodeId) -> Result<(), String> {
        let f = self
            .handler(list, "more")
            .ok_or_else(|| format!("node {list} loads no more (`List(items, more: ...)`)"))?;
        if !self.loading_more.insert(list) {
            return Ok(());
        }
        self.crash = None;
        self.ops.push(Op::Set {
            id: list,
            name: "loadingMore".into(),
            value: Prop::Bool(true),
        });
        match self.run_handler(f, Vec::new()) {
            Some(id) => {
                if let Some(t) = self.tasks.get_mut(&id) {
                    t.refresh = Some((list, "loadingMore"));
                }
            }
            None => self.list_done(list, "loadingMore"),
        }
        self.end_event();
        Ok(())
    }

    /// Whether `list`'s `more` is running.
    pub fn loading_more(&self, list: NodeId) -> bool {
        self.loading_more.contains(&list)
    }

    /// A list's `refresh` or `more` is done: the host stops its spinner.
    fn list_done(&mut self, list: NodeId, prop: &'static str) {
        if prop == "loadingMore" {
            self.loading_more.remove(&list);
        }
        // The list may be gone by now (a chip picked while a page loaded
        // put another in its place): hosts no longer hold its node.
        if self.mounted_mut(list).is_none() {
            return;
        }
        self.ops.push(Op::Set {
            id: list,
            name: prop.into(),
            value: Prop::Bool(false),
        });
    }

    /// The cell `cell` of a native list: (list, index).
    pub fn bound_row(&self, cell: NodeId) -> Option<(NodeId, usize)> {
        self.bound.get(&cell).map(|(l, i, _)| (*l, *i))
    }

    /// What swiping row `index` of `list` shows: (label, style) per button,
    /// in order (`swipeActions`, then `Delete` for `swipeToDelete`).
    pub fn row_actions(
        &mut self,
        list: NodeId,
        index: usize,
    ) -> Result<Vec<(String, String)>, String> {
        Ok(self
            .swipe_actions(list, index)?
            .into_iter()
            .map(|(label, style, _)| (label, style))
            .collect())
    }

    /// Swiped row `index` of `list`'s button `k` was tapped.
    pub fn row_action(&mut self, list: NodeId, index: usize, k: usize) -> Result<(), String> {
        let (_, _, f) = self
            .swipe_actions(list, index)?
            .into_iter()
            .nth(k)
            .ok_or_else(|| format!("row {index} has no action {k}"))?;
        self.crash = None;
        match f {
            Some(f) => {
                self.run_handler(f, Vec::new());
            }
            None => {
                let items = self.handler(list, "items").ok_or("not a list")?;
                if !matches!(items, Value::Binding(_)) {
                    return Err(
                        "swipeToDelete removes from a binding: write `List($items, ...)`".into(),
                    );
                }
                let vm = self.vm.clone();
                let r = vm.deref(items.clone(), self).and_then(|v| {
                    let Value::List(l) = v else {
                        return Ok(());
                    };
                    let mut l = (*l).clone();
                    if index < l.len() {
                        l.remove(index);
                    }
                    vm.set_binding(&items, Value::List(Rc::new(l)), self)
                });
                if let Err(c) = r {
                    self.report(&c);
                    self.crash = Some(c);
                    self.dirty = true;
                }
            }
        }
        self.end_event();
        Ok(())
    }

    fn swipe_actions(
        &mut self,
        list: NodeId,
        index: usize,
    ) -> Result<Vec<(String, String, Option<Value>)>, String> {
        let items = self
            .handler(list, "items")
            .ok_or_else(|| format!("node {list} isn't a list"))?;
        let vm = self.vm.clone();
        let item = match vm.deref(items, self) {
            Ok(Value::List(l)) => l
                .get(index)
                .cloned()
                .ok_or_else(|| format!("the list has no row {index}"))?,
            _ => return Err(format!("node {list} isn't a list")),
        };
        let mut out = Vec::new();
        if let Some(f) = self.handler(list, "swipe") {
            let v = vm.call(&f, vec![item], self).map_err(|c| c.to_string())?;
            self.buttons(&v, &mut out);
        }
        if self.handler(list, "delete").is_some() {
            out.push(("Delete".into(), "destructive".into(), None));
        }
        Ok(out)
    }

    /// The `Button`s in a view value: label, style, action.
    fn buttons(&self, v: &Value, out: &mut Vec<(String, String, Option<Value>)>) {
        match v {
            Value::Fragment(items) => items.iter().for_each(|i| self.buttons(i, out)),
            Value::Keyed(_, v) => self.buttons(v, out),
            Value::View(n) if &*n.kind == "Button" => {
                let label = n.prop("label").map(|l| l.to_string()).unwrap_or_default();
                let style = match n.prop("style") {
                    Some(Value::Token(t)) => t.to_string(),
                    Some(Value::Case(t, k, _)) => self.vm.module.program.ty(*t).cases[*k as usize]
                        .name
                        .clone(),
                    _ => "standard".into(),
                };
                out.push((label, style, n.prop("action").cloned()));
            }
            _ => {}
        }
    }

    /// The kind of node `id`, if it's showing.
    fn mounted_kind(&mut self, id: NodeId) -> Option<String> {
        self.mounted_mut(id).map(|m| m.kind.clone())
    }

    fn mounted_mut(&mut self, id: NodeId) -> Option<&mut Mounted> {
        fn find(m: &mut Mounted, id: NodeId) -> Option<&mut Mounted> {
            if m.id == id {
                return Some(m);
            }
            m.children.iter_mut().find_map(|c| find(c, id))
        }
        if let Some(m) = self.mounted.as_mut().and_then(|m| find(m, id)) {
            return Some(m);
        }
        self.bound.values_mut().find_map(|(_, _, m)| find(m, id))
    }

    fn set_prop(&mut self, m: &mut Mounted, name: &str, p: Option<Prop>) {
        let p = if name == "source" && m.kind == "Image" {
            self.scheme_source(p)
        } else {
            p
        };
        if m.props.get(name) == p.as_ref() {
            return;
        }
        match p {
            Some(p) => {
                self.ops.push(Op::Set {
                    id: m.id,
                    name: name.to_string(),
                    value: p.clone(),
                });
                m.props.insert(name.to_string(), p);
            }
            None => {
                self.ops.push(Op::Unset {
                    id: m.id,
                    name: name.to_string(),
                });
                m.props.remove(name);
            }
        }
        // A chart's heights, a QR code's modules: worked out here (ADR-042).
        if let Some((k, p)) = graphics::derived(&m.kind, name, &m.props) {
            self.set_prop(m, k, p);
        }
    }

    /// Make node `m`'s children again from `r`'s parts, and diff them.
    fn rerun(&mut self, mut m: Mounted, r: &Region, up: &mut Update) -> Mounted {
        let mut n = RNode::new(m.kind.clone(), m.key.clone());
        let vm = self.vm.clone();
        for part in &r.parts {
            match part {
                Part::View(inst) => self.render_instance(*inst, &mut n),
                Part::Game(_) => {}
                Part::Block(f, path) => match vm.call(f, Vec::new(), self) {
                    Ok(v) => self.expand(v, r.owner, path, &mut n.children),
                    Err(c) => self.inline_crash(c, &mut n.children),
                },
                Part::Bar(f, path, edge) => {
                    let b = self.bar_node(f, r.owner, path, edge);
                    n.children.push(b);
                }
                Part::Rich(node) => {
                    let props = m.props.clone();
                    n.children.extend(self.rich_children(node, &props));
                }
                Part::Rows {
                    items,
                    row,
                    path,
                    sections,
                } => {
                    if self.virtual_lists {
                        // The host asks for rows; tell it how many.
                        let shape = self.list_shape(items, sections.as_ref());
                        for k in ["count", "head", "sections"] {
                            let p = shape.iter().find(|s| s.0 == k).map(|s| s.1.clone());
                            self.set_prop(&mut m, k, p);
                        }
                        up.rows = true;
                    } else {
                        let s = sections.clone();
                        self.list_rows(items.clone(), row.clone(), s, r.owner, path, &mut n);
                    }
                }
            }
        }
        last_menu(&mut n.children);
        if self.virtual_lists {
            up.rows = true;
        }
        let mut ops = Vec::new();
        let mut d = Differ {
            next_id: &mut self.next_node,
            ops: &mut ops,
            handlers: &mut self.handlers,
            subs: &mut self.subs,
        };
        m.children = d.patch_children(m.id, std::mem::take(&mut m.children), n.children);
        self.ops.extend(ops);
        m
    }

    fn hits_region(&self, r: &Region, changed: &HashSet<(InstanceId, u32)>) -> bool {
        r.parts.iter().any(|p| match p {
            Part::View(inst) => {
                let Some(i) = self.instances.get(inst) else {
                    return true;
                };
                let program = &self.vm.module.program;
                match program.ui(i.ui).view.and_then(|v| program.func(v).reads) {
                    Some(k) => self.hits(&program.reads[k as usize], Some(*inst), changed),
                    None => true,
                }
            }
            Part::Game(_) => false,
            Part::Block(f, _) | Part::Bar(f, _, _) => self.hits_fn(f, changed),
            // Its article, its `base:` or its words' look.
            Part::Rich(node) => node
                .props
                .iter()
                .any(|(_, v)| matches!(v, Value::Closure(_)) && self.hits_fn(v, changed)),
            Part::Rows {
                items,
                row,
                sections,
                ..
            } => {
                let bound = match items {
                    Value::Binding(b) => match &b.root {
                        Root::Member(i, k) => changed.contains(&(*i, *k)),
                        Root::Box(_) => true,
                        Root::Value(_) => false,
                    },
                    _ => false,
                };
                bound
                    || self.hits_fn(row, changed)
                    || sections.as_ref().is_some_and(|f| self.hits_fn(f, changed))
            }
        })
    }

    /// Whether closure `f` reads something in `changed`.
    fn hits_fn(&self, f: &Value, changed: &HashSet<(InstanceId, u32)>) -> bool {
        let Value::Closure(c) = f else {
            return true;
        };
        let program = &self.vm.module.program;
        let func = program.func(c.func);
        let Some(k) = func.reads else {
            return true;
        };
        let r = &program.reads[k as usize];
        let this = r.this.and_then(|s| {
            let at = (s as usize).checked_sub(func.params.len())?;
            match c.captures.get(at) {
                Some(Value::Instance(i)) => Some(*i),
                _ => None,
            }
        });
        self.hits(r, this, changed)
    }

    fn hits(
        &self,
        r: &twila_vm::mir::Reads,
        this: Option<InstanceId>,
        changed: &HashSet<(InstanceId, u32)>,
    ) -> bool {
        r.any
            || r.state
                .iter()
                .any(|k| this.is_none_or(|t| changed.contains(&(t, *k))))
            || r.app
                .iter()
                .any(|k| self.app.is_none_or(|a| changed.contains(&(a, *k))))
            || r.tables.iter().any(|t| self.hit_tables.contains(t))
    }

    /// Tests: the mounted tree must be what a full render draws now.
    fn check(&mut self) {
        let (runs, logs, reports, queued) = (
            self.derived_runs,
            self.log.len(),
            self.crash_reports.len(),
            self.queued.len(),
        );
        let fresh = self.build();
        // And the rows native lists hold, as they'd be drawn now.
        let cells: Vec<(NodeId, NodeId, usize)> = self
            .bound
            .iter()
            .map(|(c, (l, i, _))| (*c, *l, *i))
            .collect();
        let rows: Vec<(NodeId, RNode)> = cells
            .into_iter()
            .filter_map(|(c, l, i)| Some((c, self.render_row(l, i)?)))
            .collect();
        self.derived_runs = runs;
        self.log.truncate(logs);
        self.crash_reports.truncate(reports);
        self.queued.truncate(queued);
        if let Some(m) = &self.mounted
            && let Err(e) = same(m, &fresh, "")
        {
            panic!("the update plans missed a change: {e}");
        }
        for (c, n) in &rows {
            if let Some((_, i, m)) = self.bound.get(c)
                && let Err(e) = same(m, n, "")
            {
                panic!("the update plans missed a change in row {i}: {e}");
            }
        }
    }

    /// Run an instance's `view` into `into.children`.
    fn render_instance(&mut self, inst: InstanceId, into: &mut RNode) {
        let ui = self.instances[&inst].ui;
        if self.vm.module.program.ui(ui).kind == UiKind::Game {
            // A whole screen: the canvas fills it.
            let mut n = self.game_node(inst, "canvas".into());
            n.props.insert("fill".into(), Prop::Bool(true));
            into.children.push(n);
            return;
        }
        let Some(view) = self.vm.module.program.ui(ui).view else {
            return;
        };
        let vm = self.vm.clone();
        match vm.call_fn(view, vec![Value::Instance(inst)], self) {
            Ok(v) => self.expand(v, inst, "", &mut into.children),
            Err(c) => {
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                let n = self.crash_node(&c);
                into.children.push(n);
            }
        }
    }

    /// A `Picker`: the host gets its options as text, one per line, and
    /// which one is `selected` (-1: none); it answers with an index.
    fn picker(&mut self, node: &twila_vm::ViewNode, n: &mut RNode) {
        let vm = self.vm.clone();
        let get = |k: &str| node.props.iter().find(|p| &*p.0 == k).map(|p| p.1.clone());
        let Some(Ok(Value::List(options))) = get("options").map(|o| vm.deref(o, self)) else {
            return;
        };
        let current = get("selection").and_then(|s| vm.deref(s, self).ok());
        let index = current
            .and_then(|c| options.iter().position(|o| *o == c))
            .map_or(-1.0, |i| i as f64);
        // Shown in the app's language; the value stays the option.
        let locale = vm.locale();
        let text: Vec<String> = options
            .iter()
            .map(|o| {
                let t = vm.show(o);
                locale.translate(&t).unwrap_or(&t).replace('\n', " ")
            })
            .collect();
        n.props.insert("options".into(), Prop::Str(text.join("\n")));
        n.props.remove("selection");
        n.props.insert("selected".into(), Prop::Num(index));
        n.handlers.push(("options", Value::List(options)));
    }

    /// A `Map`: the host gets its center as `latitude` and `longitude`,
    /// and its pins as text, one per line: latitude, longitude, title and
    /// subtitle, between tabs. It answers with `move` (the new center) and
    /// `pick` (a pin's index): see [`Runtime::map_event`].
    fn map_view(&mut self, node: &twila_vm::ViewNode, n: &mut RNode) {
        let vm = self.vm.clone();
        let get = |k: &str| node.props.iter().find(|p| &*p.0 == k).map(|p| p.1.clone());
        let center = get("center").and_then(|c| vm.deref(c, self).ok());
        let (lat, lng) = center.as_ref().map(location).unwrap_or((0.0, 0.0));
        n.props.insert("latitude".into(), Prop::Num(lat));
        n.props.insert("longitude".into(), Prop::Num(lng));
        let pins = match get("pins").map(|p| vm.deref(p, self)) {
            Some(Ok(Value::List(l))) => l,
            _ => Rc::new(Vec::new()),
        };
        let clean = |s: String| s.replace(['\t', '\n'], " ");
        let lines: Vec<String> = pins
            .iter()
            .map(|p| {
                let (title, at, subtitle) = pin_parts(p);
                let (lat, lng) = location(&at);
                let line = format!(
                    "{lat}\t{lng}\t{}\t{}",
                    clean(title),
                    clean(subtitle.unwrap_or_default())
                );
                match self.pin_color(p) {
                    Some(c) => format!("{line}\t{c}"),
                    None => line,
                }
            })
            .collect();
        n.props.insert("pins".into(), Prop::Str(lines.join("\n")));
        // The way between places, drawn under the pins (ADR-061).
        let route = match get("route").map(|p| vm.deref(p, self)) {
            Some(Ok(Value::List(l))) => l
                .iter()
                .map(|at| {
                    let (lat, lng) = location(at);
                    format!("{lat}\t{lng}")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if !route.is_empty() || n.props.contains_key("route") {
            n.props.insert("route".into(), Prop::Str(route));
        }
        n.handlers
            .retain(|h| h.0 != "pins" && h.0 != "center" && h.0 != "route");
        n.handlers.push(("pins", Value::List(pins)));
        if let Some(b) = get("center").filter(|b| matches!(b, Value::Binding(_))) {
            n.handlers.push(("center", b));
        }
        if let Some(f) = get("pick").filter(is_fn) {
            n.handlers
                .push(("event", Value::list(vec![Value::str("pick"), f])));
            n.props.insert("picks".into(), Prop::Bool(true));
        }
    }

    /// `Pin(color:)` for the host: `#RRGGBB`, or the name of a color the
    /// theme doesn't set.
    fn pin_color(&self, pin: &Value) -> Option<String> {
        let Value::Object(o) = pin else { return None };
        match o.borrow().get("color")? {
            Value::Color(c) => Some(c.to_string()),
            Value::Token(t) => Some(
                self.theme
                    .color(t, self.dark)
                    .map_or_else(|| t.to_string(), str::to_string),
            ),
            _ => None,
        }
    }

    /// A `Map`'s answer: `move` with `[latitude, longitude]` when the
    /// person has panned it, `pick` with `[index]` when they tap a pin.
    pub(crate) fn map_event(
        &mut self,
        node: NodeId,
        event: &str,
        args: &str,
    ) -> Result<(), String> {
        let nums: Vec<f64> = match twila_vm::json::parse(args) {
            Some(Value::List(l)) => l.iter().filter_map(Value::as_f64).collect(),
            Some(v) => v.as_f64().into_iter().collect(),
            None => Vec::new(),
        };
        match (event, nums.as_slice()) {
            ("move", [lat, lng]) => {
                let b = self
                    .handler(node, "center")
                    .ok_or_else(|| format!("node {node} has no center"))?;
                // The map is there already: no need to send it back.
                if let Some(m) = self.mounted_mut(node) {
                    m.props.insert("latitude".into(), Prop::Num(*lat));
                    m.props.insert("longitude".into(), Prop::Num(*lng));
                }
                self.log.push(format!("event Map.move {args}"));
                self.crash = None;
                let vm = self.vm.clone();
                let at = Object::value(
                    "Location",
                    vec![
                        ("latitude", Value::Float(*lat)),
                        ("longitude", Value::Float(*lng)),
                    ],
                );
                if let Err(c) = vm.set_binding(&b, at, self) {
                    self.report(&c);
                    self.crash = Some(c);
                    self.dirty = true;
                }
            }
            ("pick", [i]) => {
                let f = self
                    .handlers
                    .get(&node)
                    .into_iter()
                    .flatten()
                    .filter(|h| h.0 == "event")
                    .find_map(|h| match &h.1 {
                        Value::List(l) if l.first().and_then(Value::as_str) == Some("pick") => {
                            l.get(1).cloned()
                        }
                        _ => None,
                    })
                    .ok_or_else(|| format!("the map {node} has no `pick:`"))?;
                let pin = match self.handler(node, "pins") {
                    Some(Value::List(l)) => l.get(*i as usize).cloned(),
                    _ => None,
                }
                .ok_or_else(|| format!("the map {node} has no pin {i}"))?;
                self.log.push(format!("event Map.pick {args}"));
                self.crash = None;
                self.run_handler(f, vec![pin]);
            }
            _ => return Err(format!("a map can't do `{event}` with {args}")),
        }
        self.end_event();
        Ok(())
    }

    /// Turn a view value into nodes. `owner` is the instance whose view
    /// this is; `path` names the spot, for component identity.
    fn expand(&mut self, v: Value, owner: InstanceId, path: &str, out: &mut Vec<RNode>) {
        match v {
            Value::Fragment(items) => {
                let mut seen = std::collections::HashMap::new();
                for (i, item) in items.iter().enumerate() {
                    let at = match item {
                        Value::Keyed(k, _) => {
                            // Two items with one id: the second is its own.
                            let n = seen.entry(k.clone()).or_insert(0);
                            *n += 1;
                            match *n {
                                1 => format!("{path}.={k}"),
                                n => format!("{path}.={k}#{n}"),
                            }
                        }
                        _ => format!("{path}.{i}"),
                    };
                    self.expand(item.clone(), owner, &at, out);
                }
            }
            Value::Keyed(_, v) => self.expand((*v).clone(), owner, path, out),
            Value::View(node) if &*node.kind == "Canvas" => {
                let Some(Value::Ui(r)) = node.prop("game").cloned() else {
                    return;
                };
                let inst = self.component(&r, owner, path);
                let mut n = self.game_node(inst, format!("Canvas{path}"));
                for (k, v) in &node.props {
                    if let Some(p) = prop(v).filter(|_| &**k != "game") {
                        n.props.insert(k.to_string(), p);
                    }
                }
                n.subs.region = Some(Region {
                    owner: inst,
                    parts: vec![Part::Game(inst)],
                });
                out.push(n);
            }
            Value::View(node) => {
                let key = format!("{}{path}", node.kind);
                let mut n = RNode::new(&*node.kind, key);
                let vm = self.vm.clone();
                let mut items: Option<Value> = None;
                let mut row: Option<Value> = None;
                let mut sections: Option<Value> = None;
                let mut parts = Vec::new();
                for (name, val) in &node.props {
                    match (&**name, val) {
                        // A map's center, pins and `pick:` cross together.
                        ("center" | "pins" | "pick" | "route", _) if &*node.kind == "Map" => {}
                        // A `RichText`'s article becomes its children.
                        ("html" | "base" | "open", _) if &*node.kind == "RichText" => {}
                        (_, Value::Closure(c)) if vm.module.program.func(c.func).spot => {
                            match vm.call(val, Vec::new(), self) {
                                Ok(v) => {
                                    if let Some(p) = view_prop(&vm, &node.kind, &v) {
                                        n.props.insert(name.to_string(), p);
                                    }
                                }
                                Err(c) => self.inline_crash(c, &mut n.children),
                            }
                            n.subs.spots.push((name.to_string(), val.clone()));
                        }
                        ("content" | "actions", f) if is_fn(f) => {
                            let at = format!("{path}/{name}");
                            parts.push(Part::Block(f.clone(), at.clone()));
                            match vm.call(f, Vec::new(), self) {
                                Ok(c) => self.expand(c, owner, &at, &mut n.children),
                                Err(c) => self.inline_crash(c, &mut n.children),
                            }
                        }
                        // `Screen(leading:, trailing:)`: buttons in its bar.
                        ("leading" | "trailing", f) if is_fn(f) && &*node.kind == "Screen" => {
                            let at = format!("{path}/{name}");
                            let edge = if &**name == "leading" {
                                "leading"
                            } else {
                                "trailing"
                            };
                            parts.push(Part::Bar(f.clone(), at.clone(), edge));
                            let b = self.bar_node(f, owner, &at, edge);
                            n.children.push(b);
                        }
                        // `menu: { Button(...) }`: what a long press shows.
                        ("menu", f) if is_fn(f) => {
                            let at = format!("{path}/menu");
                            parts.push(Part::Bar(f.clone(), at.clone(), "menu"));
                            let b = self.bar_node(f, owner, &at, "menu");
                            n.children.push(b);
                        }
                        ("row", f) if is_fn(f) => row = Some(f.clone()),
                        // A field's return key on the last field runs `submit:`.
                        ("submit", f) if is_fn(f) && &*node.kind == "TextField" => {
                            n.handlers.push((
                                "event",
                                Value::list(vec![Value::str("submit"), f.clone()]),
                            ));
                            n.props.insert("submits".into(), Prop::Bool(true));
                        }
                        ("sections", f) if is_fn(f) => sections = Some(f.clone()),
                        ("items", v) => items = Some(v.clone()),
                        ("action", f) if is_fn(f) => n.handlers.push(("tap", f.clone())),
                        // A list pulled down runs `refresh` (docs/02 §12).
                        // Its last rows near the screen run `more` (ADR-041).
                        ("more", f) if is_fn(f) && &*node.kind == "List" => {
                            n.handlers.push(("more", f.clone()));
                            n.props.insert("loadsMore".into(), Prop::Bool(true));
                        }
                        ("refresh", f) if is_fn(f) && &*node.kind == "List" => {
                            n.handlers.push(("refresh", f.clone()));
                            n.props.insert("refreshable".into(), Prop::Bool(true));
                        }
                        // A row swiped shows these buttons.
                        ("swipeActions", f) if is_fn(f) => {
                            n.handlers.push(("swipe", f.clone()));
                            n.props.insert("swipeable".into(), Prop::Bool(true));
                        }
                        ("swipeToDelete", Value::Bool(true)) => {
                            n.handlers.push(("delete", Value::Bool(true)));
                            n.props.insert("swipeable".into(), Prop::Bool(true));
                        }
                        ("swipeToDelete", _) => {}
                        // A native view's `fn(...)` parameter: an event it sends.
                        (_, f) if is_fn(f) && node.kind.starts_with('+') => n
                            .handlers
                            .push(("event", Value::list(vec![Value::str(name), f.clone()]))),
                        (_, Value::Binding(_)) => {
                            match vm.deref(val.clone(), self) {
                                // Dates cross as seconds, and come back as dates.
                                Ok(Value::Date(t)) => {
                                    n.props.insert(name.to_string(), Prop::Num(t));
                                    n.handlers.push(("as", Value::Token("date".into())));
                                }
                                Ok(v) => {
                                    // Whole numbers come back whole (a tab's index).
                                    if matches!(v, Value::Int(_)) {
                                        n.handlers.push(("as", Value::Token("int".into())));
                                    }
                                    if let Some(p) = view_prop(&vm, &node.kind, &v) {
                                        n.props.insert(name.to_string(), p);
                                    }
                                }
                                Err(c) => self.inline_crash(c, &mut n.children),
                            }
                            n.handlers.push(("change", val.clone()));
                            if &*node.kind != "Picker" {
                                n.subs.binds.push((name.to_string(), val.clone()));
                            }
                        }
                        // A native view takes records, lists and cases as JSON.
                        (_, v) if node.kind.starts_with('+') && !matches!(v, Value::None) => {
                            if let Some(p) = view_prop(&vm, &node.kind, v) {
                                n.props.insert(name.to_string(), p);
                            }
                        }
                        // `range: 1..10` reaches the host as its two ends
                        // (`..<` stops one before a whole number).
                        ("range", Value::Range(r, inclusive)) => {
                            let (lo, hi) = (r.0.as_f64(), r.1.as_f64());
                            if let (Some(lo), Some(hi)) = (lo, hi) {
                                let whole = matches!(r.1, Value::Int(_));
                                let hi = if *inclusive || !whole { hi } else { hi - 1.0 };
                                n.props.insert("min".into(), Prop::Num(lo));
                                n.props.insert("max".into(), Prop::Num(hi));
                            }
                        }
                        (_, v) => {
                            if let Some(p) = view_prop(&vm, &node.kind, v) {
                                n.props.insert(name.to_string(), p);
                            }
                        }
                    }
                }
                // `Chart(selection: $day)`: tapping a bar picks it; the
                // host answers with its index, or -1 for none.
                if &*node.kind == "Chart"
                    && matches!(node.prop("selection"), Some(Value::Binding(_)))
                {
                    n.props.insert("selects".into(), Prop::Bool(true));
                    n.handlers.retain(|h| h.0 != "as");
                    n.handlers.push(("as", Value::Token("index".into())));
                }
                for name in ["values", "value", "points"] {
                    if let Some((k, Some(p))) = graphics::derived(&node.kind, name, &n.props) {
                        n.props.insert(k.into(), p);
                    }
                }
                // Text the app set shows as the mask shapes it, as typed
                // text does (`TextField(mask:)`).
                if let Some(t) = n.props.remove("text") {
                    let t = shaped("text", &n.props, Some(t));
                    n.props.extend(t.map(|t| ("text".to_string(), t)));
                }
                if &*node.kind == "Widget" {
                    self.widget_preview(owner, &mut n);
                }
                styled(&mut n);
                self.theme.apply(&mut n.props, self.dark);
                if &*node.kind == "Image" {
                    let source = n.props.remove("source");
                    n.props.extend(
                        self.scheme_source(source)
                            .map(|s| ("source".to_string(), s)),
                    );
                }
                if &*node.kind == "RichText" {
                    // A column of the article's views (ADR-040).
                    n.kind = "Column".into();
                    n.props.entry("gap".into()).or_insert(Prop::Num(14.0));
                    n.children = self.rich_children(&node, &n.props);
                    parts.push(Part::Rich(node.clone()));
                }
                if &*node.kind == "Picker" {
                    self.picker(&node, &mut n);
                    n.subs.picker = Some(node.clone());
                }
                if &*node.kind == "Map" {
                    self.map_view(&node, &mut n);
                    n.subs.map = Some(node.clone());
                }
                if let (Some(items), Some(row)) = (items, row) {
                    parts.push(Part::Rows {
                        items: items.clone(),
                        row: row.clone(),
                        path: path.to_string(),
                        sections: sections.clone(),
                    });
                    if self.virtual_lists {
                        // Rows come later, one by one, through `bind_row`.
                        for (k, p) in self.list_shape(&items, sections.as_ref()) {
                            n.props.insert(k.into(), p);
                        }
                        n.handlers.push(("items", items));
                        n.handlers.push(("row", row));
                        n.handlers.push(("owner", Value::Instance(owner)));
                        n.handlers.push(("path", Value::str(path)));
                    } else {
                        // Swipe actions find their item through it.
                        n.handlers.push(("items", items.clone()));
                        self.list_rows(items, row, sections, owner, path, &mut n);
                    }
                }
                last_menu(&mut n.children);
                if !parts.is_empty() {
                    n.subs.region = Some(Region { owner, parts });
                }
                out.push(n);
            }
            Value::Ui(r) => {
                let kind = twila_ui_proto::ui_kind(&self.vm.module.program.ui(r.ui).name);
                let inst = self.component(&r, owner, path);
                let mut n = RNode::new(kind.clone(), format!("{path}:c"));
                n.subs.region = Some(Region {
                    owner: inst,
                    parts: vec![Part::View(inst)],
                });
                // `on tap`, `on drag(d)`...: the host listens for those.
                let mut heard = Vec::new();
                for g in GESTURES {
                    if let Some(h) = self.vm.module.program.ui(r.ui).handler(g) {
                        n.handlers
                            .push((g, Value::Bound(h, Rc::new(Value::Instance(inst)))));
                        heard.push(g);
                    }
                }
                if !heard.is_empty() {
                    n.props
                        .insert("gestures".into(), Prop::Str(heard.join(" ")));
                }
                // View arguments where it's used: `Trash(says: "Delete")`.
                let vm = self.vm.clone();
                for (name, val) in &r.props {
                    match val {
                        Value::Closure(c) if vm.module.program.func(c.func).spot => {
                            match vm.call(val, Vec::new(), self) {
                                Ok(v) => {
                                    if let Some(p) = view_prop(&vm, &kind, &v) {
                                        n.props.insert(name.to_string(), p);
                                    }
                                }
                                Err(c) => self.inline_crash(c, &mut n.children),
                            }
                            n.subs.spots.push((name.to_string(), val.clone()));
                        }
                        v => {
                            if let Some(p) = view_prop(&vm, &kind, v) {
                                n.props.insert(name.to_string(), p);
                            }
                        }
                    }
                }
                self.render_instance(inst, &mut n);
                out.push(n);
            }
            Value::Unit | Value::None => {}
            other => {
                let mut n = RNode::new("Text", format!("text{path}"));
                n.props.insert("value".into(), Prop::Str(other.to_string()));
                out.push(n);
            }
        }
    }

    /// The component (or embedded game) `r` at `path` in `owner`'s view:
    /// the one already there, or a new one.
    fn component(&mut self, r: &UiRef, owner: InstanceId, path: &str) -> InstanceId {
        let name = &self.vm.module.program.ui(r.ui).name;
        let key = format!("{path}:{name}");
        let existing = self.instances[&owner].components.get(&key).copied();
        match existing {
            Some(c) if self.instances.get(&c).is_some_and(|i| i.ui == r.ui) => {
                let i = self.instances.get_mut(&c).expect("checked above");
                if i.params != r.args {
                    i.params = r.args.clone();
                    invalidate(&mut self.instances);
                }
                c
            }
            _ => {
                let screen = self.instances[&owner].screen;
                let c = self.create(r.ui, r.args.clone(), Some(screen));
                self.instances
                    .get_mut(&owner)
                    .expect("rendering it")
                    .components
                    .insert(key, c);
                self.appear(c);
                c
            }
        }
    }

    /// What a native list needs to know of its items: how many, and the
    /// key of the first (`head`), so it can tell items added at the end
    /// from older ones loaded above.
    ///
    /// `sections`: where each run of items with the same section title
    /// starts, one `index<TAB>title` a line.
    fn list_shape(&mut self, items: &Value, sections: Option<&Value>) -> Vec<(&'static str, Prop)> {
        let vm = self.vm.clone();
        let list = match vm.deref(items.clone(), self) {
            Ok(Value::List(l)) => l,
            _ => Rc::new(Vec::new()),
        };
        let mut out = vec![("count", Prop::Num(list.len() as f64))];
        if let Some(k) = list.first().and_then(|f| vm.row_key(f)) {
            out.push(("head", Prop::Str(k)));
        }
        if let Some(f) = sections {
            let starts = self.section_starts(&list, f);
            let lines: Vec<String> = starts.iter().map(|(i, t)| format!("{i}\t{t}")).collect();
            out.push(("sections", Prop::Str(lines.join("\n"))));
        }
        out
    }

    /// Each run of items whose section title (`f(item)`) is the same: where
    /// it starts, and the title.
    fn section_starts(&mut self, list: &[Value], f: &Value) -> Vec<(usize, String)> {
        let vm = self.vm.clone();
        let mut out: Vec<(usize, String)> = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let title = match vm.call(f, vec![item.clone()], self) {
                Ok(v) => v.to_string(),
                Err(c) => format!("{c}"),
            };
            if out.last().is_none_or(|(_, t)| *t != title) {
                out.push((i, title));
            }
        }
        out
    }

    fn list_rows(
        &mut self,
        items: Value,
        row: Value,
        sections: Option<Value>,
        owner: InstanceId,
        path: &str,
        n: &mut RNode,
    ) {
        let vm = self.vm.clone();
        let list = match vm.deref(items.clone(), self) {
            Ok(Value::List(l)) => l,
            Ok(_) => return,
            Err(c) => return self.inline_crash(c, &mut n.children),
        };
        let starts = match &sections {
            Some(f) => self.section_starts(&list, f),
            None => Vec::new(),
        };
        let mut next = starts.iter().peekable();
        for (i, item) in list.iter().enumerate() {
            // A section's title goes above its first row.
            if let Some((_, title)) = next.next_if(|(at, _)| *at == i) {
                let mut h = RNode::new("SectionHeader", format!("section:{i}:{title}"));
                h.props.insert("title".into(), Prop::Str(title.clone()));
                n.children.push(h);
            }
            let cell = self.row(&items, item, i, &row, owner, path);
            n.children.push(cell);
        }
    }

    /// Row `i` of a list, as a `Cell`.
    fn row(
        &mut self,
        items: &Value,
        item: &Value,
        i: usize,
        row: &Value,
        owner: InstanceId,
        path: &str,
    ) -> RNode {
        let vm = self.vm.clone();
        let key = vm.row_key(item).unwrap_or_else(|| i.to_string());
        let arg = match items {
            Value::Binding(b) => {
                let mut b = (**b).clone();
                b.path.push(Seg::Index(Value::Int(i as i64)));
                Value::Binding(Rc::new(b))
            }
            _ => item.clone(),
        };
        let mut cell = RNode::new("Cell", format!("row:{key}"));
        let at = format!("{path}/row:{key}");
        match vm.call(row, vec![arg], self) {
            Ok(v) => self.expand(v, owner, &at, &mut cell.children),
            Err(c) => self.inline_crash(c, &mut cell.children),
        }
        // Components inside are told apart by the item's key, but the nodes
        // only need keys unique among their siblings: without the item's key,
        // a recycled cell patches into another item's row.
        fn unkey(n: &mut RNode, at: &str) {
            for c in &mut n.children {
                c.key = c.key.replace(at, "/row");
                unkey(c, at);
            }
        }
        unkey(&mut cell, &at);
        cell
    }

    /// Render row `index` of the virtual list `list` for the host: into
    /// `recycled` (a cell it bound before, now reused) when given, else
    /// into new nodes. Gives the cell's root; the ops go out with the next
    /// [`Runtime::take_ops`].
    pub fn bind_row(
        &mut self,
        list: NodeId,
        index: usize,
        recycled: Option<NodeId>,
    ) -> Option<NodeId> {
        let inputs = self.row_inputs(list, index)?;
        let cell = self.draw_row(&inputs, index);
        if let Some(c) = recycled {
            self.drawn_from.remove(&c);
        }
        let old = recycled.and_then(|c| self.bound.remove(&c));
        let mut ops = Vec::new();
        let mut d = Differ {
            next_id: &mut self.next_node,
            ops: &mut ops,
            handlers: &mut self.handlers,
            subs: &mut self.subs,
        };
        let m = match old {
            Some((_, _, m)) if m.kind == cell.kind => d.patch(m, cell),
            _ => d.mount(cell),
        };
        let id = m.id;
        self.bound.insert(id, (list, index, m));
        self.drawn_from.insert(id, inputs);
        self.ops.extend(ops);
        Some(id)
    }

    /// The row of native list `list` that shows `text` (exactly, else as
    /// part of a label), bound or not: a driven tap scrolls to it, as a
    /// person would before tapping.
    pub fn find_row(&mut self, list: NodeId, text: &str) -> Option<usize> {
        let items = self.handler(list, "items")?;
        let vm = self.vm.clone();
        let count = match vm.deref(items, self) {
            Ok(Value::List(l)) => l.len(),
            _ => return None,
        };
        fn shows(n: &RNode, text: &str, exact: bool) -> bool {
            n.props.values().any(|p| match p {
                Prop::Str(s) => {
                    if exact {
                        s == text
                    } else {
                        s.contains(text)
                    }
                }
                _ => false,
            }) || n.children.iter().any(|c| shows(c, text, exact))
        }
        let rows: Vec<RNode> = (0..count)
            .filter_map(|i| self.render_row(list, i))
            .collect();
        [true, false]
            .into_iter()
            .find_map(|exact| rows.iter().position(|r| shows(r, text, exact)))
    }

    fn render_row(&mut self, list: NodeId, index: usize) -> Option<RNode> {
        let inputs = self.row_inputs(list, index)?;
        Some(self.draw_row(&inputs, index))
    }

    /// What row `index` of native list `list` is drawn from now; `None`
    /// past the end, or when the list is gone.
    fn row_inputs(&mut self, list: NodeId, index: usize) -> Option<RowInputs> {
        let items = self.handler(list, "items")?;
        let row = self.handler(list, "row")?;
        let Some(Value::Instance(owner)) = self.handler(list, "owner") else {
            return None;
        };
        let path = self
            .handler(list, "path")
            .and_then(|p| p.as_str().map(String::from))
            .unwrap_or_default();
        let vm = self.vm.clone();
        let item = match vm.deref(items.clone(), self) {
            Ok(Value::List(l)) => l.get(index)?.clone(),
            _ => return None,
        };
        Some(RowInputs {
            items,
            item,
            row,
            owner,
            path,
        })
    }

    fn draw_row(&mut self, r: &RowInputs, index: usize) -> RNode {
        // A row reading the clock marks its screen as showing the time.
        self.drawing += 1;
        let row = self.row(&r.items, &r.item, index, &r.row, r.owner, &r.path);
        self.drawing -= 1;
        row
    }

    /// Cells a native list holds, with their list: the host lays them out
    /// at the list's width.
    /// The cells bound to `list` and the row each shows.
    pub fn bound_rows(&self, list: NodeId) -> Vec<(NodeId, usize)> {
        self.bound
            .iter()
            .filter(|(_, (l, _, _))| *l == list)
            .map(|(c, (_, i, _))| (*c, *i))
            .collect()
    }

    /// The native list a bound cell is in: a cell has no parent in the
    /// tree, so what holds it is found here.
    pub fn cell_list(&self, cell: NodeId) -> Option<NodeId> {
        self.bound.get(&cell).map(|(l, _, _)| *l)
    }

    pub fn bound_cells(&self) -> Vec<(NodeId, NodeId)> {
        self.bound.iter().map(|(c, (l, _, _))| (*c, *l)).collect()
    }

    /// Re-render the rows native lists hold, so what they show stays
    /// current; drop those whose list is gone. In an update (`up`), a row
    /// drawn from what it shows now is brought up to date by its plans.
    fn rerender_bound(&mut self, mut up: Option<&mut Update>) {
        let cells: Vec<(NodeId, NodeId, usize)> = self
            .bound
            .iter()
            .map(|(c, (l, i, _))| (*c, *l, *i))
            .collect();
        for (cell, list, index) in cells {
            // Past the end of a shorter list, or the list is gone: the host
            // stops showing it; keep it for reuse.
            let Some(inputs) = self.row_inputs(list, index) else {
                continue;
            };
            if let Some(up) = up.as_deref_mut()
                && self.drawn_from.get(&cell).is_some_and(|d| d.same(&inputs))
            {
                if let Some((l, i, m)) = self.bound.remove(&cell) {
                    let m = self.refresh(m, up);
                    self.bound.insert(cell, (l, i, m));
                }
                continue;
            }
            let n = self.draw_row(&inputs, index);
            self.drawn_from.insert(cell, inputs);
            let Some((l, i, m)) = self.bound.remove(&cell) else {
                continue;
            };
            let mut ops = Vec::new();
            let mut d = Differ {
                next_id: &mut self.next_node,
                ops: &mut ops,
                handlers: &mut self.handlers,
                subs: &mut self.subs,
            };
            let m = d.patch(m, n);
            self.bound.insert(cell, (l, i, m));
            self.ops.extend(ops);
        }
    }

    fn inline_crash(&mut self, c: Crash, out: &mut Vec<RNode>) {
        self.log.push(format!("crash: {c}"));
        self.report(&c);
        let n = self.crash_node(&c);
        out.push(n);
    }

    // ------------------------------------------------------------ navigation

    fn leave(&mut self, screen: InstanceId) {
        let ui = self.instances.get(&screen).map(|i| i.ui);
        if let Some(h) = ui.and_then(|u| self.vm.module.program.ui(u).handler("disappear")) {
            let vm = self.vm.clone();
            if let Err(c) = vm.call_fn(h, vec![Value::Instance(screen)], self) {
                self.log.push(format!("crash: {c}"));
            }
        }
        // The screen and everything it owns goes, and so do its tasks.
        self.instances.retain(|_, i| i.screen != screen);
        self.tasks.retain(|_, t| t.screen != screen);
        // A question whose screen closed goes with it.
        if let Some((id, _)) = &self.asking
            && !self.tasks.contains_key(id)
        {
            self.asking = None;
        }
        self.drop_calls();
        self.drop_streams();
        self.shown_as.remove(&screen);
        self.tabbed.remove(&screen);
        self.fresh.remove(&screen);
        // Closed without `back with`: the `await go` that opened it gets `none`.
        if let Some(wait) = self.waits.remove(&screen) {
            self.results.push((wait, Value::None));
        }
        self.drop_games();
    }
}

pub(crate) fn is_fn(v: &Value) -> bool {
    matches!(
        v,
        Value::Closure(_) | Value::Bound(..) | Value::KeyPath(_) | Value::BuiltinFn(..)
    )
}

/// The `presentation:` and `transition:` of the first `Screen` in a
/// screen's tree.
/// A question with two buttons: before leaving (`Discard` goes back, `Keep
/// editing` stays), or `confirm(...)`. Hosts show it as their own dialog.
fn confirm_node(key: &str, text: &str, buttons: [(&str, &str, &str); 2]) -> RNode {
    let mut c = RNode::new("Confirm", key.into());
    c.props.insert("title".into(), Prop::Str(text.into()));
    for (label, then, style) in buttons {
        let mut b = RNode::new("Button", format!("{key}/{then}"));
        b.props.insert("label".into(), Prop::Str(label.into()));
        b.props.insert("style".into(), Prop::Token(style.into()));
        b.handlers.push(("tap", Value::Token(then.into())));
        c.children.push(b);
    }
    c
}

/// A screen's `Screen(presentation:, transition:, expands:)`.
fn screen_style(n: &RNode) -> (Option<String>, Option<String>, bool) {
    if n.kind == "Screen" {
        let tok = |k: &str| match n.props.get(k) {
            Some(Prop::Token(t)) => Some(t.clone()),
            _ => None,
        };
        let expands = matches!(n.props.get("expands"), Some(Prop::Bool(true)));
        return (tok("presentation"), tok("transition"), expands);
    }
    n.children
        .iter()
        .map(screen_style)
        .find(|s| s.0.is_some() || s.1.is_some() || s.2)
        .unwrap_or((None, None, false))
}

/// What a host can show of a view's argument. A native view (`+Name`) also
/// takes records, lists and cases, as JSON (ADR-017).
/// A `Location`'s latitude and longitude.
fn location(v: &Value) -> (f64, f64) {
    match v {
        Value::Object(o) => {
            let o = o.borrow();
            let f = |k| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            (f("latitude"), f("longitude"))
        }
        _ => (0.0, 0.0),
    }
}

/// A `Pin`'s title, location and subtitle.
fn pin_parts(v: &Value) -> (String, Value, Option<String>) {
    match v {
        Value::Object(o) => {
            let o = o.borrow();
            let text = |k| match o.get(k) {
                Some(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            };
            (
                text("title").unwrap_or_default(),
                o.get("location").cloned().unwrap_or(Value::None),
                text("subtitle"),
            )
        }
        _ => (v.to_string(), Value::None, None),
    }
}

fn view_prop(vm: &Vm, kind: &str, v: &Value) -> Option<Prop> {
    match v {
        Value::Case(..)
        | Value::Record(..)
        | Value::Entity(..)
        | Value::List(_)
        | Value::Map(_)
        | Value::Set(_)
            if kind.starts_with('+') =>
        {
            Some(Prop::Str(twila_vm::json::encode(vm, v)))
        }
        // A chart's values and labels: one per line (ADR-042).
        Value::List(items) if kind == "Chart" => Some(Prop::Str(
            items
                .iter()
                .map(|i| match i {
                    Value::Float(x) => format!("{x}"),
                    Value::Int(n) => n.to_string(),
                    other => other.to_string().replace('\n', " "),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        // A path's points: "x y", one per line.
        Value::List(items) if kind == "Path" => Some(Prop::Str(
            items
                .iter()
                .filter_map(|i| match i {
                    Value::Point(x, y) => Some(format!("{x} {y}")),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        // Nothing picked.
        Value::None if kind == "Chart" => Some(Prop::Num(-1.0)),
        // A web page's request headers: `Name: value`, one a line.
        Value::Map(m) if kind == "WebView" => Some(Prop::Str(
            m.iter()
                .map(|(k, v)| format!("{k}: {v}").replace(['\n', '\r'], " "))
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        // A widget's sizes: their names, between spaces (ADR-045).
        Value::List(items) if kind == "Widget" => Some(Prop::Str(
            items
                .iter()
                .map(|i| match i {
                    Value::Token(t) => t.to_string(),
                    other => other.to_string().trim_start_matches('.').to_string(),
                })
                .collect::<Vec<_>>()
                .join(" "),
        )),
        _ => prop(v),
    }
}

/// What a host can show of a value.
/// A view's own look, under what the app sets: a `Badge` is a small pill
/// in the theme's main color, a `Link` is text in it, a `Chart` or a
/// `Progress` is drawn in it, a `QRCode` is black on white.
fn styled(n: &mut RNode) {
    let own: Vec<(&str, Prop)> = match n.kind.as_str() {
        "Badge" => vec![
            ("background", Prop::Token("primary".into())),
            ("color", Prop::Token("onPrimary".into())),
            ("radius", Prop::Num(10.0)),
            ("fontSize", Prop::Num(12.0)),
        ],
        "Link" | "Chart" | "Progress" => vec![("color", Prop::Token("primary".into()))],
        // Black on white in dark mode too: every scanner reads it.
        "QRCode" => vec![
            ("color", Prop::Color("#000000".into())),
            ("background", Prop::Color("#FFFFFF".into())),
        ],
        _ => return,
    };
    for (k, v) in own {
        n.props.entry(k.to_string()).or_insert(v);
    }
    if n.kind == "Badge" && !n.props.contains_key("style") {
        n.props
            .entry("fontWeight".into())
            .or_insert_with(|| Prop::Str("semibold".into()));
    }
}

fn prop(v: &Value) -> Option<Prop> {
    Some(match v {
        Value::Str(s) | Value::Id(s) => Prop::Str(s.to_string()),
        Value::Int(n) => Prop::Num(*n as f64),
        Value::Float(x) => Prop::Num(*x),
        Value::Bool(b) => Prop::Bool(*b),
        Value::Color(c) => Prop::Color(c.to_string()),
        Value::Token(t) => Prop::Token(t.to_string()),
        Value::Point(x, y) => Prop::Point(*x, *y),
        Value::Money(..) | Value::Date(_) | Value::Duration(_) => Prop::Str(v.to_string()),
        Value::Range(..) => Prop::Str(v.to_string()),
        _ => return None,
    })
}

impl Runtime {
    /// `path` is a relative one, inside the app's folder.
    fn inside(&self, path: &str) -> Result<(), String> {
        let inside = !path.is_empty()
            && std::path::Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        if inside {
            Ok(())
        } else {
            Err(format!(
                "\"{path}\" isn't inside the app's folder: use a relative path like \"notes/today.txt\""
            ))
        }
    }

    /// `files.read(path)` / `files.write(path, text)`, inside the app's folder.
    /// `files.delete` with a full path: `pictures/x.png` and its like,
    /// beside the app's `files` folder. iOS moves the app's folder when it
    /// updates, so an old path is looked for in today's.
    fn delete_own(&self, path: &std::path::Path) -> Result<Value, String> {
        let shown = path.display().to_string();
        let Some(root) = self.files_dir.as_ref().and_then(|d| d.parent()) else {
            return Ok(Value::Unit);
        };
        let up = path.components().any(|c| c.as_os_str() == "..");
        if !up && path.starts_with(root) {
            return removed(path, &shown);
        }
        let mut last = path.iter().rev();
        match (last.next(), last.next().and_then(|f| f.to_str())) {
            (Some(name), Some(folder @ ("pictures" | "photos" | "videos" | "picked"))) if !up => {
                removed(&root.join(folder).join(name), &shown)
            }
            _ => Err(format!("\"{shown}\" isn't in the app's folder")),
        }
    }

    fn file(&mut self, op: &str, path: &str, text: String) -> Result<Value, String> {
        let rel = std::path::Path::new(path);
        // A full path the phone gave: a picked file, a photo.
        if op == "read" && rel.is_absolute() {
            return std::fs::read_to_string(rel)
                .map(|t| Value::str(&t))
                .map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => format!("there's no file \"{path}\""),
                    _ => format!("couldn't read \"{path}\": {e}"),
                });
        }
        // A picture or photo the app made: only ever one in its own folder.
        if op == "delete" && rel.is_absolute() {
            return self.delete_own(rel);
        }
        self.inside(path)?;
        let Some(dir) = &self.files_dir else {
            return match op {
                "delete" => {
                    self.mem_files.remove(path);
                    Ok(Value::Unit)
                }
                "read" => self
                    .mem_files
                    .get(path)
                    .map(|t| Value::str(t))
                    .ok_or_else(|| format!("there's no file \"{path}\"")),
                _ => {
                    self.mem_files.insert(path.to_string(), text);
                    Ok(Value::Unit)
                }
            };
        };
        let full = dir.join(rel);
        match op {
            "delete" => removed(&full, path),
            "read" => std::fs::read_to_string(&full)
                .map(|t| Value::str(&t))
                .map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => format!("there's no file \"{path}\""),
                    _ => format!("couldn't read \"{path}\": {e}"),
                }),
            _ => {
                // Whole or not at all: a crash mid-write leaves the old file.
                let write = || -> std::io::Result<()> {
                    if let Some(parent) = full.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let tmp = full.with_extension("twila-tmp");
                    std::fs::write(&tmp, text.as_bytes())?;
                    std::fs::rename(&tmp, &full)
                };
                write()
                    .map(|()| Value::Unit)
                    .map_err(|e| format!("couldn't write \"{path}\": {e}"))
            }
        }
    }
}

/// State changed: every `derived` recomputes on its next read.
/// What an update has found so far.
/// What a native list's row is drawn from (see [`Runtime::bind_row`]).
struct RowInputs {
    items: Value,
    item: Value,
    row: Value,
    owner: InstanceId,
    path: String,
}

impl RowInputs {
    /// Drawing the row again would draw what it shows: the same item, by
    /// the same code, and nothing in them changed in place.
    fn same(&self, now: &RowInputs) -> bool {
        // A list given as a value (not `$items`) is only read for this
        // row's item; a binding is where the row's controls write.
        let items = match (&self.items, &now.items) {
            (Value::Binding(_), _) | (_, Value::Binding(_)) => self.items.same(&now.items),
            _ => true,
        };
        items
            && self.owner == now.owner
            && self.path == now.path
            && self.item.same(&now.item)
            && self.row.same(&now.row)
            && now.item.frozen()
            && now.row.frozen()
    }
}

struct Update {
    changed: HashSet<(InstanceId, u32)>,
    /// Nothing crashed.
    ok: bool,
    /// A list may have changed: re-render the rows native lists hold.
    rows: bool,
}

/// Whether mounted `m` looks like `n`: kinds, keys, properties, children.
fn same(m: &Mounted, n: &RNode, at: &str) -> Result<(), String> {
    let at = format!("{at}/{}", m.kind);
    if m.kind != n.kind || m.key != n.key {
        return Err(format!(
            "{at}: {} `{}` became {} `{}`",
            m.kind, m.key, n.kind, n.key
        ));
    }
    if m.props != n.props {
        return Err(format!("{at}: {:?} should be {:?}", m.props, n.props));
    }
    if m.children.len() != n.children.len() {
        return Err(format!(
            "{at}: {} children should be {}",
            m.children.len(),
            n.children.len()
        ));
    }
    for (a, b) in m.children.iter().zip(&n.children) {
        same(a, b, &at)?;
    }
    Ok(())
}

/// Reading or setting what a closed screen held.
const GONE: &str = "this screen is gone";

/// How often views that read the clock draw again, in seconds: "just now"
/// becomes "1 min ago" at most this late, and the phone wakes no more often.
const CLOCK_TICK: f64 = 60.0;

impl Runtime {
    /// A `state` has a new value: what shows it is drawn again, and it's
    /// saved if it's `stored`.
    fn member_changed(&mut self, inst: InstanceId, k: u32) {
        self.changed.insert((inst, k));
        if self.stored_key(inst, k).is_some() {
            self.unsaved.insert((inst, k));
        }
        invalidate(&mut self.instances);
        self.dirty = true;
    }
}

fn invalidate(instances: &mut HashMap<InstanceId, Instance>) {
    for i in instances.values_mut() {
        for s in &mut i.slots {
            if let Slot::Derived(c) = s {
                *c = None;
            }
        }
    }
}

impl Host for Runtime {
    #[cfg(feature = "debug")]
    fn peek(&mut self, inst: InstanceId) -> Option<(UiId, Vec<Value>, Vec<Option<Value>>)> {
        let i = self.instances.get(&inst)?;
        let slots = i.slots.iter().map(|s| match s {
            Slot::Value(v) | Slot::Derived(Some(v)) => Some(v.clone()),
            _ => None,
        });
        Some((i.ui, i.params.clone(), slots.collect()))
    }

    fn member(&mut self, vm: &Vm, inst: InstanceId, k: u32) -> twila_vm::Result<Value> {
        let i = self.instances.get(&inst).ok_or_else(|| Crash::new(GONE))?;
        let def = vm.module.program.ui(i.ui);
        match (&i.slots[k as usize], &def.members[k as usize]) {
            (Slot::Value(v), _) => Ok(v.clone()),
            (Slot::Derived(Some(v)), _) => Ok(v.clone()),
            (Slot::Derived(None), UiMember::Derived { compute, name }) => {
                if !self.computing.insert((inst, k)) {
                    return Err(Crash::new(format!("`{name}` depends on itself")));
                }
                let compute = *compute;
                self.derived_runs += 1;
                let r = vm.call_fn(compute, vec![Value::Instance(inst)], self);
                self.computing.remove(&(inst, k));
                let v = r?;
                if let Some(i) = self.instances.get_mut(&inst) {
                    i.slots[k as usize] = Slot::Derived(Some(v.clone()));
                }
                Ok(v)
            }
            (Slot::Fresh, member) => {
                let (init, stored_key, secure) = match member {
                    UiMember::State {
                        init,
                        stored,
                        secure,
                        name,
                        ..
                    } => (
                        *init,
                        stored.then(|| format!("{}.{name}", def.name)),
                        *secure,
                    ),
                    UiMember::Let { init, .. } => (Some(*init), None, false),
                    _ => (None, None, false),
                };
                let saved = stored_key.as_ref().and_then(|key| {
                    let text = if secure {
                        self.secure_get(key)
                    } else {
                        self.storage.get(key)
                    };
                    Some((key, text?))
                });
                let restored = saved.as_ref().and_then(|(key, text)| {
                    let p = &vm.module.program;
                    let v = persist::decode_filling(p, text, &mut |f| match f.default {
                        Some(d) => vm.call_fn(d, Vec::new(), self).ok(),
                        None if matches!(
                            f.shape,
                            twila_vm::mir::Shape::Optional(_) | twila_vm::mir::Shape::Any
                        ) =>
                        {
                            Some(Value::None)
                        }
                        None => None,
                    });
                    if v.is_none() {
                        // The type changed in a way old data can't follow.
                        self.log.push(format!(
                            "warning: stored `{key}` doesn't fit its type any more; it starts from its initial value"
                        ));
                    }
                    v
                });
                let v = match (restored, init) {
                    (Some(v), _) => v,
                    (None, Some(f)) => vm.call_fn(f, vec![Value::Instance(inst)], self)?,
                    (None, None) => Value::None,
                };
                if let Some(i) = self.instances.get_mut(&inst) {
                    i.slots[k as usize] = Slot::Value(v.clone());
                }
                Ok(v)
            }
            _ => Err(Crash::new("not a value")),
        }
    }

    fn set_member(&mut self, vm: &Vm, inst: InstanceId, k: u32, v: Value) -> twila_vm::Result<()> {
        // Its screen closed, or an `if` took the component away, while a task
        // of it waited: there's nothing left to show it.
        if !self.instances.contains_key(&inst) {
            return Ok(());
        }
        // Make sure it has its first value (and stored state is restored).
        let old = self.member(vm, inst, k)?;
        if old.same(&v) && !matches!(v, Value::Entity(..) | Value::Object(_)) {
            return Ok(());
        }
        let i = self
            .instances
            .get_mut(&inst)
            .ok_or_else(|| Crash::new(GONE))?;
        i.slots[k as usize] = Slot::Value(v);
        self.member_changed(inst, k);
        Ok(())
    }

    fn lend_member(&mut self, vm: &Vm, inst: InstanceId, k: u32) -> twila_vm::Result<Value> {
        let v = self.member(vm, inst, k)?;
        if let Some(i) = self.instances.get_mut(&inst)
            && let Slot::Value(held) = &mut i.slots[k as usize]
        {
            *held = Value::Unit;
        }
        Ok(v)
    }

    fn give_member(
        &mut self,
        _: &Vm,
        inst: InstanceId,
        k: u32,
        v: Value,
        changed: bool,
    ) -> twila_vm::Result<()> {
        if let Some(i) = self.instances.get_mut(&inst) {
            i.slots[k as usize] = Slot::Value(v);
            if changed {
                self.member_changed(inst, k);
            }
        }
        Ok(())
    }

    fn ui_param(&mut self, inst: InstanceId, k: u32) -> twila_vm::Result<Value> {
        self.instances
            .get(&inst)
            .and_then(|i| i.params.get(k as usize).cloned())
            .ok_or_else(|| Crash::new(GONE))
    }

    fn app(&mut self) -> twila_vm::Result<Value> {
        self.app
            .map(Value::Instance)
            .ok_or_else(|| Crash::new("there's no app"))
    }

    fn nav(&mut self, nav: Nav, ops: Vec<Value>) -> twila_vm::Result<Value> {
        let mut ops = ops.into_iter();
        let target = |v: Option<Value>, what: &str| match v {
            Some(Value::Ui(r)) => Ok(r),
            Some(v) => Err(Crash::new(format!("can't go to {}", v.kind()))),
            None => Err(Crash::new(format!("`{what}` needs a screen"))),
        };
        let mut answer = Value::Unit;
        match nav {
            Nav::Go | Nav::GoWait => {
                let r = target(ops.next(), "go")?;
                let id = self.create(r.ui, r.args.clone(), None);
                if let Some(how) = ops.next().as_ref().and_then(|h| self.case_name(h)) {
                    self.shown_as.insert(id, how);
                }
                if nav == Nav::GoWait {
                    // Filled when the screen closes (see `leave`).
                    self.next_pending += 1;
                    let wait = self.next_pending;
                    self.waits.insert(id, wait);
                    answer = Value::Pending(wait);
                }
                // Inside the tab showing, unless something covers its bar
                // (or it turns out not to be pushed: see `build`).
                let pushed = self.shown_as.get(&id).is_none_or(|h| h == "push");
                if pushed && self.joins_tab() {
                    self.tabbed.insert(id);
                    self.fresh.insert(id);
                }
                self.screens.push(id);
                self.appear(id);
            }
            Nav::Replace => {
                let r = target(ops.next(), "replace")?;
                let mut tabbed = false;
                if let Some(old) = self.screens.pop() {
                    tabbed = self.tabbed.contains(&old);
                    if Some(old) != self.app {
                        self.leave(old);
                    }
                }
                // A new first screen: the old one's tabs and their stacks go.
                if self.screens.is_empty() {
                    self.drop_tabs();
                }
                let id = self.create(r.ui, r.args.clone(), None);
                if tabbed {
                    self.tabbed.insert(id);
                    self.fresh.insert(id);
                }
                self.screens.push(id);
                self.appear(id);
            }
            Nav::Back => {
                if self.screens.len() > 1
                    && let Some(old) = self.screens.pop()
                {
                    // `back with value`: the `await go` that opened it gets it.
                    if let Some(v) = ops.next()
                        && let Some(wait) = self.waits.remove(&old)
                    {
                        self.results.push((wait, v));
                    }
                    self.leave(old);
                }
            }
        }
        self.dirty = true;
        Ok(answer)
    }

    fn back_to(&mut self, ui: UiId) -> twila_vm::Result<()> {
        while self.screens.len() > 1 {
            let top = *self.screens.last().expect("checked");
            if self.instances.get(&top).is_some_and(|i| i.ui == ui) {
                break;
            }
            self.screens.pop();
            self.leave(top);
        }
        self.dirty = true;
        Ok(())
    }

    fn global(&mut self, name: &str) -> Option<Value> {
        match name {
            "input" => Some(self.input()),
            _ => None,
        }
    }

    fn call(
        &mut self,
        vm: &Vm,
        module: &str,
        name: &str,
        args: &[Value],
    ) -> Option<twila_vm::Result<Value>> {
        let text = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        if let Some(def) = vm.module.program.native(module, name).cloned() {
            return Some(self.native_call(vm, &def, args));
        }
        // A view that reads the clock draws again as time passes.
        if (module, name) == ("date", "now") && self.drawing > 0 {
            self.clock_shown = true;
        }
        match (module, name) {
            ("auth", name) => Some(self.auth_call(name, args)),
            ("browser", name) => Some(self.browser_call(name, args)),
            ("pay", name) => Some(self.pay_call(name, args)),
            // Bluetooth Low Energy (ADR-056).
            ("bluetooth", name) => Some(self.bluetooth_call(name, args)),
            // `Link.parse(text)`: its parts, as `on open(link)` gives them.
            ("link", "parse") => Some(Ok(link(&text(0)))),
            ("http", "client") => Some(Ok(self.http_client(args))),
            ("http", "socket") => Some(Ok(self.open_stream(true, None, args))),
            ("http", "events") => Some(Ok(self.open_stream(false, None, args))),
            ("http", "queued") => Some(Ok(Value::Int(self.queue.len() as i64))),
            ("http", name) => Some(self.http_call(vm, None, name, args)),
            ("HttpClient", "events") => match args.first() {
                Some(Value::Object(c)) => {
                    Some(Ok(self.open_stream(false, Some(c.clone()), &args[1..])))
                }
                _ => None,
            },
            ("Socket" | "EventStream", name) => match args.first() {
                Some(Value::Object(o)) => Some(self.stream_method(&o.clone(), name, &args[1..])),
                _ => None,
            },
            // The phone has a connection; views that ask draw again when
            // it comes or goes.
            ("device", "online") => Some(Ok(Value::Bool(!self.is_offline()))),
            // A test that moved the clock on moves the date with it.
            ("date", "now") if self.skipped > 0.0 || self.clock.is_some() => {
                let now = self.clock.unwrap_or_else(|| {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0.0, |d| d.as_secs_f64())
                });
                Some(Ok(Value::Date(now + self.skipped)))
            }
            ("HttpClient", name) => match args.first() {
                Some(Value::Object(c)) => {
                    Some(self.http_call(vm, Some(c.clone()), name, &args[1..]))
                }
                _ => None,
            },
            // The app's window; views that read it show again on a resize.
            ("device", "window") => {
                let (w, h) = self.window;
                Some(Ok(Object::value(
                    "Window",
                    vec![
                        ("width", Value::Float(w as f64)),
                        ("height", Value::Float(h as f64)),
                        // A size class: two panes fit from 600 points.
                        ("wide", Value::Bool(w >= 600.0)),
                        ("landscape", Value::Bool(w > h)),
                    ],
                )))
            }
            // `animate(.spring) { ... }`: run the change; the update it
            // makes goes to the host as one animation.
            // Long enough to read: 2 s, and a little more for each word.
            ("global", "toast") => {
                let message = match args.first() {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                let words = message.split_whitespace().count() as f64;
                self.toast = Some((message, self.clock() + (2.0 + words * 0.25).min(6.0)));
                self.full = true;
                self.dirty = true;
                Some(Ok(Value::Unit))
            }
            ("global", "confirm") => {
                let yes = text(1);
                let no = match args.get(2) {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => "Cancel".to_string(),
                };
                let red = matches!(args.get(3), Some(Value::Bool(true)));
                self.next_pending += 1;
                let id = self.next_pending;
                let style = if red { "destructive" } else { "primary" };
                let n = confirm_node(
                    &format!("ask{id}"),
                    &text(0),
                    [(&yes, "yes", style), (&no, "no", "cancel")],
                );
                // One question at a time: the newer one answers the older no.
                if let Some((old, _)) = self.asking.replace((id, n)) {
                    self.results.push((old, Value::Bool(false)));
                }
                self.full = true;
                self.dirty = true;
                Some(Ok(Value::Pending(id)))
            }
            ("global", "track") => {
                self.track(&text(0), args.get(1).cloned().unwrap_or(Value::Missing));
                Some(Ok(Value::Unit))
            }
            ("location", name @ ("watch" | "stopWatching" | "watching")) => {
                Some(self.region_call(name, args))
            }
            ("location", name @ ("watchVisits" | "stopWatchingVisits" | "watchingVisits")) => {
                Some(self.visits_call(name))
            }
            ("location", name @ ("watchStops" | "stopWatchingStops" | "watchingStops")) => {
                Some(self.stops_call(name, args))
            }
            ("appearance", name) => Some(self.appearance_call(name, args)),
            ("share", "image") => Some(self.share_view(args)),
            ("picture", "of") => Some(self.picture_of(args)),
            // Widgets and Live Activities are drawn here (ADR-045).
            ("widgets", name) => Some(self.widgets_call(name, args)),
            ("liveactivity", name) => Some(self.activity_call(name, args)),
            ("LiveActivity", name) => Some(self.activity_method(name, args)),
            ("flags", "enabled") => Some(Ok(Value::Bool(self.flag(&text(0))))),
            ("flags", "set") => {
                let values = hooks::flag_pairs(args.first().unwrap_or(&Value::Unit));
                self.set_flags(&values);
                Some(Ok(Value::Unit))
            }
            ("global", "log") => {
                self.log_line(&text(0));
                Some(Ok(Value::Unit))
            }
            ("global", "animate") => {
                let style = match args.first() {
                    Some(Value::Token(t)) => t.to_string(),
                    _ => "smooth".to_string(),
                };
                let duration = args.get(1).and_then(Value::as_f64).unwrap_or(0.0);
                let change = args.get(2).cloned().unwrap_or_default();
                self.animation = Some((style, duration as f32));
                Some(vm.call(&change, Vec::new(), self).map(|_| Value::Unit))
            }
            ("background", "run") if self.workers || self.pool.is_some() => {
                self.need_workers();
                self.next_pending += 1;
                let id = self.next_pending;
                let block = args.first().cloned().unwrap_or_default();
                let r = self
                    .pool
                    .as_ref()
                    .map(|p| p.run(id, &vm.module.program, &block));
                Some(match r {
                    Some(Err(e)) => Err(Crash::new(e)),
                    _ => Ok(Value::Pending(id)),
                })
            }
            ("time", "sleep") => {
                let s = args.first().and_then(Value::as_f64).unwrap_or(0.0);
                Some(Ok(self.pending(s, Timer::Sleep)))
            }
            ("files", op @ ("read" | "write" | "delete")) => {
                Some(Ok(match self.file(op, &text(0), text(1)) {
                    Ok(v) => v,
                    Err(m) => Value::Err(std::rc::Rc::new(twila_vm::Object::value(
                        "FileError",
                        vec![("message", Value::str(&m))],
                    ))),
                }))
            }
            ("table", op) => Some(self.table_call(vm, op, args)),
            ("storage", "clear") => {
                self.storage.clear();
                self.forget_tables();
                // Cached answers and queued writes were in it too.
                if !self.queue.is_empty() {
                    self.queue.clear();
                    self.redraw();
                }
                self.storage.commit();
                for key in self.secure_keys() {
                    self.secure_set(&key, None);
                }
                Some(Ok(Value::Unit))
            }
            ("sprite", "init") => {
                let size = self.image_size(&text(0));
                let (x, y) = match args.get(1) {
                    Some(Value::Point(x, y)) => (*x, *y),
                    _ => (0.0, 0.0),
                };
                let (w, h) = size.unwrap_or((32.0, 32.0));
                Some(Ok(Object::value(
                    "Sprite",
                    vec![
                        ("image", Value::str(&text(0))),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(w)),
                        ("height", Value::Float(h)),
                        ("rotation", Value::Float(0.0)),
                        ("alpha", Value::Float(1.0)),
                        ("visible", Value::Bool(true)),
                    ],
                )))
            }
            ("stage", "canvas") => {
                self.canvas_args = Some(args.to_vec());
                Some(Ok(Value::Unit))
            }
            _ => None,
        }
    }
}

/// A `Link` for `on open(link)`. Its `path` is what the link points at:
/// for `ridge://card/9967` the part after `://`, for
/// `https://ridge.example/card/9967` the part after the domain; without
/// slashes at either end, the `?` query or a `#`.
/// A view's `ContextMenu` goes after its children: layout and hosts
/// leave it out, so the others keep their places.
fn last_menu(children: &mut [RNode]) {
    if let Some(i) = children.iter().position(|c| &*c.kind == "ContextMenu") {
        children[i..].rotate_left(1);
    }
}

/// Takes the file at `full` away; one that isn't there is fine.
fn removed(full: &std::path::Path, shown: &str) -> Result<Value, String> {
    match std::fs::remove_file(full) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("couldn't delete \"{shown}\": {e}"))
        }
        _ => Ok(Value::Unit),
    }
}

/// The gestures a component can handle, as `on` handlers.
pub const GESTURES: [&str; 10] = [
    "tap",
    "doubleTap",
    "longPress",
    "swipe",
    "drag",
    "dragEnd",
    "pinch",
    "pinchEnd",
    "rotate",
    "rotateEnd",
];

/// What the person did to a component, past a tap.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    DoubleTap,
    LongPress,
    /// Which way, from how far it went: `(dx, dy)`.
    Swipe(f64, f64),
    /// A drag moving (`end` false) or let go: where the finger is, how
    /// far it went, how fast.
    Drag {
        end: bool,
        location: (f64, f64),
        translation: (f64, f64),
        velocity: (f64, f64),
    },
    /// Two fingers spreading or closing (`end` false), or lifted.
    Pinch {
        end: bool,
        scale: f64,
        velocity: f64,
    },
    /// Two fingers turning, in degrees clockwise, or lifted.
    Rotate {
        end: bool,
        angle: f64,
        velocity: f64,
    },
}

impl Gesture {
    /// From a host: `kind` 1 double tap, 2 long press, 3 swipe (dx, dy),
    /// 4 drag and 5 drag end (location, translation, velocity), 6 pinch
    /// and 7 pinch end (scale, velocity), 8 rotate and 9 rotate end
    /// (degrees, degrees per second).
    pub fn from_host(kind: u32, v: [f32; 6]) -> Option<Gesture> {
        let v = v.map(f64::from);
        Some(match kind {
            1 => Gesture::DoubleTap,
            2 => Gesture::LongPress,
            3 => Gesture::Swipe(v[0], v[1]),
            4 | 5 => Gesture::Drag {
                end: kind == 5,
                location: (v[0], v[1]),
                translation: (v[2], v[3]),
                velocity: (v[4], v[5]),
            },
            6 | 7 => Gesture::Pinch {
                end: kind == 7,
                scale: v[0],
                velocity: v[1],
            },
            8 | 9 => Gesture::Rotate {
                end: kind == 9,
                angle: v[0],
                velocity: v[1],
            },
            _ => return None,
        })
    }

    pub fn event(&self) -> &'static str {
        match self {
            Gesture::DoubleTap => "doubleTap",
            Gesture::LongPress => "longPress",
            Gesture::Swipe(..) => "swipe",
            Gesture::Drag { end: false, .. } => "drag",
            Gesture::Drag { end: true, .. } => "dragEnd",
            Gesture::Pinch { end: false, .. } => "pinch",
            Gesture::Pinch { end: true, .. } => "pinchEnd",
            Gesture::Rotate { end: false, .. } => "rotate",
            Gesture::Rotate { end: true, .. } => "rotateEnd",
        }
    }

    /// The value the handler gets: a `Direction`, `Drag`, `Pinch` or
    /// `Rotate`.
    fn arg(&self) -> Option<Value> {
        let point = |(x, y): (f64, f64)| Value::Point(x, y);
        match *self {
            Gesture::DoubleTap | Gesture::LongPress => None,
            Gesture::Swipe(dx, dy) => Some(Value::Token(
                if dx.abs() >= dy.abs() {
                    if dx < 0.0 { "left" } else { "right" }
                } else if dy < 0.0 {
                    "up"
                } else {
                    "down"
                }
                .into(),
            )),
            Gesture::Drag {
                location,
                translation,
                velocity,
                ..
            } => Some(twila_vm::Object::value(
                "Drag",
                vec![
                    ("translation", point(translation)),
                    ("location", point(location)),
                    ("velocity", point(velocity)),
                ],
            )),
            Gesture::Pinch {
                scale, velocity, ..
            } => Some(twila_vm::Object::value(
                "Pinch",
                vec![
                    ("scale", Value::Float(scale)),
                    ("velocity", Value::Float(velocity)),
                ],
            )),
            Gesture::Rotate {
                angle, velocity, ..
            } => Some(twila_vm::Object::value(
                "Rotate",
                vec![
                    ("angle", Value::Float(angle)),
                    ("velocity", Value::Float(velocity)),
                ],
            )),
        }
    }
}

fn link(url: &str) -> Value {
    let whole = url.split('#').next().unwrap_or("");
    let (before, query) = whole.split_once('?').unwrap_or((whole, ""));
    let path = match before.split_once("://") {
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
        {
            rest.split_once('/').map_or("", |(_, p)| p)
        }
        Some((_, rest)) => rest,
        None => before,
    };
    let query = query
        .split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (Value::str(&unescape_url(k)), Value::str(&unescape_url(v)))
        })
        .collect();
    twila_vm::Object::value(
        "Link",
        vec![
            ("url", Value::str(url)),
            ("path", Value::str(&unescape_url(path.trim_matches('/')))),
            ("query", Value::Map(Rc::new(query))),
        ],
    )
}

/// `%20` and `+` back to what they stand for.
fn unescape_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && s.is_char_boundary(i + 3) => {
                match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(x) => {
                        out.push(x);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A field's `text` as its `mask` (among `props`) shapes it; any other
/// property as it is.
fn shaped(name: &str, props: &BTreeMap<String, Prop>, value: Option<Prop>) -> Option<Prop> {
    match (name, props.get("mask"), value) {
        ("text", Some(Prop::Str(mask)), Some(Prop::Str(t))) => Some(Prop::Str(masked(mask, &t))),
        (_, _, v) => v,
    }
}

/// `text` shaped by `mask`: `#` takes a digit, `A` a letter, `*` either;
/// anything else is written as it is, when more of the text follows it.
/// What fits no slot is dropped, and so is what's past the mask's end.
pub fn masked(mask: &str, text: &str) -> String {
    let fits = |slot: char, c: char| match slot {
        '#' => c.is_ascii_digit(),
        'A' => c.is_alphabetic(),
        '*' => c.is_alphanumeric(),
        _ => false,
    };
    let mut out = String::new();
    let mut pending = String::new();
    let mut input = text.chars().peekable();
    for slot in mask.chars() {
        if !matches!(slot, '#' | 'A' | '*') {
            pending.push(slot);
            // Typed literally, it counts as the literal.
            if input.peek() == Some(&slot) {
                input.next();
            }
            continue;
        }
        let Some(c) = input.by_ref().find(|c| fits(slot, *c)) else {
            break;
        };
        out.push_str(&pending);
        pending.clear();
        out.push(c);
    }
    out
}

#[cfg(test)]
mod link_tests {
    use super::*;

    fn parts(url: &str) -> (String, Vec<(String, String)>) {
        let Value::Object(o) = link(url) else {
            panic!("not an object")
        };
        let o = o.borrow();
        let get = |k: &str| o.get(k).expect(k).clone();
        let path = get("path").as_str().expect("text").to_string();
        let Value::Map(q) = get("query") else {
            panic!("no query")
        };
        let q = q
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().unwrap().to_string(),
                    v.as_str().unwrap().to_string(),
                )
            })
            .collect();
        (path, q)
    }

    #[test]
    fn a_link_points_at_its_path() {
        assert_eq!(parts("ridge://card/9967").0, "card/9967");
        assert_eq!(parts("https://ridge.example/card/9967/").0, "card/9967");
        assert_eq!(parts("https://ridge.example").0, "");
        assert_eq!(
            parts("ridge://pay?to=Ama%20Mensah&amount=20#x").1,
            vec![
                ("to".to_string(), "Ama Mensah".to_string()),
                ("amount".to_string(), "20".to_string()),
            ]
        );
        assert_eq!(parts("ridge://pay?to=Ama+M").0, "pay");
        assert_eq!(parts("ridge://a%2").0, "a%2");
    }
}
