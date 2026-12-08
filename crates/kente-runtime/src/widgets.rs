//! Home screen widgets and Live Activities (ADR-045).
//!
//! A `widget` is a component the phone also shows outside the app. The
//! phone can't run Kente there, so the runtime draws the widget when the
//! app asks (`Widgets.update(DataLeft(plan: p))`): it runs the widget's
//! view once per size, in light and in dark, and writes what it made as a
//! plain tree of views (JSON). The phone keeps that tree and its widget
//! extension (iOS) or provider (Android) shows it with the app closed.
//! Everything the view computes (text, `if`, colors from the theme) is
//! already worked out in the tree; only the views a widget can show are
//! in it (the checker says so, E0420).
//!
//! A Live Activity is the same: `LiveActivity.start(Install(step: 1))`
//! draws the widget at its lock screen and Dynamic Island sizes and hands
//! the trees to ActivityKit (iOS) or an ongoing notification (Android).
//!
//! Tests and previews keep what was drawn: `app.widget("DataLeft")` reads
//! it, `app.liveActivities()` lists what's showing.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use kente_ui_proto::Prop;
use kente_vm::mir::Shape;
use kente_vm::{Object, UiRef, Value};

use crate::render::RNode;
use crate::{Crash, Runtime, Timer};

/// The home screen sizes, in `WidgetSize`'s order.
pub const HOME_SIZES: &[&str] = &["small", "medium", "large"];

/// Where a Live Activity shows: the lock screen banner and the Dynamic
/// Island's places.
pub const ACTIVITY_SIZES: &[&str] = &[
    "lockScreen",
    "expanded",
    "compactLeading",
    "compactTrailing",
    "minimal",
];

/// How big each size is, in points, as an iPhone 15 shows it: a preview
/// in the app draws it this size.
pub fn frame(size: &str) -> (f64, f64) {
    match size {
        "medium" => (338.0, 158.0),
        "large" => (338.0, 354.0),
        "lockScreen" | "expanded" => (360.0, 160.0),
        "compactLeading" | "compactTrailing" => (52.0, 36.0),
        "minimal" => (36.0, 36.0),
        _ => (158.0, 158.0),
    }
}

/// The views a widget can show: what WidgetKit, RemoteViews and an
/// ongoing notification all draw.
pub const VIEWS: &[&str] = &[
    "Widget", "Column", "Row", "Stack", "Spacer", "Divider", "Text", "Image", "Icon", "Progress",
    "Badge", "Link",
];

/// The properties that reach the phone, beside `view` and `children`.
const PROPS: &[&str] = &[
    "title",
    "description",
    "sizes",
    "link",
    "to",
    "value",
    "label",
    "name",
    "source",
    "fit",
    "style",
    "size",
    "gap",
    "padding",
    "align",
    "justify",
    "place",
    "width",
    "height",
    "grow",
    "color",
    "background",
    "radius",
    "border",
    "opacity",
    "fontSize",
    "fontWeight",
    "italic",
    "lines",
    "strike",
    "says",
];

/// A view as a widget shows it: worked out, nothing left to run.
#[derive(Clone, Debug, PartialEq)]
pub struct WNode {
    pub kind: String,
    pub props: BTreeMap<String, Prop>,
    pub children: Vec<WNode>,
}

