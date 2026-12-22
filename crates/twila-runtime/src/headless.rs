//! The headless host: the runtime plus a [`Tree`] that applies its mount
//! ops, with the operations `twila drive` and UI tests use. Nodes are found
//! by what a person sees: a button's label, a field's placeholder, a text.

use twila_ui_proto::{Node, NodeId, Prop, Tree};
use twila_vm::bytecode::Module;

use twila_vm::{Value, Vm};

use crate::{Gesture, Mock, Runtime, Storage};

/// The gestures a driver's `verb` makes (`drag` moves twice, then lets
/// go), from its words: `swipe left`, `drag 0 120`, `pinch 2`.
pub fn gesture_steps(verb: &str, args: &[&str]) -> Result<Vec<Gesture>, String> {
    let num = |i: usize, what: &str| -> Result<f64, String> {
        args.get(i)
            .and_then(|a| a.parse::<f64>().ok())
            .ok_or_else(|| format!("`{verb}` needs {what}"))
    };
    Ok(match verb {
        "doubleTap" => vec![Gesture::DoubleTap],
        "longPress" => vec![Gesture::LongPress],
        "swipe" => {
            let (dx, dy) = match args.first().copied().unwrap_or("left") {
                "left" => (-200.0, 0.0),
                "right" => (200.0, 0.0),
                "up" => (0.0, -200.0),
                "down" => (0.0, 200.0),
                other => {
                    return Err(format!(
                        "swipe goes left, right, up or down, not \"{other}\""
                    ));
                }
            };
            vec![Gesture::Swipe(dx, dy)]
        }
        "drag" => {
            let (dx, dy) = (num(0, "how far across")?, num(1, "how far down")?);
            // A quarter of a second: the velocity a person's drag has.
            let step = |f: f64, end: bool| Gesture::Drag {
                end,
                location: (dx * f, dy * f),
                translation: (dx * f, dy * f),
                velocity: if end {
                    (dx * 4.0, dy * 4.0)
                } else {
                    (0.0, 0.0)
                },
            };
            vec![step(0.5, false), step(1.0, false), step(1.0, true)]
        }
        "pinch" => {
            let scale = num(0, "a scale")?;
            vec![
                Gesture::Pinch {
                    end: false,
                    scale: (1.0 + scale) / 2.0,
                    velocity: 0.0,
                },
                Gesture::Pinch {
                    end: false,
                    scale,
                    velocity: 0.0,
                },
                Gesture::Pinch {
                    end: true,
                    scale,
                    velocity: 0.0,
                },
            ]
        }
        "rotate" => {
            let angle = num(0, "how many degrees")?;
            let step = |f: f64, end: bool| Gesture::Rotate {
                end,
                angle: angle * f,
                velocity: 0.0,
            };
            vec![step(0.5, false), step(1.0, false), step(1.0, true)]
        }
        _ => return Err(format!("no gesture `{verb}`")),
    })
}

/// The `on` handler a gesture `verb` finds its view by.
pub fn gesture_event(verb: &str) -> &'static str {
    match verb {
        "doubleTap" => "doubleTap",
        "longPress" => "longPress",
        "swipe" => "swipe",
        "pinch" => "pinch",
        "rotate" => "rotate",
        _ => "drag",
    }
}

pub struct Headless {
    pub rt: Runtime,
    pub tree: Tree,
    /// Ops applied since the last `take_applied`, for hosts that mirror
    /// the tree (the web preview).
    applied: Vec<twila_ui_proto::Op>,
    /// Where each view is, on a 390 by 844 point phone screen.
    pub layout: twila_layout::Layout,
    /// Lists of data with rows but no room: a phone shows none of them.
    collapsed: Vec<NodeId>,
}

/// The props that hold what a node shows.
const SHOWN: &[&str] = &[
    "label",
    "value",
    "title",
    "subtitle",
    "placeholder",
    "message",
    "text",
    // What a screen reader says for an `Image`.
    "description",
    // A field's message under it.
    "error",
    // What a screen reader says for a view (`Column(says: "Saved")`): a
    // test, `twila drive` and the reader find it by the same words. Last,
    // so a view that shows words is described by them.
    "says",
];

impl Headless {
    pub fn new(
        module: impl Into<std::rc::Rc<Module>>,
        storage: Box<dyn Storage>,
        mocks: Vec<Mock>,
    ) -> Headless {
        Headless::with_vm(Vm::new(module), storage, mocks)
    }

    /// The headless host on a given VM (with a release build's natives).
    pub fn with_vm(vm: Vm, storage: Box<dyn Storage>, mocks: Vec<Mock>) -> Headless {
        let mut rt = Runtime::with_vm(vm, storage);
        // Debug builds (the test suites) check every update against a full
        // render.
        rt.check_plans = cfg!(debug_assertions);
        for m in mocks {
            rt.add_mock(m);
        }
        Headless {
            rt,
            tree: Tree::default(),
            applied: Vec::new(),
            layout: twila_layout::Layout::default(),
            collapsed: Vec::new(),
        }
    }

    pub fn launch(&mut self) {
        self.launch_at(None);
    }

    /// Start at a screen (`Checkout(cart: [...])`) instead of the app's first.
    pub fn launch_at(&mut self, at: Option<Value>) {
        self.rt.launch(at);
        self.sync();
    }

    /// Apply the runtime's latest ops to the tree.
    pub fn sync(&mut self) {
        let ops = self.rt.take_ops();
        if let Err(e) = self.tree.apply_all(&ops) {
            for line in e.0.lines() {
                self.rt.log.push(format!("host: {line}"));
            }
        }
        self.layout.apply(&ops);
        if !ops.is_empty() {
            self.collapsed = self.collapsed_lists();
        }
        self.applied.extend(ops);
    }

    /// Lists with rows laid out 0 points tall: a phone's native list is as
    /// tall as the room it's given, so one given none shows nothing (a
    /// list in a `Column` in a `Scroll`). Tests see what the phone does.
    fn collapsed_lists(&mut self) -> Vec<NodeId> {
        let lists: Vec<NodeId> = self
            .tree
            .nodes
            .iter()
            .filter(|(_, n)| {
                n.kind == "List"
                    && n.children
                        .iter()
                        .any(|c| self.tree.nodes.get(c).is_some_and(|c| c.kind == "Cell"))
            })
            .map(|(id, _)| *id)
            .collect();
        if lists.is_empty() {
            return lists;
        }
        self.layout.compute(&mut twila_layout::Approx);
        let mut out: Vec<NodeId> = lists
            .into_iter()
            .filter(|id| !self.in_sheet(*id))
            .filter(|id| self.layout.frame(*id).is_some_and(|f| f.height < 0.5))
            .collect();
        out.sort();
        out
    }

