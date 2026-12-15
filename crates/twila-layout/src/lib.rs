//! Incremental flexbox and grid layout; text is measured by the native host.
//!
//! [`Layout`] mirrors the host's view tree from the same mount ops the host
//! applies, so a change only dirties the nodes it touches and `taffy`
//! recomputes just those (ADR-008). Text sizes come from a [`Measure`]: the
//! native host's text engine on a device (so layout matches what the OS
//! draws), [`Approx`] when there's no screen. Answers are cached by text,
//! font size and width, so the host is asked about each string once.

use std::collections::{BTreeMap, HashMap};

use taffy::prelude::*;
use twila_ui_proto::{NodeId, Op, Prop};

/// Where a node is, in points from the top-left of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl std::fmt::Display for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "@{},{} {}x{}",
            self.x.round(),
            self.y.round(),
            self.width.round(),
            self.height.round()
        )
    }
}

/// Text measurement, done by the host.
pub trait Measure {
    /// The size of `text` at `font` points, wrapped to `max_width` if given.
    fn text(&mut self, text: &str, font: f32, max_width: Option<f32>) -> (f32, f32);

    /// [`Measure::text`] in a bold or regular face. Hosts that draw text
    /// at 18 points and up in bold, and smaller text regular, can keep the
    /// default; a theme's `text` tokens can ask for either at any size.
    fn styled_text(
        &mut self,
        text: &str,
        font: f32,
        bold: bool,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        let _ = bold;
        self.text(text, font, max_width)
    }

    /// [`Measure::styled_text`] in a font of the app's own (`family`, a
    /// file in its `assets` folder), or the system's when it's empty.
    fn font_text(
        &mut self,
        text: &str,
        font: f32,
        bold: bool,
        family: &str,
        max_width: Option<f32>,
    ) -> (f32, f32) {
        let _ = family;
        self.styled_text(text, font, bold, max_width)
    }
}

/// A stand-in for the platform's text engine: fixed-width glyphs, greedy
/// word wrap. For headless runs and tests, where only rough sizes matter.
pub struct Approx;

impl Measure for Approx {
    fn text(&mut self, text: &str, font: f32, max_width: Option<f32>) -> (f32, f32) {
        let glyph = font * 0.55;
        let line = (font * 1.3).round();
        let mut widest: f32 = 0.0;
        let mut lines = 0;
        for para in text.split('\n') {
            lines += 1;
            let mut w = 0.0;
            for word in para.split(' ') {
                let ww = word.chars().count() as f32 * glyph;
                let add = if w > 0.0 { glyph + ww } else { ww };
                match max_width {
                    Some(max) if w > 0.0 && w + add > max => {
                        widest = widest.max(w);
                        lines += 1;
                        w = ww;
                    }
                    _ => w += add,
                }
            }
            widest = widest.max(w);
        }
        (widest.ceil(), line * lines as f32)
    }
}

/// What a leaf holds: text plus fixed room for a control beside it.
#[derive(Clone, Debug, PartialEq)]
struct Content {
    text: String,
    font: f32,
    bold: bool,
    /// Extra width (a checkbox's box) and the least height.
    extra: (f32, f32),
    /// `Text(lines:)`: at most this many lines, the last cut short.
    lines: Option<u32>,
    /// Extra room after each letter (`tracking:`).
    tracking: f32,
    /// A theme font: a file in the app's `assets` folder; "" for the system's.
    family: String,
}

struct Node {
    kind: String,
    props: BTreeMap<String, Prop>,
    t: taffy::NodeId,
    /// A tab of `Tabs`.
    tab: bool,
    /// Directly in a `Screen`: keeps its size; the screen scrolls instead.
    in_screen: bool,
    /// The content of a `Tab`: fills it.
    in_tab: bool,
    /// In a sideways `Scroll`: keeps its width instead of shrinking.
    sideways: bool,
    /// How its parent lays out children, for `place:`: a `Row`, a `Stack`,
    /// or a column (anything else).
    parent: Parent,
    /// Text the host draws inside the node itself (a Banner's message):
    /// a leaf before the node's children, so they go below it.
    label: Option<taffy::NodeId>,
    /// A `TextField`'s box, measured by its text, above its `error:` (the
    /// node's `label`).
    field: Option<taffy::NodeId>,
    /// The frame last given to the host.
    sent: Option<[f32; 4]>,
    /// A `Screen` on a tab's page, under a bar that floats over it
    /// (`set_tab_cover`): its content ends above the bar.
    under_bar: bool,
    /// A `Screen` shown as a card (`.modal`, `.sheet`): its bar starts
    /// `CARD_BAR` lower, clear of the rounded corners.
    card: bool,
    /// A `List` with its rows in the tree (no native list, as headless):
    /// laid out as a phone's native list is, by the room it's given, not
    /// by its rows.
    rows: bool,
    /// An app's component, made to fill because what's in it fills
    /// ([`Layout::fill_components`]).
    filled: bool,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Parent {
    #[default]
    Column,
    Row,
    Stack,
}

pub struct Layout {
    taffy: TaffyTree<Content>,
    nodes: HashMap<NodeId, Node>,
    /// The screen: the root view fills it.
    viewport: taffy::NodeId,
    root: Option<NodeId>,
    size: (f32, f32),
    cache: Cache,
    /// Host measurements asked for, for budgets and tests.
    pub measured: usize,
    /// Nodes outside their parent's flow, with the parent: `Sheet`s (laid
    /// out on their own at the screen's width) and a `Menu`'s items.
    detached: Vec<(NodeId, NodeId)>,
    /// Room kept under a tab's content for the tab bar (`set_tab_bar`).
    tab_bar: f32,
    /// How much of a tab's page a floating bar covers (`set_tab_cover`).
    tab_cover: f32,
    /// The phone's text size setting: 1 as designed, more for larger text.
    text_scale: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout::new(390.0, 844.0)
    }
}

impl Layout {
    /// A screen of `width` by `height` points.
    pub fn new(width: f32, height: f32) -> Layout {
        let mut taffy = TaffyTree::new();
        // Frames stay fractional; hosts round to their own pixels. Rounding
        // to whole points here can make text a fraction narrower than it
        // measured, and the view then wraps it.
        taffy.disable_rounding();
        let viewport = taffy
            .new_leaf(viewport_style(width, height))
            .expect("taffy can always make a node");
        Layout {
            taffy,
            nodes: HashMap::new(),
            viewport,
            root: None,
            size: (width, height),
            cache: HashMap::new(),
            measured: 0,
            detached: Vec::new(),
            tab_bar: TAB_BAR,
            tab_cover: 0.0,
            text_scale: 1.0,
        }
    }