impl WNode {
    fn from(n: &RNode) -> Option<WNode> {
        let children: Vec<WNode> = n.children.iter().filter_map(WNode::from).collect();
        if !VIEWS.contains(&n.kind.as_str()) {
            // A component (`@QuickAction`) is its views: one child is
            // just that child; more go in a column, as on the screen. A
            // view a widget can't show (the checker says so) is left out
            // with what's inside it, but for its words.
            return match children.len() {
                0 => None,
                1 => children.into_iter().next(),
                _ => Some(WNode {
                    kind: "Column".into(),
                    props: BTreeMap::new(),
                    children,
                }),
            };
        }
        let props = n
            .props
            .iter()
            .filter(|(k, _)| PROPS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Some(WNode {
            kind: n.kind.clone(),
            props,
            children,
        })
    }

    /// Its words, in order: what a test reads.
    pub fn words(&self) -> String {
        fn walk(n: &WNode, out: &mut Vec<String>) {
            if n.kind != "Widget" {
                for name in ["value", "label"] {
                    if let Some(Prop::Str(s)) = n.props.get(name)
                        && !s.is_empty()
                    {
                        out.push(s.clone());
                    }
                }
            }
            for c in &n.children {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out.join(", ")
    }

    /// The same view drawn in dark mode: colors that differ become
    /// `light/dark`, as the theme writes them.
    fn with_dark(mut self, dark: &WNode) -> WNode {
        if self.kind != dark.kind || self.children.len() != dark.children.len() {
            return self;
        }
        for (k, p) in self.props.iter_mut() {
            if let (Prop::Color(l), Some(Prop::Color(d))) = (&*p, dark.props.get(k))
                && l != d
                && l.starts_with('#')
                && d.starts_with('#')
            {
                *p = Prop::Color(format!("{l}/{d}"));
            }
        }
        self.children = self
            .children
            .into_iter()
            .zip(&dark.children)
            .map(|(l, d)| l.with_dark(d))
            .collect();
        self
    }

    /// The tree as the phone reads it: `{"view": "Text", "value": "...",
    /// "children": [...]}`. A theme color is `"#0E1420"` or
    /// `"#0E1420/#2A3648"` (light/dark); a color or style the theme
    /// doesn't set is its name (`"primary"`, `"caption"`).
    pub fn json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        out.push_str("{\"view\":");
        out.push_str(&kente_vm::json::quote(&self.kind));
        for (k, p) in &self.props {
            let _ = write!(out, ",{}:", kente_vm::json::quote(k));
            match p {
                Prop::Str(s) | Prop::Color(s) | Prop::Token(s) => {
                    out.push_str(&kente_vm::json::quote(s));
                }
                Prop::Num(n) if n.is_finite() => {
                    let _ = write!(out, "{n}");
                }
                Prop::Num(_) => out.push('0'),
                Prop::Bool(b) => {
                    let _ = write!(out, "{b}");
                }
                Prop::Point(x, y) => {
                    let _ = write!(out, "[{x},{y}]");
                }
            }
        }
        if !self.children.is_empty() {
            out.push_str(",\"children\":[");
            for (i, c) in self.children.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                c.write(out);
            }
            out.push(']');
        }
        out.push('}');
    }

    fn prop_str(&self, name: &str) -> Option<String> {
        match self.props.get(name) {
            Some(Prop::Str(s) | Prop::Token(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }
}

/// A widget drawn at each of its sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// The `widget`'s name: WidgetKit's kind, Android's provider.
    pub name: String,
    /// `Widget(title:)`, else the name: what the widget gallery says.
    pub title: String,
    pub description: String,
    /// The sizes it comes in (`Widget(sizes:)`).
    pub sizes: Vec<String>,
    /// Each size's tree.
    pub views: Vec<(String, WNode)>,
}

impl Drawn {
    /// What the phone keeps for this drawing.
    pub fn json(&self) -> String {
        let mut out = format!(
            "{{\"name\":{},\"title\":{},\"description\":{},\"sizes\":[{}],\"views\":{{",
            kente_vm::json::quote(&self.name),
            kente_vm::json::quote(&self.title),
            kente_vm::json::quote(&self.description),
            self.sizes
                .iter()
                .map(|s| kente_vm::json::quote(s))
                .collect::<Vec<_>>()
                .join(",")
        );
        for (i, (size, tree)) in self.views.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}:{}", kente_vm::json::quote(size), tree.json());
        }
        out.push_str("}}");
        out
    }

    pub fn view(&self, size: &str) -> Option<&WNode> {
        self.views.iter().find(|v| v.0 == size).map(|v| &v.1)
    }
}

/// What a widget shows over time: drawings, each from a moment on
/// (`Widgets.update(..., at:)`). The first is from now.
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub entries: Vec<(f64, Drawn)>,
}

impl Timeline {
    /// What the phone keeps for a widget: `{"entries": [{"at": seconds,
    /// ...drawing}]}`, oldest first.
    pub fn json(&self) -> String {
        let entries: Vec<String> = self
            .entries
            .iter()
            .map(|(at, d)| {
                let d = d.json();
                format!("{{\"at\":{at},{}", &d[1..])
            })
            .collect();
        format!("{{\"entries\":[{}]}}", entries.join(","))
    }

    /// What shows at `now`: the last entry already due, else the first.
    pub fn at(&self, now: f64) -> Option<&Drawn> {
        self.entries
            .iter()
            .rev()
            .find(|(at, _)| *at <= now)
            .or(self.entries.first())
            .map(|(_, d)| d)
    }
}