    /// In a `Sheet`: the dialog sizes itself to what's in it.
    fn in_sheet(&self, id: NodeId) -> bool {
        let mut at = self.tree.nodes.get(&id).and_then(|n| n.parent);
        while let Some(a) = at {
            let Some(n) = self.tree.nodes.get(&a) else {
                return false;
            };
            if n.kind == "Sheet" {
                return true;
            }
            at = n.parent;
        }
        false
    }

    /// The ops applied since the last call.
    pub fn take_applied(&mut self) -> Vec<twila_ui_proto::Op> {
        std::mem::take(&mut self.applied)
    }

    /// Ops that build the current tree from nothing.
    pub fn snapshot(&self) -> Vec<twila_ui_proto::Op> {
        use twila_ui_proto::Op;
        let mut ops = Vec::new();
        for (id, n) in &self.tree.nodes {
            ops.push(Op::Create {
                id: *id,
                kind: n.kind.clone(),
            });
            for (k, v) in &n.props {
                ops.push(Op::Set {
                    id: *id,
                    name: k.clone(),
                    value: v.clone(),
                });
            }
        }
        for (id, n) in &self.tree.nodes {
            for (i, c) in n.children.iter().enumerate() {
                ops.push(Op::Insert {
                    parent: *id,
                    index: i as u32,
                    child: *c,
                });
            }
        }
        if let Some(r) = self.tree.root {
            ops.push(Op::Root { id: r });
        }
        ops
    }

    /// Swap in a new build, keeping state (see [`Runtime::reload`]).
    pub fn reload(&mut self, module: Module) {
        let placeholder = Runtime::new(
            twila_vm::bytecode::compile(Default::default()),
            Box::new(crate::MemoryStorage::default()),
        );
        let old = std::mem::replace(&mut self.rt, placeholder);
        self.rt = old.reload(module);
        self.sync();
    }

    /// The tree, then what each game on screen draws.
    pub fn dump(&self) -> String {
        let mut out = self.tree.dump();
        for scene in self.rt.dump_games().values() {
            out.push_str(scene);
        }
        out
    }

    /// Let `seconds` of virtual time pass: timers fire, and games run a
    /// frame every 60th of a second.
    pub fn pass(&mut self, seconds: f64) {
        if self.rt.games().is_empty() {
            self.rt.advance(seconds);
        } else if seconds <= 0.0 {
            for g in self.rt.games() {
                self.rt.game_frame(g, 0.0);
            }
            self.rt.advance(0.0);
        } else {
            let frame = 1.0 / 60.0;
            let mut left = seconds;
            while left > 1e-9 {
                let dt = left.min(frame);
                for g in self.rt.games() {
                    self.rt.game_frame(g, dt);
                }
                self.rt.advance(dt);
                left -= dt;
            }
        }
        self.sync();
    }

    /// The tree with each view's frame: `Button #6 @310,16 64x40 ...`.
    pub fn dump_frames(&mut self) -> String {
        self.layout.compute(&mut twila_layout::Approx);
        let layout = &self.layout;
        self.tree.dump_with(&|id| match layout.frame(id) {
            Some(f) => format!(" {f}"),
            None => String::new(),
        })
    }