    /// The screen's width and height, in points.
    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// Text drawn this much bigger, from the phone's text size setting
    /// (dynamic type): hosts draw their fonts at the same scale.
    pub fn set_text_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if self.text_scale == scale {
            return;
        }
        self.text_scale = scale;
        self.remeasure();
    }

    /// Measure all text again: the host draws it at another size now (the
    /// phone's text size setting changed).
    pub fn remeasure(&mut self) {
        self.cache.clear();
        let leaves: Vec<taffy::NodeId> = self
            .nodes
            .values()
            .flat_map(|n| std::iter::once(n.t).chain(n.label).chain(n.field))
            .collect();
        for t in leaves {
            let _ = self.taffy.mark_dirty(t);
        }
    }

    pub fn text_scale(&self) -> f32 {
        self.text_scale
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        if self.size != (width, height) {
            self.size = (width, height);
            let _ = self
                .taffy
                .set_style(self.viewport, viewport_style(width, height));
        }
    }

    /// Room the host's tab bar takes under each tab's content: `TAB_BAR`
    /// for a bar beside the content (Android, the web preview). A bar that
    /// floats over the content (iOS 26 Liquid Glass) takes none, or less
    /// than none to reach past the bottom of the screen the app is laid out
    /// in, down to the screen's edge; the host then insets scroll views so
    /// their content scrolls on past the bar.
    pub fn set_tab_bar(&mut self, room: f32) {
        if self.tab_bar == room {
            return;
        }
        self.tab_bar = room;
        let ids: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.tab || n.kind == "Tabs" || n.props.contains_key("tab"))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.restyle(id);
        }
    }

    /// How much of the bottom of a tab's page the bar covers, when it
    /// floats over the page (iOS 26). The page still runs under the bar,
    /// so scrolled content passes behind it, but each screen on it keeps
    /// this much room at the end of its content: a map or a list that
    /// fills the screen, or the last row scrolled to, stays clear of it.
    pub fn set_tab_cover(&mut self, cover: f32) {
        let cover = cover.max(0.0);
        if self.tab_cover == cover {
            return;
        }
        self.tab_cover = cover;
        let screens: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.under_bar)
            .map(|(id, _)| *id)
            .collect();
        for id in screens {
            self.restyle(id);
        }
        self.mark_screens();
    }

    /// Which screens are on a tab's page: inside a tab, or pushed in one
    /// (`Tabs(stacks: true)`), with no other screen between. And which are
    /// shown as a card.
    fn mark_screens(&mut self) {
        let tells = |n: &Node| n.under_bar || n.card || n.props.contains_key("presentation");
        if self.tab_cover == 0.0 && !self.nodes.values().any(tells) {
            return;
        }
        let by_t: HashMap<taffy::NodeId, NodeId> =
            self.nodes.iter().map(|(id, n)| (n.t, *id)).collect();
        let screens: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.kind == "Screen")
            .map(|(id, _)| *id)
            .collect();
        for id in screens {
            let (mut under, mut card) = (false, false);
            let mut at = self.nodes[&id].t;
            while let Some(up) = self.taffy.parent(at) {
                at = up;
                let Some(n) = by_t.get(&up).and_then(|i| self.nodes.get(i)) else {
                    continue;
                };
                if n.props.contains_key("depth") {
                    card = matches!(token(&n.props, "presentation"), Some("modal" | "sheet"));
                }
                if n.tab || (n.props.contains_key("depth") && n.props.contains_key("tab")) {
                    under = true;
                    break;
                }
                if n.kind == "Screen" || n.props.contains_key("depth") {
                    break;
                }
            }
            if let Some(n) = self.nodes.get_mut(&id)
                && (n.under_bar, n.card) != (under, card)
            {
                n.under_bar = under;
                n.card = card;
                self.restyle(id);
            }
        }
    }

    /// Follow the host's tree. Ops the host would reject are skipped.
    pub fn apply(&mut self, ops: &[Op]) {
        for op in ops {
            self.apply_one(op);
        }
        let moved = |o: &Op| match o {
            Op::Insert { .. } => true,
            Op::Set { name, .. } | Op::Unset { name, .. } => {
                matches!(name.as_str(), "tab" | "depth" | "presentation")
            }
            _ => false,
        };
        if ops.iter().any(moved) {
            self.mark_screens();
        }
    }

    fn apply_one(&mut self, op: &Op) {
        match op {
            Op::Create { id, kind } => {
                let props = BTreeMap::new();
                let mut st = style(kind, &props);
                if kind == "Tabs" {
                    st.padding.bottom = length(self.tab_bar.max(0.0));
                }
                let Ok(t) = self.taffy.new_leaf(st) else {
                    return;
                };
                if let Some(c) = content(kind, &props) {
                    let _ = self.taffy.set_node_context(t, Some(c));
                }
                // A field's box, then room for its error under it.
                let field = (kind == "TextField")
                    .then(|| self.taffy.new_leaf(field_style()).ok())
                    .flatten();
                if let Some(f) = field {
                    let _ = self.taffy.set_node_context(t, None);
                    let _ = self.taffy.add_child(t, f);
                }
                let label = (kind == "Banner" || kind == "TextField")
                    .then(|| self.taffy.new_leaf(Style::default()).ok())
                    .flatten();
                if let Some(l) = label {
                    let _ = self.taffy.add_child(t, l);
                }
                self.nodes.insert(
                    *id,
                    Node {
                        kind: kind.clone(),
                        props,
                        t,
                        tab: false,
                        in_screen: false,
                        in_tab: false,
                        sideways: false,
                        parent: Parent::Column,
                        label,
                        field,
                        sent: None,
                        under_bar: false,
                        card: false,
                        rows: false,
                        filled: false,
                    },
                );
            }
            Op::Set { id, name, value } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.props.insert(name.clone(), value.clone());
                    self.restyle(*id);
                }
            }
            Op::Unset { id, name } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.props.remove(name);
                    self.restyle(*id);
                }
            }
            Op::Insert {
                parent,
                index,
                child,
            } => {
                let kinds = (self.kind(*parent), self.kind(*child));
                if let (Some(pk), Some(ck)) = kinds {
                    if detached(&pk, &ck) {
                        if !self.detached.iter().any(|d| d.0 == *child) {
                            self.detached.push((*child, *parent));
                        }
                        return;
                    }
                    if pk == "Tabs"
                        && let Some(n) = self.nodes.get_mut(child)
                    {
                        n.tab = true;
                        self.restyle(*child);
                    }
                    if pk == "List"
                        && ck == "Cell"
                        && let Some(n) = self.nodes.get_mut(parent)
                        && !n.rows
                    {
                        n.rows = true;
                        self.restyle(*parent);
                    }
                    let sideways = pk == "Scroll"
                        && self
                            .nodes
                            .get(parent)
                            .is_some_and(|p| token(&p.props, "axis") == Some("horizontal"));
                    if let Some(n) = self.nodes.get_mut(child)
                        && n.sideways != sideways
                    {
                        n.sideways = sideways;
                        self.restyle(*child);
                    }
                    let parent = match pk.as_str() {
                        "Row" => Parent::Row,
                        "Stack" => Parent::Stack,
                        _ => Parent::Column,
                    };
                    if let Some(n) = self.nodes.get_mut(child)
                        && n.parent != parent
                    {
                        n.parent = parent;
                        self.restyle(*child);
                    }
                    let (in_screen, in_tab) = (pk == "Screen", pk == "Tab");
                    if let Some(n) = self.nodes.get_mut(child)
                        && (n.in_screen, n.in_tab) != (in_screen, in_tab)
                    {
                        n.in_screen = in_screen;
                        n.in_tab = in_tab;
                        self.restyle(*child);
                    }
                }
                // A `menu:` isn't laid out: the platform shows it.
                let menu = self
                    .nodes
                    .get(child)
                    .is_some_and(|n| n.kind == "ContextMenu");
                if let (Some(p), Some(c), false) = (self.t(*parent), self.t(*child), menu) {
                    let at = (*index as usize + self.skip(*parent)).min(self.taffy.child_count(p));
                    let _ = self.taffy.insert_child_at_index(p, at, c);
                }
            }
            Op::Remove { parent, child } => {
                self.detached.retain(|d| d.0 != *child);
                // A `menu:` was never put in its parent.
                let menu = self
                    .nodes
                    .get(child)
                    .is_some_and(|n| n.kind == "ContextMenu");
                if let (Some(p), Some(c), false) = (self.t(*parent), self.t(*child), menu) {
                    let _ = self.taffy.remove_child(p, c);
                }
                self.destroy(*child);
            }
            Op::Move {
                parent,
                child,
                index,
            } => {
                let menu = self
                    .nodes
                    .get(child)
                    .is_some_and(|n| n.kind == "ContextMenu");
                if let (Some(p), Some(c), false) = (self.t(*parent), self.t(*child), menu) {
                    let _ = self.taffy.remove_child(p, c);
                    let at = (*index as usize + self.skip(*parent)).min(self.taffy.child_count(p));
                    let _ = self.taffy.insert_child_at_index(p, at, c);
                }
            }
            Op::Frame { .. } | Op::Animate { .. } => {}
            Op::Root { id } => {
                if let Some(t) = self.t(*id) {
                    let _ = self.taffy.set_children(self.viewport, &[t]);
                    let old = self.root.replace(*id);
                    // A new tree (a new app, dark mode): the old one is gone.
                    if let Some(old) = old
                        && old != *id
                    {
                        self.destroy(old);
                    }
                    self.restyle(*id);
                }
            }
        }
    }

    fn t(&self, id: NodeId) -> Option<taffy::NodeId> {
        self.nodes.get(&id).map(|n| n.t)
    }

    fn kind(&self, id: NodeId) -> Option<String> {
        self.nodes.get(&id).map(|n| n.kind.clone())
    }

    /// Taffy children before the node's real ones.
    fn skip(&self, id: NodeId) -> usize {
        self.nodes.get(&id).map_or(0, |n| {
            n.label.is_some() as usize + n.field.is_some() as usize
        })
    }

    fn restyle(&mut self, id: NodeId) {
        let Some(n) = self.nodes.get(&id) else { return };
        let mut st = style(&n.kind, &n.props);
        if n.kind == "Tabs" {
            st.padding.bottom = length(self.tab_bar.max(0.0));
        }
        if n.tab {
            st = tab_style(st, self.tab_bar);
        }
        if n.kind == "Screen" && n.under_bar && self.tab_cover > 0.0 {
            let pad = num(&n.props, "padding").unwrap_or(0.0);
            st.padding.bottom = length(pad + self.tab_cover);
        }
        if n.kind == "Screen" && n.card && !n.props.contains_key("padding") {
            let room = bar_room(&n.props);
            if room > 0.0 {
                st.padding.top = length(room + CARD_BAR);
            }
        }
        // A screen of the navigation stack fills the root, on top of the
        // ones under it (the runtime keeps them mounted; hosts show the top).
        if n.props.contains_key("depth") {
            // Pushed inside a tab (`Tabs(stacks: true)`): over the tab's
            // content, above its bar.
            let bar = if n.props.contains_key("tab") {
                self.tab_bar
            } else {
                0.0
            };
            st = tab_style(st, bar);
            // A modal is a card a little below the top, over the screen
            // below; a sheet covers the lower part of it.
            match n.props.get("presentation") {
                Some(Prop::Token(t)) if t == "modal" => st.inset.top = length(MODAL_TOP),
                // One that `expands` is laid out full height; the host
                // shows its lower part until the person drags it up.
                Some(Prop::Token(t)) if t == "sheet" && n.props.contains_key("expands") => {
                    st.inset.top = length(MODAL_TOP)
                }
                Some(Prop::Token(t)) if t == "sheet" => {
                    st.inset.top = taffy::style_helpers::percent(1.0 - SHEET_HEIGHT)
                }
                _ => {}
            }
        }
        // A `Stack`'s children share its one cell, later ones on top.
        if n.parent == Parent::Stack {
            let one = taffy::Line {
                start: taffy::style_helpers::line(1),
                end: taffy::style_helpers::span(1),
            };
            st.grid_row = one.clone();
            st.grid_column = one;
        }
        // A section's title spans a gridded list's row.
        if n.kind == "SectionHeader" {
            st.grid_column = taffy::Line {
                start: taffy::style_helpers::line(1),
                end: taffy::style_helpers::line(-1),
            };
        }
        // A badge is as wide as its words, not the column.
        if n.kind == "Badge" {
            match n.parent {
                Parent::Column => st.align_self = Some(AlignItems::START),
                Parent::Stack => {
                    st.justify_self = Some(AlignItems::START);
                    st.align_self = Some(AlignItems::START);
                }
                Parent::Row => {}
            }
        }
        // `place:`: across a column or a row; both ways in a `Stack`.
        if let Some(p) = token(&n.props, "place") {
            let h = if p.ends_with("eading") {
                AlignItems::START
            } else if p.ends_with("railing") {
                AlignItems::END
            } else {
                AlignItems::CENTER
            };
            let v = if p.starts_with("top") {
                AlignItems::START
            } else if p.starts_with("bottom") {
                AlignItems::END
            } else {
                AlignItems::CENTER
            };
            match n.parent {
                Parent::Column => st.align_self = Some(h),
                Parent::Row => st.align_self = Some(v),
                Parent::Stack => {
                    st.justify_self = Some(h);
                    st.align_self = Some(v);
                }
            }
        }
        // A list of data is a native list on a phone: as tall as the room
        // it's given, whatever its rows. With its rows in the tree, it's
        // laid out the same, so a list a phone shows no room for shows
        // none here either.
        if n.rows && n.kind == "List" {
            if num(&n.props, "grow").is_none() {
                st.flex_grow = 1.0;
            }
            st.flex_basis = length(0.0);
            st.overflow.y = taffy::Overflow::Scroll;
            if num(&n.props, "minHeight").is_none() {
                st.min_size.height = length(0.0);
            }
        }
        if n.sideways {
            st.flex_shrink = 0.0;
            st.min_size.width = auto();
        }
        if n.in_screen {
            st.flex_shrink = 0.0;
        }
        if n.in_tab {
            st.flex_grow = 1.0;
            st.flex_basis = length(0.0);
            st.min_size.height = length(0.0);
        }
        if self.root == Some(id) {
            // The root view fills the screen, and no more: a screen in it
            // scrolls its content instead of making the app taller.
            st.flex_grow = 1.0;
            st.flex_basis = length(0.0);
            st.min_size.height = length(0.0);
        }
        let _ = self.taffy.set_style(n.t, st);
        let c = content(&n.kind, &n.props);
        // A field's text sizes its box, not the whole node.
        let at = n.field.unwrap_or(n.t);
        if self.taffy.get_node_context(at) != c.as_ref() {
            let _ = self.taffy.set_node_context(at, c);
        }
        if let Some(l) = n.label {
            // A Banner's message; a field's error, smaller, under the box.
            let (key, font) = if n.field.is_some() {
                ("error", FIELD_ERROR_FONT)
            } else {
                ("message", 16.0)
            };
            let text = text(&n.props, key);
            let c = (!text.is_empty()).then(|| Content {
                text: text.to_string(),
                font,
                bold: false,
                extra: (0.0, 0.0),
                lines: None,
                tracking: 0.0,
                family: String::new(),
            });
            if n.field.is_some() {
                let mut ls = Style::default();
                ls.margin.top = length(if c.is_some() { FIELD_ERROR_GAP } else { 0.0 });
                let _ = self.taffy.set_style(l, ls);
            }
            if self.taffy.get_node_context(l) != c.as_ref() {
                let _ = self.taffy.set_node_context(l, c);
            }
        }
    }

    /// Drop `id` and everything inside it.
    fn destroy(&mut self, id: NodeId) {
        let Some(n) = self.nodes.remove(&id) else {
            return;
        };
        let mut stack = vec![n.t];
        let mut gone = Vec::new();
        while let Some(t) = stack.pop() {
            stack.extend(self.taffy.children(t).unwrap_or_default());
            gone.push(t);
        }
        self.nodes.retain(|_, n| !gone.contains(&n.t));
        for t in gone {
            let _ = self.taffy.remove(t);
        }
        // Detached nodes whose parent went with it.
        let nodes = &self.nodes;
        let (orphans, kept): (Vec<_>, Vec<_>) = self
            .detached
            .iter()
            .partition(|d| !nodes.contains_key(&d.1));
        self.detached = kept;
        for (child, _) in orphans {
            self.destroy(child);
        }
    }

    /// An app's component lays out as if its view were written where it's
    /// used: when something in it fills a column (a `List`, a `Spacer`,
    /// `grow:`), the component fills the column it's in, as a `Screen`'s
    /// direct child would. Inner components first, so fills pass up
    /// through components inside components.
    fn fill_components(&mut self) {
        let mut comps: Vec<(usize, NodeId)> = self
            .nodes
            .iter()
            .filter(|(_, n)| twila_ui_proto::is_ui_kind(&n.kind))
            .map(|(id, n)| {
                let mut depth = 0;
                let mut at = n.t;
                while let Some(up) = self.taffy.parent(at) {
                    depth += 1;
                    at = up;
                }
                (depth, *id)
            })
            .collect();
        if comps.is_empty() {
            return;
        }
        comps.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, id) in comps {
            let n = &self.nodes[&id];
            // Its own `grow:` or `height:` wins; a tab, a pushed screen
            // and the root fill already; in a row or a stack, a column's
            // fill means nothing.
            let free = n.parent == Parent::Column
                && !n.tab
                && !n.in_tab
                && self.root != Some(id)
                && !n.props.contains_key("depth")
                && num(&n.props, "grow").is_none()
                && num(&n.props, "height").is_none();
            let want = if free {
                self.taffy
                    .children(n.t)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|c| self.taffy.style(c).ok())
                    .filter(|s| s.position != Position::Absolute)
                    .map(|s| s.flex_grow)
                    .fold(0.0, f32::max)
            } else {
                0.0
            };
            let (t, filled) = (n.t, n.filled);
            if want > 0.0 {
                let Ok(st) = self.taffy.style(t) else {
                    continue;
                };
                if st.flex_grow != want {
                    let mut st = st.clone();
                    st.flex_grow = want;
                    let _ = self.taffy.set_style(t, st);
                }
                if let Some(n) = self.nodes.get_mut(&id) {
                    n.filled = true;
                }
            } else if filled {
                if let Some(n) = self.nodes.get_mut(&id) {
                    n.filled = false;
                }
                self.restyle(id);
            }
        }
    }

    /// Lay out what changed since the last call.
    pub fn compute(&mut self, m: &mut dyn Measure) {
        self.fill_components();
        let (w, h) = self.size;
        let cache = &mut self.cache;
        let measured = &mut self.measured;
        let scale = self.text_scale;
        let _ = self.taffy.compute_layout_with_measure(
            self.viewport,
            Size {
                width: AvailableSpace::Definite(w),
                height: AvailableSpace::Definite(h),
            },
            |inputs, _, ctx, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, avail| {
                        measure_leaf(ctx.as_deref(), known, avail, scale, cache, measured, m)
                    },
                )
            },
        );
        let sheets: Vec<NodeId> = self
            .detached
            .iter()
            .filter(|d| self.nodes.get(&d.0).is_some_and(|n| n.kind == "Sheet"))
            .map(|d| d.0)
            .collect();
        for sheet in sheets {
            self.compute_root(sheet, w, m);
        }
    }

    /// Lay out `id` on its own at `width` (a list's cell, which isn't in
    /// the screen's tree); its height is whatever its content needs.
    pub fn compute_root(&mut self, id: NodeId, width: f32, m: &mut dyn Measure) {
        let Some(t) = self.t(id) else { return };
        // A root takes its content's width otherwise; a row spans the list.
        if let Ok(st) = self.taffy.style(t)
            && st.size.width != length(width)
        {
            let mut st = st.clone();
            st.size.width = length(width);
            let _ = self.taffy.set_style(t, st);
        }
        // Nothing in it changed since it was laid out at this width (a
        // list's other rows, each time the host binds one).
        if self.taffy.dirty(t) == Ok(false) {
            return;
        }
        let cache = &mut self.cache;
        let measured = &mut self.measured;
        let scale = self.text_scale;
        let _ = self.taffy.compute_layout_with_measure(
            t,
            Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::MaxContent,
            },
            |inputs, _, ctx, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, avail| {
                        measure_leaf(ctx.as_deref(), known, avail, scale, cache, measured, m)
                    },
                )
            },
        );
    }

    /// `Frame` ops (relative to the parent) for every node that moved or
    /// resized since the last call, for hosts that place views themselves.
    pub fn frame_ops(&mut self) -> Vec<Op> {
        let mut ops = Vec::new();
        let rtl = self.rtl();
        for (id, n) in &mut self.nodes {
            let Ok(l) = self.taffy.layout(n.t) else {
                continue;
            };
            let x = mirrored(&self.taffy, n.t, rtl && !n.sideways);
            let f = [x, l.location.y, l.size.width, l.size.height];
            if n.sent != Some(f) {
                n.sent = Some(f);
                ops.push(Op::Frame {
                    id: *id,
                    x: f[0],
                    y: f[1],
                    width: f[2],
                    height: f[3],
                });
            }
        }
        // Parents first, so hosts see a stable order.
        ops.sort_by_key(|op| match op {
            Op::Frame { id, .. } => *id,
            _ => 0,
        });
        ops
    }

    /// The app is in a right-to-left language: its root `App` says
    /// `rtl` (ADR-024). Every frame is mirrored within its parent, so rows
    /// run from the right and leading is on the right.
    pub fn rtl(&self) -> bool {
        self.root
            .and_then(|r| self.nodes.get(&r))
            .is_some_and(|n| matches!(n.props.get("rtl"), Some(Prop::Bool(true))))
    }

    /// How wide a row of the native list `list` is: the list's width
    /// inside its `padding:`, or for `List(columns:)` a column's, `gap:` apart.
    pub fn cell_width(&self, list: NodeId) -> Option<f32> {
        let props = &self.nodes.get(&list)?.props;
        let w = self.frame(list)?.width - 2.0 * num(props, "padding").unwrap_or(0.0);
        let columns = num(props, "columns").unwrap_or(1.0).max(1.0).floor();
        let gap = num(props, "gap").unwrap_or(0.0);
        Some(((w - gap * (columns - 1.0)) / columns).max(0.0))
    }

    /// Where `id` is on screen, as of the last [`Layout::compute`].
    pub fn frame(&self, id: NodeId) -> Option<Frame> {
        let rtl = self.rtl();
        let sideways = |t: taffy::NodeId| self.nodes.values().any(|n| n.t == t && n.sideways);
        let mut t = self.t(id)?;
        let l = self.taffy.layout(t).ok()?;
        let (mut x, mut y) = (mirrored(&self.taffy, t, rtl && !sideways(t)), l.location.y);
        let (width, height) = (l.size.width, l.size.height);
        while let Some(p) = self.taffy.parent(t) {
            let pl = self.taffy.layout(p).ok()?;
            x += mirrored(&self.taffy, p, rtl && !sideways(p));
            y += pl.location.y;
            t = p;
        }
        Some(Frame {
            x,
            y,
            width,
            height,
        })
    }
}