/// A Live Activity the app started.
#[derive(Clone, Debug)]
pub struct Activity {
    pub id: String,
    pub drawn: Drawn,
}

impl Runtime {
    /// `Widgets.update(widget, at:)` and `Widgets.clear()`.
    pub(crate) fn widgets_call(&mut self, name: &str, args: &[Value]) -> kente_vm::Result<Value> {
        match name {
            "update" => {
                let w = args.first().cloned().unwrap_or(Value::Unit);
                let drawn = self.draw_widget(&w, None).map_err(Crash::new)?;
                let now = self.now_secs();
                let at = match args.get(1) {
                    Some(Value::Date(t)) => Some(*t),
                    _ => None,
                };
                let timeline = self.widgets.entry(drawn.name.clone()).or_default();
                match at {
                    // Planned: it joins the entries, in time order; ones
                    // it replaces go.
                    Some(t) if t > now => {
                        timeline.entries.retain(|(at, _)| (*at - t).abs() > 0.5);
                        timeline.entries.push((t, drawn.clone()));
                        timeline.entries.sort_by(|a, b| a.0.total_cmp(&b.0));
                    }
                    _ => timeline.entries = vec![(now, drawn.clone())],
                }
                let json = timeline.json();
                let args = format!(
                    "{{\"name\":{},\"json\":{}}}",
                    kente_vm::json::quote(&drawn.name),
                    kente_vm::json::quote(&json)
                );
                self.log.push(format!("widgets.update {}", drawn.name));
                self.tell_phone("widgets", "update", &args);
                Ok(Value::Unit)
            }
            "clear" => {
                self.widgets.clear();
                self.log.push("widgets.clear".into());
                self.tell_phone("widgets", "clear", "{}");
                Ok(Value::Unit)
            }
            _ => Err(Crash::new(format!("`Widgets` has no `{name}`"))),
        }
    }

    /// `LiveActivity.start(widget)` and `LiveActivity.all()`.
    pub(crate) fn activity_call(&mut self, name: &str, args: &[Value]) -> kente_vm::Result<Value> {
        match name {
            "start" => {
                let w = args.first().cloned().unwrap_or(Value::Unit);
                let drawn = self
                    .draw_widget(&w, Some(ACTIVITY_SIZES))
                    .map_err(Crash::new)?;
                self.next_activity += 1;
                let id = format!("{}-{}", drawn.name, self.next_activity);
                let args = format!(
                    "{{\"id\":{},\"name\":{},\"json\":{}}}",
                    kente_vm::json::quote(&id),
                    kente_vm::json::quote(&drawn.name),
                    kente_vm::json::quote(&drawn.json())
                );
                self.log.push(format!("liveactivity.start {id}"));
                self.activities.push(Activity {
                    id: id.clone(),
                    drawn,
                });
                self.next_pending += 1;
                let call = self.next_pending;
                let answer = self
                    .native
                    .as_mut()
                    .filter(|_| self.stand_in.is_none())
                    .map(|n| n.call(call, "liveactivity", "start", &args));
                match answer {
                    Some(crate::native::Answer::Later) => {
                        self.native_waits.insert(call, Some(Shape::Bool));
                        self.starting.insert(call, id);
                        Ok(Value::Pending(call))
                    }
                    Some(crate::native::Answer::Now(reply)) => {
                        let started = reply.trim() == "true";
                        let v = self.started(&id, started);
                        Ok(self.pending(0.0, Timer::Ready(v)))
                    }
                    // Tests and previews: it shows (they keep it).
                    _ => Ok(self.pending(0.0, Timer::Ready(activity(&id)))),
                }
            }
            "all" => Ok(Value::list(
                self.activities.iter().map(|a| activity(&a.id)).collect(),
            )),
            _ => Err(Crash::new(format!("`LiveActivity` has no `{name}`"))),
        }
    }