    /// The screen as a person sees it, for finding what to tap.
    pub fn screen(&self) -> Screen<'_> {
        Screen {
            rt: &self.rt,
            tree: &self.tree,
            collapsed: &self.collapsed,
        }
    }

    /// Why rows that are in the tree don't show, when that's so.
    pub fn collapsed_note(&self) -> Option<String> {
        self.screen().collapsed_note()
    }

    pub fn find(&self, query: &str, event: &str) -> Result<NodeId, String> {
        self.screen().find(query, event)
    }

    pub fn describe(&self, id: NodeId) -> String {
        self.screen().describe(id)
    }

    pub fn sees(&self, text: &str) -> bool {
        self.screen().sees(text)
    }

    /// Pull the list showing down to refresh it.
    pub fn refresh(&mut self) -> Result<(), String> {
        let list = self.screen().refreshable()?;
        self.rt.pull_refresh(list)?;
        self.sync();
        Ok(())
    }

    /// Scroll the list showing to its end: its `more` loads the next page
    /// (ADR-041).
    pub fn scroll_to_end(&mut self) -> Result<(), String> {
        let list = self.screen().more_list()?;
        self.rt.load_more(list)?;
        self.sync();
        Ok(())
    }

    /// The person scrolls the list showing (`List(rows, at: $row)`) until
    /// item `row` is at its top.
    pub fn scroll_to(&mut self, row: i64) -> Result<(), String> {
        let list = self.screen().placed_list()?;
        self.rt.scroll_to(list, row)?;
        self.sync();
        Ok(())
    }

    /// The person goes back (the back button, a swipe, the system back):
    /// a `Screen(confirmLeave:)` asks first.
    /// The window as `width` by `height` points (a tablet, a turned phone).
    pub fn resize(&mut self, width: f32, height: f32) {
        self.layout.resize(width, height);
        self.rt.set_window(width, height);
        self.sync();
    }

    pub fn back(&mut self) -> Result<(), String> {
        self.screen().stacked()?;
        self.rt.back();
        self.sync();
        Ok(())
    }

    /// The person closes the modal or sheet showing (its close mark, a
    /// drag down): as `back`, and only for a presented screen.
    /// Open the app with a link: its `on open(link)`.
    pub fn open(&mut self, url: &str) -> Result<(), String> {
        self.rt.open(url)?;
        self.sync();
        Ok(())
    }

    pub fn dismiss(&mut self) -> Result<(), String> {
        self.screen().presented()?;
        self.rt.back();
        self.sync();
        Ok(())
    }

    /// Swipe the row showing `row` and tap `action`.
    pub fn swipe(&mut self, row: &str, action: &str) -> Result<(), String> {
        let screen = self.screen();
        let (list, index) = screen.row(row)?;
        let actions = self.rt.row_actions(list, index)?;
        let k = swipe_index(&actions, row, action)?;
        self.rt.row_action(list, index, k)?;
        self.sync();
        Ok(())
    }

    /// Press and hold what shows `query` and tap `action` in its `menu:`.
    pub fn menu(&mut self, query: &str, action: &str) -> Result<(), String> {
        let id = self.screen().menu_item(query, action)?;
        self.rt.tap(id)?;
        self.sync();
        Ok(())
    }

    /// A gesture on what shows `query`: `gesture("Card", "drag", &["0", "120"])`.
    pub fn gesture(&mut self, query: &str, verb: &str, args: &[&str]) -> Result<(), String> {
        let id = self.screen().gesture_target(query, verb)?;
        for g in gesture_steps(verb, args)? {
            if self.rt.handler(id, g.event()).is_some() {
                self.rt.gesture(id, g)?;
                self.sync();
            }
        }
        Ok(())
    }

    pub fn tap(&mut self, query: &str) -> Result<(), String> {
        match self.screen().tap_target(query)? {
            Tap::Tap(id) => self.rt.tap(id)?,
            Tap::Flip(id, on) => {
                // As on a phone: the switch shows its new place, so the
                // next tap flips it back.
                self.show_entered(id, &Prop::Bool(on));
                self.rt.change(id, Prop::Bool(on))?
            }
            Tap::Link(url) => self.rt.link_tapped(&url),
            Tap::Open(id, url) => self.rt.open_link(id, &url)?,
            Tap::Pin(id, i) => self.rt.native_event(id, "pick", &format!("[{i}]"))?,
            Tap::Pick(id, i) => self.rt.change(id, Prop::Num(i as f64))?,
            Tap::Tab(id, i) => self.tap_tab(id, i)?,
        }
        self.sync();
        Ok(())
    }

    /// Tap tab `index` of the tab bar `tabs`, as a person would: it shows
    /// that tab, or with the tab showing, goes back to its first screen.
    pub fn tap_tab(&mut self, tabs: NodeId, index: usize) -> Result<(), String> {
        let again = self
            .tree
            .nodes
            .get(&tabs)
            .is_some_and(|n| shown_tab(n) == index);
        show_tab(&mut self.tree, tabs, index);
        if again {
            self.rt.tab_again(tabs)?;
        } else {
            self.rt.tab_shown(tabs, index)?;
            // `Tabs(selection: $tab)` hears of it.
            if self
                .tree
                .nodes
                .get(&tabs)
                .is_some_and(|n| n.props.contains_key("selection"))
            {
                self.rt.change(tabs, Prop::Num(index as f64))?;
            }
        }
        self.sync();
        Ok(())
    }

    /// As on a phone: the control shows what was entered.
    fn show_entered(&mut self, id: NodeId, value: &Prop) {
        for name in self.rt.bound_props(id) {
            if let Some(n) = self.tree.nodes.get_mut(&id) {
                n.props.insert(name, value.clone());
            }
        }
    }

    /// Type into a text field, or set a control's value.
    pub fn set(&mut self, query: &str, value: Prop) -> Result<(), String> {
        let id = self.find(query, "change")?;
        self.show_entered(id, &value);
        self.rt.change(id, value)?;
        self.sync();
        Ok(())
    }

    /// What a screen reader says on the screen showing, stop by stop.
    pub fn spoken(&self) -> Vec<String> {
        self.screen().spoken()
    }

    /// Press return on the field `query`: it runs the field's `submit:`.
    pub fn submit(&mut self, query: &str) -> Result<(), String> {
        let id = self
            .find(query, "event")
            .map_err(|_| format!("no field \"{query}\" has a `submit:`"))?;
        self.rt.native_event(id, "submit", "")?;
        self.sync();
        Ok(())
    }

    /// Let virtual time pass until the text shows, for up to `timeout`
    /// seconds. While a request is out on a real network (`twila drive`
    /// against `--api`), real time passes instead: its answer can't come
    /// sooner.
    pub fn wait_for(&mut self, text: &str, timeout: f64) -> bool {
        let step = 0.05;
        let mut waited = 0.0;
        loop {
            if self.sees(text) {
                return true;
            }
            if waited >= timeout {
                return false;
            }
            if self.rt.on_network() {
                let start = std::time::Instant::now();
                std::thread::sleep(std::time::Duration::from_millis(5));
                let real = start.elapsed().as_secs_f64();
                self.pass(real);
                waited += real;
            } else {
                self.pass(step);
                waited += step;
            }
        }
    }
}

/// A runtime and the tree its ops built: what `twila drive` and UI tests
/// look at. Device hosts keep such a tree in dev builds too.
pub struct Screen<'a> {
    pub rt: &'a Runtime,
    pub tree: &'a Tree,
    /// Lists with no room to show their rows (headless; a phone's own
    /// lists show what they show).
    pub collapsed: &'a [NodeId],
}

/// What tapping something does.
#[derive(Debug, Clone, PartialEq)]
pub enum Tap {
    /// Its `tap` handler runs.
    Tap(NodeId),
    /// A checkbox or toggle flips to this value.
    Flip(NodeId, bool),
    /// The tab bar (`Tabs`) shows this tab.
    Tab(NodeId, usize),
    /// A `Link`: the phone opens its address.
    Link(String),
    /// A link in a `RichText`'s paragraph (this node), by its address:
    /// its `open:` runs, or the phone opens it (ADR-040).
    Open(NodeId, String),
    /// A `Map`'s pin, by its index: the map's `pick` runs with it.
    Pin(NodeId, usize),
    /// A `Chart`'s bar or point, by its index: its `selection:` is set,
    /// or cleared (-1) when it was picked already, as a tap on a phone does.
    Pick(NodeId, i64),
}

pub use twila_ui_proto::{SHOWN_TAB, shown_tab};

/// Note that the tab bar `tabs` shows tab `index`.
pub fn show_tab(tree: &mut Tree, tabs: NodeId, index: usize) {
    if let Some(n) = tree.nodes.get_mut(&tabs) {
        n.props.insert(SHOWN_TAB.into(), Prop::Num(index as f64));
        // A bound `selection` shows the pick too (the runtime doesn't echo
        // a control's own change back to it).
        if n.props.contains_key("selection") {
            n.props.insert("selection".into(), Prop::Num(index as f64));
        }
    }
}