/// `t`'s x in its parent: from the parent's right edge when `mirror`.
fn mirrored(taffy: &TaffyTree<Content>, t: taffy::NodeId, mirror: bool) -> f32 {
    let Ok(l) = taffy.layout(t) else { return 0.0 };
    match taffy.parent(t).and_then(|p| taffy.layout(p).ok()) {
        Some(p) if mirror => p.size.width - l.location.x - l.size.width,
        _ => l.location.x,
    }
}

type Cache = HashMap<(String, u32, bool, u32), (f32, f32)>;

/// A leaf's size: its text, measured by the host once per string, font and
/// width, plus room for its control.
fn measure_leaf(
    c: Option<&Content>,
    known: Size<Option<f32>>,
    avail: Size<AvailableSpace>,
    scale: f32,
    cache: &mut Cache,
    measured: &mut usize,
    m: &mut dyn Measure,
) -> Size<f32> {
    let Some(c) = c else {
        return Size::ZERO;
    };
    // The width the text wraps at: the content box. Taffy passes a known
    // width as the border box (padding included) but has already taken the
    // padding off the available width, so that one wins when it's definite.
    let max = match avail.width {
        AvailableSpace::Definite(w) => Some(w),
        _ => known.width,
    };
    let font = c.font * scale;
    let (tw, th) = if c.text.is_empty() {
        (0.0, 0.0)
    } else {
        let max = max.map(|m| (m - c.extra.0).max(0.0));
        let key = (
            keyed(c),
            font.to_bits(),
            c.bold,
            max.unwrap_or(-1.0).to_bits(),
        );
        let (w, h) = *cache.entry(key).or_insert_with(|| {
            *measured += 1;
            if c.tracking == 0.0 {
                return m.font_text(&c.text, font, c.bold, &c.family, max);
            }
            // Hosts measure without it: the letters' extra room makes the
            // text wider, so it wraps as it would in a narrower space.
            let (w, h) = m.font_text(&c.text, font, c.bold, &c.family, None);
            let wide = (w + c.tracking * c.text.chars().count() as f32).max(1.0);
            match max {
                Some(m_) if wide > m_ => {
                    let room = m_ * w / wide;
                    let (_, h) = m.font_text(&c.text, font, c.bold, &c.family, Some(room));
                    (m_, h)
                }
                _ => (wide, h),
            }
        });
        // `lines:`: no taller than that many lines.
        match c.lines {
            Some(n) => {
                let key = (
                    format!("{}\0Ag", c.family),
                    font.to_bits(),
                    c.bold,
                    (-1.0f32).to_bits(),
                );
                let line = cache
                    .entry(key)
                    .or_insert_with(|| {
                        *measured += 1;
                        m.font_text("Ag", font, c.bold, &c.family, None)
                    })
                    .1;
                (w, h.min(line * n as f32))
            }
            None => (w, h),
        }
    };
    Size {
        width: known.width.unwrap_or(tw + c.extra.0),
        height: known.height.unwrap_or(th.max(c.extra.1)),
    }
}