    /// `a.update(widget)` and `a.end(widget)` on a Live Activity.
    pub(crate) fn activity_method(
        &mut self,
        name: &str,
        args: &[Value],
    ) -> kente_vm::Result<Value> {
        let id = match args.first() {
            Some(Value::Object(o)) => o
                .borrow()
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        };
        let w = match args.get(1) {
            Some(Value::None | Value::Missing | Value::Unit) | None => None,
            Some(w) => Some(w.clone()),
        };
        let drawn = match w {
            Some(w) => Some(
                self.draw_widget(&w, Some(ACTIVITY_SIZES))
                    .map_err(Crash::new)?,
            ),
            None => None,
        };
        let json = drawn.as_ref().map(Drawn::json);
        match name {
            "update" => {
                if let (Some(a), Some(d)) = (self.activities.iter_mut().find(|a| a.id == id), drawn)
                {
                    a.drawn = d;
                }
            }
            "end" => self.activities.retain(|a| a.id != id),
            _ => return Err(Crash::new(format!("a `LiveActivity` has no `{name}`"))),
        }
        let args = format!(
            "{{\"id\":{},\"json\":{}}}",
            kente_vm::json::quote(&id),
            json.map_or("null".into(), |j| kente_vm::json::quote(&j))
        );
        self.log.push(format!("liveactivity.{name} {id}"));
        self.tell_phone("liveactivity", name, &args);
        Ok(self.pending(0.0, Timer::Ready(Value::Unit)))
    }

    /// The phone answered `LiveActivity.start` call `call`.
    pub(crate) fn activity_native_reply(&mut self, call: u64, reply: &str) -> bool {
        let Some(id) = self.starting.remove(&call) else {
            return false;
        };
        self.native_waits.remove(&call);
        let v = self.started(&id, reply.trim() == "true");
        self.complete(call, v);
        true
    }

    /// The app's value for a start: the activity, or `none` when the
    /// phone said no (and then it isn't kept).
    fn started(&mut self, id: &str, ok: bool) -> Value {
        if ok {
            activity(id)
        } else {
            self.activities.retain(|a| a.id != id);
            Value::None
        }
    }

    /// Tell the phone, when there is one (not in tests: they keep it).
    fn tell_phone(&mut self, module: &str, name: &str, args: &str) {
        if self.stand_in.is_some() {
            return;
        }
        self.next_pending += 1;
        let id = self.next_pending;
        if let Some(n) = self.native.as_mut() {
            let _ = n.call(id, module, name, args);
        }
    }

    /// Draw widget call `w` (`DataLeft(plan: p)`) at its sizes, or at
    /// `sizes` (a Live Activity's).
    pub fn draw_widget(&mut self, w: &Value, sizes: Option<&[&str]>) -> Result<Drawn, String> {
        let Value::Ui(r) = w else {
            return Err("this takes a `widget`: `Widgets.update(DataLeft(plan: p))`".to_string());
        };
        let def = self.vm.module.program.ui(r.ui);
        if !def.widget {
            return Err(format!(
                "`{}` is a component, not a widget: declare it `widget {}`",
                def.name, def.name
            ));
        }
        let name = def.name.clone();
        let size_param = def.params.iter().position(|p| p.name == "size");
        // Drawn once as given, for its `Widget(...)` settings.
        let first = self.draw_once(r, None, false);
        let root = first.as_ref().filter(|n| n.kind == "Widget");
        let title = root
            .and_then(|n| n.prop_str("title"))
            .unwrap_or_else(|| name.clone());
        let description = root
            .and_then(|n| n.prop_str("description"))
            .unwrap_or_default();
        let listed: Vec<String> = match root.and_then(|n| n.prop_str("sizes")) {
            Some(s) => s.split_whitespace().map(str::to_string).collect(),
            None => vec!["small".into(), "medium".into()],
        };
        let wanted: Vec<String> = match sizes {
            Some(s) => s.iter().map(|s| s.to_string()).collect(),
            None => listed.clone(),
        };
        let mut views = Vec::new();
        for size in &wanted {
            let at = size_param.map(|i| (i, size.as_str()));
            let light = self.draw_once(r, at, false);
            let dark = self.draw_once(r, at, true);
            if let (Some(l), Some(d)) = (light, dark) {
                views.push((size.clone(), l.with_dark(&d)));
            }
        }
        Ok(Drawn {
            name,
            title,
            description,
            sizes: listed,
            views,
        })
    }