impl Screen<'_> {
    /// The screens on the stack that show, bottom first (not the leave
    /// guard's dialog, nor other tabs' stacks).
    fn stack(&self) -> Vec<NodeId> {
        self.tree.stack()
    }

    /// Ok when there's a screen to go back to.
    pub fn stacked(&self) -> Result<(), String> {
        if self.stack().len() > 1 {
            Ok(())
        } else {
            Err("there's no screen to go back to: this is the first one".into())
        }
    }

    /// Ok when the screen showing is a modal, full-screen modal or sheet.
    pub fn presented(&self) -> Result<(), String> {
        let top = self.stack().last().and_then(|t| self.tree.nodes.get(t));
        match top.and_then(|n| n.props.get("presentation")) {
            Some(Prop::Token(t)) if t != "push" && self.stack().len() > 1 => Ok(()),
            _ => Err(
                "nothing is presented to dismiss: the screen showing was pushed (use `back()`)"
                    .into(),
            ),
        }
    }

    /// The rows a native list shows now (bound cells), in order.
    pub fn rows(&self, list: NodeId) -> Vec<NodeId> {
        self.showing_rows(list).into_iter().map(|c| c.0).collect()
    }

    /// A native list's bound cells and their indexes, in order. A phone
    /// keeps cells to reuse (Android's RecyclerView, after the list got
    /// shorter); one bound past the end isn't showing.
    fn showing_rows(&self, list: NodeId) -> Vec<(NodeId, usize)> {
        let count = match self
            .tree
            .nodes
            .get(&list)
            .and_then(|l| l.props.get("count"))
        {
            Some(Prop::Num(n)) => *n as usize,
            _ => usize::MAX,
        };
        let mut cells: Vec<(NodeId, usize)> = self
            .rt
            .bound_rows(list)
            .into_iter()
            .filter(|c| c.1 < count)
            .collect();
        cells.sort_by_key(|c| c.1);
        cells
    }

    /// The screen as text, list rows under their list.
    pub fn dump(&self, extra: &dyn Fn(NodeId) -> String) -> String {
        self.tree.dump_rows(extra, &|id| self.rows(id))
    }

    /// The list row showing `query`: (list, index).
    pub fn row(&self, query: &str) -> Result<(NodeId, usize), String> {
        let order: Vec<NodeId> = self
            .tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .filter(|id| !self.hidden(*id))
            .collect();
        for exact in [true, false] {
            for id in &order {
                if !Self::shows(&self.tree.nodes[id], query, exact) {
                    continue;
                }
                let mut at = Some(*id);
                while let Some(a) = at {
                    if let Some(r) = self.rt.bound_row(a) {
                        return Ok(r);
                    }
                    let parent = self.tree.nodes.get(&a).and_then(|n| n.parent);
                    if let Some(p) = parent
                        && self.tree.nodes[&p].kind == "List"
                    {
                        // A row's index counts rows only: the section
                        // titles between them aren't items (the phones
                        // draw them as decorations).
                        let i = self.tree.nodes[&p]
                            .children
                            .iter()
                            .filter(|c| self.tree.nodes[c].kind != "SectionHeader")
                            .position(|c| *c == a);
                        return Ok((p, i.unwrap_or(0)));
                    }
                    at = parent;
                }
            }
        }
        Err(format!("no list row shows \"{query}\""))
    }

    /// The first list showing that refreshes when pulled.
    pub fn refreshable(&self) -> Result<NodeId, String> {
        self.tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .find(|id| !self.hidden(*id) && self.rt.handler(*id, "refresh").is_some())
            .ok_or_else(|| {
                "no list here refreshes when pulled (`List(items, refresh: ...)`)".into()
            })
    }

    /// The first list showing that loads more at its end (ADR-041).
    pub fn more_list(&self) -> Result<NodeId, String> {
        self.tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .find(|id| !self.hidden(*id) && self.rt.handler(*id, "more").is_some())
            .ok_or_else(|| "no list here loads more at its end (`List(items, more: ...)`)".into())
    }

    /// The list showing that says where it is (`at: $row`).
    pub fn placed_list(&self) -> Result<NodeId, String> {
        self.tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .find(|id| {
                let n = &self.tree.nodes[id];
                n.kind == "List" && n.props.contains_key("at") && !self.hidden(*id)
            })
            .ok_or_else(|| "no list here has an `at:` (`List(items, at: $row)`)".into())
    }

    /// The button `action` in the `menu:` of what shows `query`.
    pub fn menu_item(&self, query: &str, action: &str) -> Result<NodeId, String> {
        let menu_of = |id: NodeId| {
            self.tree.nodes[&id]
                .children
                .iter()
                .copied()
                .find(|c| self.tree.nodes[c].kind == "ContextMenu")
        };
        let mut found = None;
        'look: for exact in [true, false] {
            for id in self.tree.walk_rows(&|id| self.rows(id)) {
                if self.hidden(id) || !Self::shows(&self.tree.nodes[&id], query, exact) {
                    continue;
                }
                let mut at = Some(id);
                while let Some(a) = at {
                    if let Some(m) = menu_of(a) {
                        found = Some(m);
                        break 'look;
                    }
                    at = self.tree.nodes[&a].parent;
                }
            }
        }
        let m = found.ok_or_else(|| format!("nothing with a `menu:` shows \"{query}\""))?;
        let mut buttons = Vec::new();
        self.handling(m, "tap", &mut buttons);
        let label = |id: &NodeId| match self.tree.nodes[id].props.get("label") {
            Some(Prop::Str(s)) => s.clone(),
            _ => String::new(),
        };
        buttons
            .iter()
            .find(|b| label(b) == action)
            .or_else(|| buttons.iter().find(|b| label(b).contains(action)))
            .copied()
            .ok_or_else(|| {
                let all: Vec<String> = buttons
                    .iter()
                    .map(|b| format!("\"{}\"", label(b)))
                    .collect();
                format!(
                    "the menu of \"{query}\" has {}, not \"{action}\"",
                    if all.is_empty() {
                        "no buttons".into()
                    } else {
                        all.join(", ")
                    }
                )
            })
    }

    /// What a gesture `verb` on `query` acts on: what shows it and has
    /// the handler (`on drag` or `on dragEnd` for a drag).
    pub fn gesture_target(&self, query: &str, verb: &str) -> Result<NodeId, String> {
        let event = gesture_event(verb);
        self.find(query, event).or_else(|e| match event {
            "drag" => self.find(query, "dragEnd"),
            "pinch" => self.find(query, "pinchEnd"),
            "rotate" => self.find(query, "rotateEnd"),
            _ => Err(e),
        })
    }

    /// What tapping `query` does: a disabled control is an error.
    pub fn tap_target(&self, query: &str) -> Result<Tap, String> {
        // A bar or point of a chart, by its label.
        for exact in [true, false] {
            for (id, n) in &self.tree.nodes {
                if n.kind != "Chart" || self.hidden(*id) {
                    continue;
                }
                let count = crate::graphics::chart_values(&n.props).len();
                if let Some(i) = chart_labels(n)
                    .take(count)
                    .position(|t| if exact { t == query } else { t.contains(query) })
                {
                    if n.props.get("selects") != Some(&Prop::Bool(true)) {
                        return Err(format!(
                            "\"{query}\" on the chart can't be tapped: it has no `selection:`"
                        ));
                    }
                    let again = n.props.get("selection") == Some(&Prop::Num(i as f64));
                    return Ok(Tap::Pick(*id, if again { -1 } else { i as i64 }));
                }
            }
        }
        // A segment of `Picker(style: .segmented)`, by its words: on a phone
        // they show side by side and a tap picks one.
        for (id, n) in &self.tree.nodes {
            if n.kind != "Picker"
                || n.props.get("style") != Some(&Prop::Token("segmented".into()))
                || self.hidden(*id)
            {
                continue;
            }
            if let Some(Prop::Str(o)) = n.props.get("options")
                && let Some(i) = o.lines().position(|t| t == query)
            {
                return Ok(Tap::Pick(*id, i as i64));
            }
        }
        // A pin on a map, by its title.
        for exact in [true, false] {
            for (id, n) in &self.tree.nodes {
                if n.kind != "Map" || self.hidden(*id) {
                    continue;
                }
                if let Some(i) =
                    pin_titles(n).position(|t| if exact { t == query } else { t.contains(query) })
                {
                    if n.props.get("picks") != Some(&Prop::Bool(true)) {
                        return Err(format!(
                            "the pin \"{query}\" can't be tapped: its map has no `pick:`"
                        ));
                    }
                    return Ok(Tap::Pin(*id, i));
                }
            }
        }
        // A link's words in a paragraph, exactly.
        if let Some((id, url)) = self.link_run(query, true) {
            return Ok(Tap::Open(id, url));
        }
        if let Ok(id) = self.find(query, "tap") {
            if self.tree.nodes[&id].props.get("enabled") == Some(&Prop::Bool(false)) {
                return Err(format!("{} is disabled", self.describe(id)));
            }
            return Ok(Tap::Tap(id));
        }
        // A checkbox or toggle: tapping flips it.
        if let Ok(id) = self.find(query, "change")
            && let Some(on) = self.tree.nodes[&id].props.values().find_map(|p| match p {
                Prop::Bool(b) => Some(*b),
                _ => None,
            })
            && matches!(self.tree.nodes[&id].kind.as_str(), "Checkbox" | "Toggle")
        {
            return Ok(Tap::Flip(id, !on));
        }
        // A tab, by its screen's title.
        for exact in [true, false] {
            for (id, n) in &self.tree.nodes {
                if n.kind != "Tabs" || self.hidden(*id) {
                    continue;
                }
                for (i, c) in n.children.iter().enumerate() {
                    if let Some(Prop::Str(t)) = self.tab_title(*c)
                        && (if exact { t == query } else { t.contains(query) })
                    {
                        return Ok(Tap::Tab(*id, i));
                    }
                }
            }
        }
        // A `Link`: the host opens it, with no handler of the app's.
        for exact in [true, false] {
            for id in self.tree.walk_rows(&|id| self.rows(id)) {
                let n = &self.tree.nodes[&id];
                if n.kind == "Link"
                    && !self.hidden(id)
                    && Self::shows(n, query, exact)
                    && let Some(Prop::Str(to)) = n.props.get("to")
                {
                    return Ok(Tap::Link(to.clone()));
                }
            }
        }
        if let Some((id, url)) = self.link_run(query, false) {
            return Ok(Tap::Open(id, url));
        }
        self.find(query, "tap").map(Tap::Tap)
    }

    /// The paragraph with a link whose words are `query` (or hold it),
    /// and the link's address.
    pub fn link_run(&self, query: &str, exact: bool) -> Option<(NodeId, String)> {
        for id in self.tree.walk_rows(&|id| self.rows(id)) {
            let n = &self.tree.nodes[&id];
            let Some(Prop::Str(runs)) = n.props.get("runs") else {
                continue;
            };
            if self.hidden(id) {
                continue;
            }
            for r in twila_ui_proto::runs::decode(runs) {
                if let Some(url) = r.link
                    && (if exact {
                        r.text == query
                    } else {
                        r.text.contains(query)
                    })
                {
                    return Some((id, url));
                }
            }
        }
        None
    }

    fn shows(n: &Node, text: &str, exact: bool) -> bool {
        // A chart draws its labels itself.
        if n.kind == "Chart" {
            let count = crate::graphics::chart_values(&n.props).len();
            if chart_labels(n)
                .take(count)
                .any(|t| if exact { t == text } else { t.contains(text) })
            {
                return true;
            }
        }
        // A map draws its pins itself.
        if n.kind == "Map"
            && pin_titles(n).any(|t| if exact { t == text } else { t.contains(text) })
        {
            return true;
        }
        // A native list draws its section titles itself.
        if let Some(Prop::Str(sections)) = n.props.get("sections") {
            let titles = sections
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(_, t)| t);
            if titles
                .into_iter()
                .any(|t| if exact { t == text } else { t.contains(text) })
            {
                return true;
            }
        }
        SHOWN.iter().any(|k| match n.props.get(*k) {
            Some(Prop::Str(s)) => {
                // `Text(markdown: true)`: the words as they show.
                let md;
                let s = if n.props.get("markdown") == Some(&Prop::Bool(true)) {
                    md = twila_layout::plain(s);
                    &md
                } else {
                    s
                };
                // A no-break space (as French puts in "1 295,50 GHS") is
                // a space to a test.
                let s = spaced(s);
                let text = spaced(text);
                if exact { s == text } else { s.contains(&*text) }
            }
            _ => false,
        })
    }

    /// A tab's label: the title of the first `Screen` in it (the tab
    /// itself, or one inside a component like `HomeTab()`).
    fn tab_title(&self, id: NodeId) -> Option<&Prop> {
        let n = self.tree.nodes.get(&id)?;
        // `Tab("Home")` names its tab; else the first screen in it does.
        if n.kind == "Tab" || n.kind == "Screen" {
            return n.props.get("title");
        }
        n.children.iter().find_map(|c| self.tab_title(*c))
    }

    /// The node `query` names: `#12`, or the visible text of one that
    /// handles `event` (an exact match first, then one containing it).
    pub fn find(&self, query: &str, event: &str) -> Result<NodeId, String> {
        if let Some(id) = query
            .strip_prefix('#')
            .and_then(|n| n.parse::<NodeId>().ok())
        {
            return if self.tree.nodes.contains_key(&id) {
                Ok(id)
            } else {
                Err(format!("there's no node #{id}"))
            };
        }
        let order: Vec<NodeId> = self
            .tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .filter(|id| !self.hidden(*id))
            .collect();
        // `Screen(search:)`: its field shows "Search" on every host; the
        // innermost visible screen's.
        if event == "change" && query.eq_ignore_ascii_case("search") {
            let screen = order.iter().rev().find(|id| {
                let n = &self.tree.nodes[*id];
                n.kind == "Screen" && n.props.contains_key("search")
            });
            if let Some(id) = screen {
                return Ok(*id);
            }
        }
        for exact in [true, false] {
            for id in &order {
                let n = &self.tree.nodes[id];
                // A release build's crash view: tapping it tries again.
                let retry = event == "tap" && n.props.get("retry") == Some(&Prop::Bool(true));
                if Self::shows(n, query, exact) && (retry || self.rt.handler(*id, event).is_some())
                {
                    return Ok(*id);
                }
            }
        }
        // Text inside something that handles it (a tappable row).
        for exact in [true, false] {
            for id in &order {
                if Self::shows(&self.tree.nodes[id], query, exact) {
                    let mut at = Some(*id);
                    while let Some(a) = at {
                        if self.rt.handler(a, event).is_some() {
                            return Ok(a);
                        }
                        at = self.tree.nodes.get(&a).and_then(|n| n.parent);
                    }
                }
            }
        }
        // Text that labels a control: the nearest group around it that
        // holds exactly one control (a checkbox's title).
        for exact in [true, false] {
            if event != "change" {
                break;
            }
            for id in &order {
                let n = &self.tree.nodes[id];
                if !Self::shows(n, query, exact) || self.rt.handler(*id, "tap").is_some() {
                    continue;
                }
                let mut at = n.parent;
                while let Some(a) = at {
                    let mut found = Vec::new();
                    self.handling(a, event, &mut found);
                    match found.len() {
                        0 => at = self.tree.nodes.get(&a).and_then(|n| n.parent),
                        1 => return Ok(found[0]),
                        _ => break,
                    }
                }
            }
        }
        let verb = match event {
            "tap" => "nothing to tap",
            "change" => "nothing to type into",
            "doubleTap" => "nothing with `on doubleTap`",
            "longPress" => "nothing with `on longPress`",
            "swipe" => "nothing with `on swipe`",
            "pinch" => "nothing with `on pinch`",
            "rotate" => "nothing with `on rotate`",
            _ => "nothing with `on drag`",
        };
        let note = self
            .collapsed_note()
            .map(|n| format!("\n    {n}"))
            .unwrap_or_default();
        // What could have been meant: the views on screen that handle it.
        let can: Vec<String> = order
            .iter()
            .filter(|id| self.rt.handler(**id, event).is_some())
            .map(|id| self.describe(*id))
            .collect();
        let shown = match can.len() {
            0 => String::new(),
            n if n <= 8 => format!("\n    on screen: {}", can.join(", ")),
            n => format!(
                "\n    on screen: {}, and {} more",
                can[..8].join(", "),
                n - 8
            ),
        };
        Err(format!("{verb} shows \"{query}\"{shown}{note}"))
    }

    /// Why rows that are in the tree don't show, when a list has no room.
    pub fn collapsed_note(&self) -> Option<String> {
        let list = self.collapsed.iter().find(|l| !self.hidden(**l))?;
        Some(format!(
            "note: List #{list} is 0 points tall, so a phone shows none of its rows: \
             a list is as tall as the room it's given. Put it straight in a `Screen`, \
             or give it (or what holds it) `grow: 1` or a `height:`"
        ))
    }

    /// Nodes under `id` that handle `event`.
    fn handling(&self, id: NodeId, event: &str, out: &mut Vec<NodeId>) {
        for c in self
            .tree
            .nodes
            .get(&id)
            .map(|n| &n.children[..])
            .unwrap_or(&[])
        {
            if self.rt.handler(*c, event).is_some() {
                out.push(*c);
            }
            self.handling(*c, event, out);
        }
    }

    /// What the node `query` names: `Button #6 "Add"`.
    pub fn describe(&self, id: NodeId) -> String {
        let Some(n) = self.tree.nodes.get(&id) else {
            return format!("#{id}");
        };
        let shown = SHOWN.iter().find_map(|k| match n.props.get(*k) {
            Some(Prop::Str(s)) => Some(format!(" \"{s}\"")),
            _ => None,
        });
        format!("{} #{id}{}", n.kind, shown.unwrap_or_default())
    }

    /// Some node shows this text.
    pub fn sees(&self, text: &str) -> bool {
        self.tree
            .walk_rows(&|id| self.rows(id))
            .into_iter()
            .any(|id| Self::shows(&self.tree.nodes[&id], text, false) && !self.hidden(id))
            || self.rt.games().into_iter().any(|g| {
                self.rt.scene(g).is_some_and(|s| {
                    s.items.iter().any(
                        |i| matches!(i, twila_canvas::Item::Text { text: t, .. } if t.contains(text)),
                    )
                })
            })
    }

    /// What a screen reader says on this screen, one stop per item, in the
    /// order a swipe moves through them: "Sign in, button".
    pub fn spoken(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut bars = Vec::new();
        if let Some(root) = self.tree.root {
            self.speak(root, &mut out, &mut bars);
        }
        out.extend(bars);
        out
    }

    fn speak(&self, id: NodeId, out: &mut Vec<String>, bars: &mut Vec<String>) {
        let Some(n) = self.tree.nodes.get(&id) else {
            return;
        };
        if self.hidden(id) && n.kind != "Tab" {
            return;
        }
        let text = |k: &str| match n.props.get(k) {
            Some(Prop::Str(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let token = |k: &str| match n.props.get(k) {
            Some(Prop::Token(t)) => Some(t.as_str()),
            _ => None,
        };
        let on = |k: &str| n.props.get(k) == Some(&Prop::Bool(true));
        let role = token("role");
        if role == Some("decoration") {
            return;
        }
        // A tab's label goes to the tab bar, read after the screen.
        if n.kind == "Tab"
            && let Some(tabs) = n.parent.and_then(|p| self.tree.nodes.get(&p))
        {
            let at = tabs.children.iter().position(|c| *c == id).unwrap_or(0);
            let mut s = format!("{}, tab", text("title").unwrap_or_default());
            if shown_tab(tabs) == at {
                s.push_str(", selected");
            }
            if let Some(b) = text("badge") {
                s.push_str(&format!(", {b}"));
            }
            bars.push(s);
            // Another tab's, or under a screen pushed inside this tab.
            if shown_tab(tabs) != at || self.tree.under_top(id) {
                return;
            }
        }
        let tappable = match n.props.get("gestures") {
            Some(Prop::Str(g)) => g.split(' ').any(|g| g == "tap"),
            _ => false,
        };
        let says = text("says");
        let hint = text("hint");
        let leaf_has_children = !n.children.is_empty() || n.props.contains_key("sections");
        // A container that `says:` something, or is tapped as a whole, is
        // one stop: what it says, or the words inside it.
        if leaf_has_children && (says.is_some() || tappable) && n.kind != "Screen" {
            let label = says.unwrap_or_else(|| {
                let mut inner = Vec::new();
                let mut none = Vec::new();
                for c in &n.children {
                    self.speak(*c, &mut inner, &mut none);
                }
                inner.iter().map(|s| bare(s)).collect::<Vec<_>>().join(", ")
            });
            out.push(stop(
                label,
                if tappable {
                    Some("button")
                } else {
                    role_word(role)
                },
                hint,
            ));
            return;
        }
        let label = says.clone();
        let mut push = |shown: Option<String>, kind: Option<&str>, extra: Vec<String>| {
            let Some(l) = label.clone().or(shown) else {
                return;
            };
            let mut s = stop(l, role_word(role).or(kind), None);
            for e in extra {
                s.push_str(&format!(", {e}"));
            }
            if let Some(h) = &hint {
                s.push_str(&format!(", {h}"));
            }
            out.push(s);
        };
        match n.kind.as_str() {
            "Screen" => {
                if let Some(t) = text("title") {
                    out.push(format!("{t}, heading"));
                }
                if let Some(t) = text("subtitle") {
                    out.push(t);
                }
            }
            "Text" | "Badge" => {
                let header = matches!(token("style"), Some("title" | "headline"));
                let mut v = text("value");
                if on("markdown") {
                    v = v.map(|s| twila_layout::plain(&s));
                }
                push(v, header.then_some("heading"), vec![]);
                // A paragraph's links, each a stop of its own (ADR-040).
                if let Some(Prop::Str(runs)) = n.props.get("runs") {
                    for r in twila_ui_proto::runs::decode(runs) {
                        if r.link.is_some() {
                            out.push(stop(r.text, Some("link"), None));
                        }
                    }
                }
            }
            "Link" => push(text("value"), Some("link"), vec![]),
            "Button" | "Menu" => {
                let dim = n.props.get("enabled") == Some(&Prop::Bool(false));
                push(
                    text("label"),
                    Some("button"),
                    if dim { vec!["dimmed".into()] } else { vec![] },
                );
            }
            "TextField" | "TextArea" => {
                let mut extra = Vec::new();
                if let Some(t) = text("text")
                    && !on("secure")
                {
                    extra.push(t);
                }
                if let Some(e) = text("error") {
                    extra.push(e);
                }
                let kind = if on("secure") {
                    "secure text field"
                } else {
                    "text field"
                };
                push(text("placeholder"), Some(kind), extra);
            }
            "Toggle" => push(
                text("label"),
                Some("switch"),
                vec![if on("on") { "on" } else { "off" }.into()],
            ),
            "Checkbox" => push(
                Some(String::new()),
                Some("checkbox"),
                vec![
                    if on("checked") {
                        "checked"
                    } else {
                        "not checked"
                    }
                    .into(),
                ],
            ),
            "Picker" => {
                let options: Vec<&str> = match n.props.get("options") {
                    Some(Prop::Str(o)) => o.lines().collect(),
                    _ => vec![],
                };
                let picked = match n.props.get("selected") {
                    Some(Prop::Num(i)) => options.get(*i as usize).map(|s| s.to_string()),
                    _ => None,
                };
                push(text("label"), Some("picker"), picked.into_iter().collect());
            }
            "Stepper" => {
                let v = match n.props.get("value") {
                    Some(Prop::Num(x)) => format!("{x}"),
                    _ => String::new(),
                };
                push(text("label"), Some("stepper"), vec![v]);
            }
            "Slider" | "Progress" => {
                // How far along, as the phones say it: a slider across its
                // range, progress from 0 to 1, never past either end.
                let num = |k: &str, or: f64| match n.props.get(k) {
                    Some(Prop::Num(x)) => *x,
                    _ => or,
                };
                let pct = match n.props.get("value") {
                    Some(Prop::Num(x)) => {
                        let (lo, hi) = if n.kind == "Slider" {
                            (num("min", 0.0), num("max", 1.0))
                        } else {
                            (0.0, 1.0)
                        };
                        let share = if hi > lo { (x - lo) / (hi - lo) } else { 0.0 };
                        format!("{}%", (share.clamp(0.0, 1.0) * 100.0).round())
                    }
                    _ => String::new(),
                };
                let kind = if n.kind == "Slider" {
                    "slider"
                } else {
                    "progress"
                };
                // `Progress(label:)`: its words, then how far.
                match text("label").filter(|_| n.kind == "Progress") {
                    Some(l) => push(Some(l), Some(kind), vec![pct]),
                    None => push(Some(pct), Some(kind), vec![]),
                }
            }
            // The chart as a whole, then each value: "M, 120, button".
            "Chart" => {
                let values = crate::graphics::chart_values(&n.props);
                let style = token("style").unwrap_or("bar");
                push(
                    Some("Chart".into()),
                    None,
                    vec![crate::graphics::summary(style, &values)],
                );
                let kind = on("selects").then_some("button");
                let picked = match n.props.get("selection") {
                    Some(Prop::Num(i)) if *i >= 0.0 => Some(*i as usize),
                    _ => None,
                };
                for (i, (l, v)) in chart_labels(n).zip(&values).enumerate() {
                    let mut s = format!("{l}, {}", crate::graphics::spoken_number(*v));
                    if picked == Some(i) {
                        s.push_str(", selected");
                    }
                    out.push(stop(s, kind, None));
                }
            }
            "QRCode" => push(Some("QR code".into()), Some("image"), vec![]),
            "DatePicker" => push(text("label"), Some("date picker"), vec![]),
            "Image" => push(text("description"), Some("image"), vec![]),
            // An icon says nothing unless it's given `says:`.
            "Icon" => push(None, Some("image"), vec![]),
            "Spinner" => push(text("label").or(Some("Loading".into())), None, vec![]),
            "Skeleton" => push(Some("Loading".into()), None, vec![]),
            "Banner" => push(text("message"), None, vec![]),
            "SectionHeader" => push(text("title"), Some("heading"), vec![]),
            "Video" => push(Some("Video".into()), None, vec![]),
            "CameraView" => push(Some("Camera".into()), Some("image"), vec![]),
            "WebView" => push(Some("Web page".into()), None, vec![]),
            // The map, then each pin: "Osu, Oxford Street, button".
            "Map" => {
                push(Some("Map".into()), None, vec![]);
                let kind = on("picks").then_some("button");
                if let Some(Prop::Str(pins)) = n.props.get("pins") {
                    for p in pins.lines() {
                        let f: Vec<&str> = p.split('\t').collect();
                        let mut l = f.get(2).copied().unwrap_or_default().to_string();
                        if let Some(sub) = f.get(3).filter(|s| !s.is_empty()) {
                            l.push_str(&format!(", {sub}"));
                        }
                        out.push(stop(l, kind, None));
                    }
                }
            }
            _ => {
                if let Some(l) = label {
                    out.push(stop(l, role_word(role), hint));
                    return;
                }
            }
        }
        // A native list: its section titles before their rows.
        let titles: Vec<(usize, String)> = match n.props.get("sections") {
            Some(Prop::Str(s)) => s
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .filter_map(|(i, t)| Some((i.parse().ok()?, t.to_string())))
                .collect(),
            _ => vec![],
        };
        let mut rows = self.showing_rows(id);
        // A host may keep a spare copy of a row (Android's RecyclerView
        // caches some off screen): each index is read once.
        rows.dedup_by_key(|r| r.1);
        for c in &n.children {
            self.speak(*c, out, bars);
        }
        for (row, index) in rows {
            if let Some((_, t)) = titles.iter().find(|t| t.0 == index) {
                out.push(format!("{t}, heading"));
            }
            self.speak(row, out, bars);
        }
        // A list's `more` running: the spinner under its rows (ADR-041).
        if n.kind == "List" && on("loadingMore") {
            out.push("Loading more".into());
        }
    }

    /// Inside a `Sheet` that isn't showing, a tab that isn't, a screen
    /// under the top of the navigation stack, or a view at `opacity: 0`.
    pub fn hidden(&self, id: NodeId) -> bool {
        let mut at = Some(id);
        while let Some(a) = at {
            let Some(n) = self.tree.nodes.get(&a) else {
                return false;
            };
            if n.kind == "Sheet" && n.props.get("isPresented") != Some(&Prop::Bool(true)) {
                return true;
            }
            // A `menu:` shows only when pressed and held; a view drawn to
            // share as a picture (`Share.image`) never shows.
            if n.kind == "ContextMenu" || n.kind == "Snapshot" {
                return true;
            }
            // Nobody sees or taps what's clear through, and screen readers
            // pass over it.
            if matches!(n.props.get("opacity"), Some(Prop::Num(o)) if *o < 0.01) {
                return true;
            }
            if self.tree.under_top(a) {
                return true;
            }
            if a != id && self.collapsed.contains(&a) {
                return true;
            }
            if let Some(p) = n.parent.and_then(|p| self.tree.nodes.get(&p))
                && p.kind == "Tabs"
            {
                let shown = shown_tab(p);
                if p.children.get(shown) != Some(&a) {
                    return true;
                }
            }
            // A list's cell has no parent: go on from its list, so a row
            // in a tab that isn't showing doesn't show either.
            at = n.parent.or_else(|| self.rt.cell_list(a));
        }
        false
    }
}

/// The label under each of a `Chart`'s values, in order: its `labels:`,
/// or 1, 2, 3 where it has none.
fn chart_labels(n: &Node) -> impl Iterator<Item = String> + '_ {
    let labels: Vec<&str> = match n.props.get("labels") {
        Some(Prop::Str(l)) if !l.is_empty() => l.lines().collect(),
        _ => Vec::new(),
    };
    (0..).map(move |i| {
        labels
            .get(i)
            .map_or_else(|| (i + 1).to_string(), |l| l.to_string())
    })
}

/// The titles of a `Map`'s pins, in order.
fn pin_titles(n: &Node) -> impl Iterator<Item = &str> {
    let pins = match n.props.get("pins") {
        Some(Prop::Str(p)) => p.as_str(),
        _ => "",
    };
    pins.lines()
        .map(|l| l.split('\t').nth(2).unwrap_or_default())
}

/// The showing screen's name and state, one value per line.
pub fn state(rt: &mut Runtime) -> String {
    let mut out = String::new();
    if let Some(inst) = rt.screen() {
        let name = rt.ui_name(inst).unwrap_or("?");
        out.push_str(&format!("{name}\n"));
        for (k, v) in rt.state_of(inst) {
            out.push_str(&format!("  {k} = {v}\n"));
        }
    }
    out
}

/// Which of a swiped row's buttons is `action`, or what it shows instead.
pub fn swipe_index(actions: &[(String, String)], row: &str, action: &str) -> Result<usize, String> {
    actions.iter().position(|a| a.0 == action).ok_or_else(|| {
        let have: Vec<_> = actions.iter().map(|a| format!("\"{}\"", a.0)).collect();
        if have.is_empty() {
            format!("swiping \"{row}\" shows nothing")
        } else {
            format!(
                "swiping \"{row}\" shows {}, not \"{action}\"",
                have.join(", ")
            )
        }
    })
}

/// "label, role, hint", leaving out what's empty.
fn stop(label: String, role: Option<&str>, hint: Option<String>) -> String {
    let mut parts = vec![label];
    parts.extend(role.map(str::to_string));
    parts.extend(hint);
    parts.retain(|p| !p.is_empty());
    parts.join(", ")
}

/// A stop without its role, for a stop read inside another.
fn bare(s: &str) -> &str {
    for role in [", button", ", heading", ", link", ", image"] {
        if let Some(b) = s.strip_suffix(role) {
            return b;
        }
    }
    s
}

/// A `role:` as a screen reader says it.
fn role_word(role: Option<&str>) -> Option<&'static str> {
    match role? {
        "header" => Some("heading"),
        "button" => Some("button"),
        "link" => Some("link"),
        "image" => Some("image"),
        _ => None,
    }
}

/// `s` with no-break spaces as plain ones.
fn spaced(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains(['\u{a0}', '\u{202f}']) {
        s.replace(['\u{a0}', '\u{202f}'], " ").into()
    } else {
        s.into()
    }
}