/// A text's cache key: its family too, when it has one.
fn keyed(c: &Content) -> String {
    if c.tracking != 0.0 {
        format!("{}\0{}\0{}", c.tracking, c.family, c.text)
    } else if c.family.is_empty() {
        c.text.clone()
    } else {
        format!("{}\0{}", c.family, c.text)
    }
}

fn viewport_style(width: f32, height: f32) -> Style {
    Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::STRETCH,
        size: Size {
            width: length(width),
            height: length(height),
        },
        ..Default::default()
    }
}

fn num(props: &BTreeMap<String, Prop>, k: &str) -> Option<f32> {
    match props.get(k) {
        Some(Prop::Num(n)) if n.is_finite() => Some(*n as f32),
        _ => None,
    }
}

fn token<'a>(props: &'a BTreeMap<String, Prop>, k: &str) -> Option<&'a str> {
    match props.get(k) {
        Some(Prop::Token(t)) => Some(t),
        _ => None,
    }
}

fn text<'a>(props: &'a BTreeMap<String, Prop>, k: &str) -> &'a str {
    match props.get(k) {
        Some(Prop::Str(s)) => s,
        _ => "",
    }
}

/// The font size a text style is drawn at.
/// A text's size, and whether it's bold: a theme's `fontSize` and
/// `fontWeight`, or the built-in style's (18 points and up are bold).
fn font_face(props: &BTreeMap<String, Prop>) -> (f32, bool) {
    let size = num(props, "fontSize").unwrap_or_else(|| font(props));
    let bold = match props.get("fontWeight") {
        Some(Prop::Str(w)) => matches!(w.as_str(), "bold" | "semibold"),
        _ => size >= 18.0,
    };
    (size, bold)
}