    /// One drawing of the widget: its view's tree, with `size` set when
    /// the widget takes one.
    fn draw_once(&mut self, r: &UiRef, size: Option<(usize, &str)>, dark: bool) -> Option<WNode> {
        let mut args = r.args.clone();
        if let Some((i, s)) = size {
            if args.len() <= i {
                args.resize(i + 1, Value::None);
            }
            args[i] = Value::Token(s.into());
        }
        let was_dark = std::mem::replace(&mut self.dark, dark);
        let was_drawing = std::mem::replace(&mut self.drawing_widget, true);
        let inst = self.create(r.ui, args, None);
        let mut root = RNode::new("Widget", "widget".into());
        self.render_instance(inst, &mut root);
        // It and the components inside go: nothing of it stays on screen.
        self.instances.retain(|_, i| i.screen != inst);
        let alive = &self.instances;
        self.queued.retain(|q| alive.contains_key(&q.0));
        self.dark = was_dark;
        self.drawing_widget = was_drawing;
        let nodes: Vec<WNode> = root.children.iter().filter_map(WNode::from).collect();
        match nodes.len() {
            0 => None,
            1 => nodes.into_iter().next(),
            _ => Some(WNode {
                kind: "Column".into(),
                props: BTreeMap::new(),
                children: nodes,
            }),
        }
    }

    /// What widget `name` shows at `size` now (tests: `app.widget(...)`).
    pub fn widget_words(&self, name: &str, size: &str) -> String {
        let now = self.now_secs();
        self.widgets
            .get(name)
            .and_then(|t| t.at(now))
            .and_then(|d| d.view(size))
            .map(WNode::words)
            .unwrap_or_default()
    }

    /// The widgets the app updated, by name.
    pub fn widget_timelines(&self) -> &BTreeMap<String, Timeline> {
        &self.widgets
    }

    /// The Live Activities showing, as their lock screen banners read:
    /// `Install: Installing your eSIM, 2 of 3` (tests:
    /// `app.liveActivities()`).
    pub fn live_activities(&self) -> Vec<String> {
        self.activities
            .iter()
            .map(|a| {
                let words = a
                    .drawn
                    .view("lockScreen")
                    .map(WNode::words)
                    .unwrap_or_default();
                format!("{}: {words}", a.drawn.name)
            })
            .collect()
    }

    /// Draw every widget in the program with its defaults: what the
    /// phone shows before the app first updates it, and in the widget
    /// gallery (`kente build`). Widgets with a parameter without a
    /// default are left out (the checker asks for defaults, E0237).
    pub fn widget_placeholders(&mut self) -> Vec<Drawn> {
        let vm = self.vm.clone();
        let mut out = Vec::new();
        for (i, def) in vm.module.program.uis.iter().enumerate() {
            if !def.widget {
                continue;
            }
            let mut args = Vec::new();
            for p in &def.params {
                match p.default {
                    Some(d) => match vm.call_fn(d, Vec::new(), self) {
                        Ok(v) => args.push(v),
                        Err(_) => break,
                    },
                    None => break,
                }
            }
            if args.len() != def.params.len() {
                continue;
            }
            let w = Value::Ui(Rc::new(UiRef {
                ui: kente_vm::mir::UiId(i as u32),
                args,
                props: Vec::new(),
            }));
            if let Ok(d) = self.draw_widget(&w, None) {
                out.push(d);
            }
        }
        out
    }

    /// A `Widget` drawn in the app (a preview, `kente dev`): a card the
    /// size the phone gives the widget's `size`, with its own corners.
    pub(crate) fn widget_preview(&self, owner: kente_vm::InstanceId, n: &mut RNode) {
        if self.drawing_widget {
            return;
        }
        let size = self
            .instances
            .get(&owner)
            .and_then(|i| {
                let def = self.vm.module.program.ui(i.ui);
                let at = def.params.iter().position(|p| p.name == "size")?;
                match i.params.get(at)? {
                    Value::Token(t) => Some(t.to_string()),
                    _ => None,
                }
            })
            .unwrap_or_else(|| "small".into());
        let (w, h) = frame(&size);
        n.kind = "Column".into();
        for k in ["title", "description", "sizes", "link"] {
            n.props.remove(k);
        }
        n.props.insert("width".into(), Prop::Num(w));
        n.props.insert("height".into(), Prop::Num(h));
        n.props.entry("radius".into()).or_insert(Prop::Num(
            if size.starts_with("compact") || size == "minimal" {
                18.0
            } else {
                22.0
            },
        ));
        n.props.entry("padding".into()).or_insert(Prop::Num(16.0));
        n.props
            .entry("background".into())
            .or_insert(Prop::Token("surface".into()));
    }
}

/// The app's value for a Live Activity.
fn activity(id: &str) -> Value {
    Object::value("LiveActivity", vec![("id", Value::str(id))])
}