/// `Text(markdown: true)`'s words as they show: without `**`, `*`, `~~`
/// and backticks, and a link `[words](url)` as its words.
pub fn plain(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some(c) = rest.chars().next() {
        if c == '['
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close..].find(')')
        {
            out.push_str(&plain(&rest[1..close]));
            rest = &rest[close + end + 1..];
            continue;
        }
        if rest.starts_with("**") || rest.starts_with("~~") {
            rest = &rest[2..];
            continue;
        }
        if c == '*' || c == '`' {
            rest = &rest[1..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn font(props: &BTreeMap<String, Prop>) -> f32 {
    match token(props, "style") {
        Some("display") => 40.0,
        Some("title") => 28.0,
        Some("score") => 24.0,
        Some("headline") => 18.0,
        Some("caption") => 12.0,
        _ => 16.0,
    }
}

/// What a kind of view measures, if it's a leaf.
/// A field's `error:`: this size, this far under the box. Hosts draw it the
/// same.
pub const FIELD_ERROR_FONT: f32 = 13.0;
pub const FIELD_ERROR_GAP: f32 = 4.0;

/// A `TextField`'s box: padded round its text.
fn field_style() -> Style {
    Style {
        padding: pad(12.0, 10.0),
        ..Style::default()
    }
}

/// A `Skeleton`'s lines: as tall as body text, this far apart. Hosts draw
/// them the same.
pub const SKELETON_LINE: f32 = 16.0;
pub const SKELETON_GAP: f32 = 8.0;

/// How far a toast sits above the bottom of the screen: over a tab bar.
pub const TOAST_BOTTOM: f32 = 100.0;

/// How tall a `Picker(style: .segmented)` control is, as UIKit draws it.
pub const SEGMENT_HEIGHT: f32 = 32.0;

/// A `Chart`'s height unless given one (ADR-042).
pub const CHART_HEIGHT: f32 = 180.0;
/// The row of labels at the bottom of a `Chart` that has them, as hosts
/// draw it: 12-point text.
pub const CHART_LABELS: f32 = 20.0;
/// A `QRCode`'s side unless given a width.
pub const QR_SIZE: f32 = 200.0;
/// A `Progress(style: .ring)`'s side unless given a width.
pub const RING_SIZE: f32 = 120.0;
/// Room beside each choice's words in a segmented picker.
const SEGMENT_ROOM: f32 = 24.0;

fn content(kind: &str, props: &BTreeMap<String, Prop>) -> Option<Content> {
    let c = |text: &str, font: f32, extra: (f32, f32)| {
        Some(Content {
            text: text.to_string(),
            font,
            bold: font >= 18.0,
            extra,
            lines: None,
            tracking: 0.0,
            family: String::new(),
        })
    };
    match kind {
        "Text" | "Badge" | "Link" => {
            let (size, bold) = font_face(props);
            // A paragraph with bold words is measured bold: a line too
            // many rather than words cut off (ADR-040).
            let bold = bold
                || (props.contains_key("runs")
                    && twila_ui_proto::runs::decode(text(props, "runs"))
                        .iter()
                        .any(|r| r.bold));
            let value = text(props, "value");
            Some(Content {
                text: if props.get("markdown") == Some(&Prop::Bool(true)) {
                    plain(value)
                } else {
                    value.to_string()
                },
                font: size,
                bold,
                extra: (0.0, 0.0),
                lines: num(props, "lines").filter(|n| *n >= 1.0).map(|n| n as u32),
                tracking: num(props, "tracking").unwrap_or(0.0),
                family: text(props, "fontFamily").to_string(),
            })
        }
        "Button" | "Menu" => c(text(props, "label"), 16.0, (0.0, 20.0)),
        "TextField" | "TextArea" => {
            let shown = match text(props, "text") {
                "" => text(props, "placeholder"),
                t => t,
            };
            c(shown, 16.0, (0.0, 22.0))
        }
        "Checkbox" | "Toggle" => {
            let label = text(props, "label");
            // The platform control's own size (Android's checkbox is 32 dp).
            let control = if kind == "Toggle" { 51.0 } else { 32.0 };
            let gap = if label.is_empty() { 0.0 } else { 8.0 };
            c(
                label,
                16.0,
                (control + gap, if kind == "Toggle" { 31.0 } else { 32.0 }),
            )
        }
        "Spinner" => c(text(props, "label"), 16.0, (28.0, 20.0)),
        // The label, then the platform's − and + (UIStepper is 94 by 32).
        "Stepper" => c(text(props, "label"), 16.0, (94.0 + 8.0, 32.0)),
        "Toast" => c(text(props, "message"), 15.0, (0.0, 0.0)),
        // A sectioned list's title, where the list isn't native.
        "SectionHeader" => c(text(props, "title"), 13.0, (0.0, 0.0)),
        // Lines as tall as body text, 8 apart; as wide as it's given.
        "Skeleton" => {
            let n = num(props, "lines").unwrap_or(1.0).max(1.0);
            c(
                "",
                16.0,
                (0.0, n * SKELETON_LINE + (n - 1.0) * SKELETON_GAP),
            )
        }
        // `style: .segmented`: the choices side by side in a 32-high
        // control, as wide as their words with room around each.
        "Picker" if token(props, "style") == Some("segmented") => {
            let options: Vec<&str> = text(props, "options").lines().collect();
            c(
                &options.join(""),
                15.0,
                (options.len() as f32 * SEGMENT_ROOM + 6.0, SEGMENT_HEIGHT),
            )
        }
        // A field showing "Label: choice ▾"; the choice is a line of `options`.
        "Picker" => {
            let i = num(props, "selected").unwrap_or(-1.0);
            let choice = text(props, "options")
                .lines()
                .nth(i.max(0.0) as usize)
                .filter(|_| i >= 0.0)
                .unwrap_or("Choose");
            c(
                &format!("{}: {choice} ▾", text(props, "label")),
                16.0,
                (0.0, 22.0),
            )
        }
        // "Label: 12 Dec 2026", "Label: 10:30 PM": the widest it shows,
        // without formatting the date here.
        "DatePicker" => {
            let sample = match token(props, "shows") {
                Some("time") => "00:00 PM",
                Some("dateAndTime") => "00 Mmm 0000, 00:00 PM",
                _ => "00 Mmm 0000",
            };
            c(
                &format!("{}: {sample}", text(props, "label")),
                16.0,
                (0.0, 22.0),
            )
        }
        "Icon" => {
            let s = num(props, "size").unwrap_or(24.0);
            c("", 16.0, (s, s))
        }
        "Progress" if token(props, "style") == Some("ring") => c("", 16.0, (RING_SIZE, RING_SIZE)),
        "Slider" | "Progress" => c("", 16.0, (0.0, 24.0)),
        // As wide as it's given; the labels under the values are inside.
        "Chart" => c("", 16.0, (0.0, CHART_HEIGHT)),
        "QRCode" => c("", 16.0, (QR_SIZE, QR_SIZE)),
        // As far as its points reach.
        "Path" => {
            let far = text(props, "points")
                .lines()
                .filter_map(|l| {
                    let (x, y) = l.split_once(' ')?;
                    Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))
                })
                .filter(|p| p.0.is_finite() && p.1.is_finite())
                .fold((0.0f32, 0.0f32), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            c("", 16.0, far)
        }
        "Image" => c("", 16.0, (100.0, 100.0)),
        "Divider" => c("", 16.0, (0.0, 1.0)),
        _ => None,
    }
}

/// The room a `Screen` keeps for its bar: none when it has none, or the
/// content runs under it.
fn bar_room(props: &BTreeMap<String, Prop>) -> f32 {
    let tall = props.contains_key("subtitle");
    // `search:` puts a field under the title.
    let search = if props.contains_key("search") {
        SEARCH_BAR
    } else {
        0.0
    };
    // `bar:` says how much room the bar takes.
    let top = match props.get("bar") {
        Some(Prop::Token(t)) if t == "hidden" || t == "transparent" => 0.0,
        Some(Prop::Token(t)) if t == "large" => {
            if tall {
                LARGE_BAR + 24.0
            } else {
                LARGE_BAR
            }
        }
        _ => {
            if tall {
                72.0
            } else {
                56.0
            }
        }
    };
    top + search
}

/// How a kind of view lays out its children, with its props applied.
/// How far below the top of the app a modal screen's card starts.
pub const MODAL_TOP: f32 = 12.0;
/// The share of the app's height a sheet screen covers.
pub const SHEET_HEIGHT: f32 = 0.55;

/// How much lower a card's bar starts than a whole screen's, which has the
/// status bar above it.
pub const CARD_BAR: f32 = 12.0;

/// Height of the native tab bar under `Tabs`.
pub const TAB_BAR: f32 = 56.0;

/// A tab of `Tabs`: on top of the others, filling the area.
fn tab_style(mut s: Style, bar: f32) -> Style {
    s.position = taffy::Position::Absolute;
    s.inset = taffy::Rect {
        left: length(0.0),
        right: length(0.0),
        top: length(0.0),
        bottom: length(bar),
    };
    s
}

/// Nodes laid out on their own, not in their parent's flow: a `Sheet`
/// (shown in a dialog) and a `Menu`'s items (shown in a popup).
fn detached(parent_kind: &str, child_kind: &str) -> bool {
    child_kind == "Sheet" || parent_kind == "Menu"
}

/// How far off the screen a view drawn to share as a picture sits, in
/// points, left and up: nobody sees it, and it never makes a screen
/// scroll further.
pub const SNAPSHOT_AWAY: f32 = 100_000.0;

/// The height of a `Screen`'s search field (`search:`), under its title.
pub const SEARCH_BAR: f32 = 52.0;
/// A `bar: .large` screen's bar: the back button's row, then a big title.
pub const LARGE_BAR: f32 = 100.0;
/// The height of the row of `leading:` or `trailing:` buttons in a bar.
pub const BAR_ITEMS: f32 = 40.0;

/// The side of a view that's square unless told otherwise: a `QRCode`, a
/// `Progress(style: .ring)`.
fn square(kind: &str, props: &BTreeMap<String, Prop>) -> Option<f32> {
    match kind {
        "QRCode" => Some(QR_SIZE),
        "Progress" if token(props, "style") == Some("ring") => Some(RING_SIZE),
        _ => None,
    }
}

fn style(kind: &str, props: &BTreeMap<String, Prop>) -> Style {
    let mut s = Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        flex_shrink: 1.0,
        // As in native stacks, a child may shrink below its content's
        // width: text in a row wraps instead of running off the screen.
        min_size: Size {
            width: length(0.0),
            height: auto(),
        },
        ..Default::default()
    };
    match kind {
        "Row" => {
            s.flex_direction = FlexDirection::Row;
            s.align_items = AlignItems::CENTER;
        }
        "Stack" => {
            // Children on top of each other, in one grid cell. Given a
            // size, the cell is that size whatever is in it: a bigger
            // child is placed over its edges, not from its top corner.
            s.display = Display::Grid;
            let cell = || {
                vec![taffy::style_helpers::minmax(
                    length(0.0),
                    taffy::style_helpers::fr(1.0),
                )]
            };
            if num(props, "width").is_some() {
                s.grid_template_columns = cell();
            }
            if num(props, "height").is_some() {
                s.grid_template_rows = cell();
            }
        }
        "Grid" => {
            let n = num(props, "columns").unwrap_or(2.0).max(1.0) as u16;
            s.display = Display::Grid;
            s.grid_template_columns = vec![taffy::style_helpers::repeat(
                n,
                vec![taffy::style_helpers::fr(1.0)],
            )];
        }
        // Each tab fills the area above the native tab bar (padding set
        // in `restyle`, from `set_tab_bar`).
        "Tabs" => s.flex_grow = 1.0,
        // The native dialog draws it; it takes no room.
        "Alert" | "Confirm" => s.display = Display::None,
        // Sized like a button; its items show in a native popup.
        "Menu" => s.padding = pad(16.0, 10.0),
        "Spacer" => s.flex_grow = 1.0,
        // A game: a whole screen's fills it; one inside other views is as
        // wide as it's given and keeps the game's shape.
        "Canvas" => {
            if props.get("fill") == Some(&Prop::Bool(true)) {
                s.flex_grow = 1.0;
            } else if let (Some(w), Some(h)) = (num(props, "gameWidth"), num(props, "gameHeight")) {
                s.aspect_ratio = Some(w / h.max(1.0));
                s.align_self = Some(AlignSelf::STRETCH);
            }
        }
        // Takes the space it's given; its content can be taller and scrolls.
        // Sideways (`Scroll(.horizontal)`): as tall as its content, as wide
        // as it's given; the content runs on to the right.
        "Scroll" if token(props, "axis") == Some("horizontal") => {
            s.flex_direction = FlexDirection::Row;
            s.overflow.x = taffy::Overflow::Scroll;
            s.min_size.width = length(0.0);
            s.align_self = Some(AlignSelf::STRETCH);
            s.align_items = AlignItems::START;
        }
        "Scroll" => {
            s.flex_grow = 1.0;
            s.flex_basis = length(0.0);
            s.overflow.y = taffy::Overflow::Scroll;
            s.min_size.height = length(0.0);
        }
        "Divider" => s.align_self = Some(AlignSelf::STRETCH),
        // A plain button is its words, with nothing drawn round them: no
        // side padding, so they line up with the text above and below.
        "Button" if token(props, "style") == Some("plain") => s.padding = pad(0.0, 10.0),
        "Button" => s.padding = pad(16.0, 10.0),
        // Its box (padded) and its error are children: see `field_style`.
        "TextField" => {
            s.display = Display::Flex;
            s.flex_direction = FlexDirection::Column;
            s.min_size.width = length(80.0);
        }
        // A segmented picker is its control: `padding:` is room around it.
        "Picker" if token(props, "style") == Some("segmented") => {
            s.min_size.width = length(80.0);
        }
        "TextArea" | "Picker" | "DatePicker" => {
            s.padding = pad(12.0, 10.0);
            s.min_size.width = length(80.0);
        }
        "Banner" => {
            s.padding = pad(14.0, 12.0);
            s.gap.height = length(8.0);
        }
        // Native screens draw a toolbar with the title above the content.
        "Screen" => {
            s.padding.top = length(bar_room(props));
        }
        // `toast("Saved")`: across the screen near the bottom, clear of a
        // tab bar, over what's there.
        "Toast" => {
            s.position = Position::Absolute;
            s.padding = pad(16.0, 12.0);
            s.inset.left = length(16.0);
            s.inset.right = length(16.0);
            s.inset.bottom = length(TOAST_BOTTOM);
        }
        // `Share.image { ... }` (ADR-044): drawn far off the screen, as wide
        // as its content and at most the screen, as tall as it needs.
        "Snapshot" => {
            s.position = Position::Absolute;
            s.inset.left = length(-SNAPSHOT_AWAY);
            s.inset.top = length(-SNAPSHOT_AWAY);
            s.max_size.width = taffy::style_helpers::percent(1.0);
        }
        // `Screen(leading:, trailing:)`: a row of buttons at one end of the bar.
        "Bar" => {
            s.position = Position::Absolute;
            s.flex_direction = FlexDirection::Row;
            s.align_items = AlignItems::CENTER;
            s.gap.width = length(4.0);
            s.size.height = length(BAR_ITEMS);
            s.inset.top = length(8.0);
            if matches!(props.get("edge"), Some(Prop::Token(t)) if t == "leading") {
                s.inset.left = length(8.0);
            } else {
                s.inset.right = length(8.0);
            }
        }
        "Spinner" => s.padding = pad(16.0, 16.0),
        "Badge" => s.padding = pad(8.0, 3.0),
        "SectionHeader" => s.padding = pad(16.0, 6.0),
        // `List(columns: 3)` with its rows in the tree (no native list).
        "List"
            if !props.contains_key("count") && num(props, "columns").is_some_and(|c| c > 1.0) =>
        {
            let n = num(props, "columns").unwrap_or(1.0) as u16;
            s.display = Display::Grid;
            s.grid_template_columns = vec![taffy::style_helpers::repeat(
                n,
                vec![taffy::style_helpers::fr(1.0)],
            )];
        }
        // Clear of the dialog's rounded corners and grabber; its parts apart.
        "Sheet" => {
            s.padding = pad(20.0, 24.0);
            s.gap.height = length(12.0);
        }
        _ => {}
    }
    // A screen, the native `Screen` inside it, a native list (rows shown
    // as it scrolls) and a web view not given a size fill the space
    // they're given.
    if kind == "Screen"
        || props.contains_key("depth")
        || (kind == "List" && props.contains_key("count"))
        || (kind == "WebView"
            && num(props, "height").is_none()
            && num(props, "aspectRatio").is_none())
    {
        s.flex_grow = 1.0;
    }
    // A map takes the space left, and at least some, unless given a height.
    if matches!(kind, "Map" | "CameraView") && num(props, "height").is_none() {
        s.flex_grow = 1.0;
        s.min_size.height = length(200.0);
    }
    // Exactly that space, however long the content: a screen scrolls its
    // content rather than growing past the tab bar or the bottom of the
    // phone (a `Screen` inside a component, like `Tabs { HomeTab() }`).
    if kind == "Screen" || props.contains_key("depth") {
        s.flex_basis = length(0.0);
        s.min_size.height = length(0.0);
    }
    if let Some(g) = num(props, "gap") {
        s.gap = Size {
            width: length(g),
            height: length(g),
        };
    }
    if let Some(p) = num(props, "padding") {
        s.padding = pad(p, p);
    }
    if let Some(w) = num(props, "width") {
        s.size.width = length(w);
    }
    if let Some(h) = num(props, "height") {
        s.size.height = length(h);
    }
    if let Some(g) = num(props, "grow") {
        s.flex_grow = g;
        s.flex_basis = length(0.0);
        s.min_size.width = length(0.0);
    }
    // At least and at most so big.
    if let Some(v) = num(props, "minWidth") {
        s.min_size.width = length(v);
    }
    if let Some(v) = num(props, "minHeight") {
        s.min_size.height = length(v);
    }
    if let Some(v) = num(props, "maxWidth") {
        s.max_size.width = length(v);
    }
    if let Some(v) = num(props, "maxHeight") {
        s.max_size.height = length(v);
    }
    // Width over height: a 16:9 picture is `aspectRatio: 16 / 9`.
    if let Some(r) = num(props, "aspectRatio").filter(|r| *r > 0.0) {
        s.aspect_ratio = Some(r);
    } else if kind == "Video" && num(props, "height").is_none() {
        // A video is 16:9 unless told otherwise.
        s.aspect_ratio = Some(16.0 / 9.0);
    } else if kind == "Lottie" && num(props, "height").is_none() {
        // A Lottie animation is square unless told otherwise.
        s.aspect_ratio = Some(1.0);
    } else if let Some(side) = square(kind, props) {
        // A QR code and a ring are square: their own size, or as wide as
        // they're told.
        if num(props, "height").is_none() {
            s.aspect_ratio = Some(1.0);
            if num(props, "width").is_none() {
                s.size.width = length(side);
            }
        }
    }
    // `Row(wrap: true)`: what doesn't fit goes on to the next line.
    if kind == "Row" && props.get("wrap") == Some(&Prop::Bool(true)) {
        s.flex_wrap = taffy::FlexWrap::Wrap;
        s.align_content = taffy::AlignContent::FLEX_START;
    }

    match token(props, "align") {
        Some("start") => s.align_items = AlignItems::FLEX_START,
        Some("center") => s.align_items = AlignItems::CENTER,
        Some("end") => s.align_items = AlignItems::FLEX_END,
        Some("stretch") => s.align_items = AlignItems::STRETCH,
        _ => {}
    }
    match token(props, "justify") {
        Some("start") => s.justify_content = JustifyContent::FLEX_START,
        Some("center") => s.justify_content = JustifyContent::CENTER,
        Some("end") => s.justify_content = JustifyContent::FLEX_END,
        Some("spaceBetween") => s.justify_content = JustifyContent::SPACE_BETWEEN,
        _ => {}
    }
    s
}

fn pad(h: f32, v: f32) -> taffy::Rect<LengthPercentage> {
    taffy::Rect {
        left: length(h),
        right: length(h),
        top: length(v),
        bottom: length(v),
    }
}

#[cfg(test)]
mod tests;
