//! The mount-op buffer (docs/03 §2): how the runtime tells a host what to
//! change in its native views. A frame's changes are one buffer:
//! `K`, the format version, then ops.
//!
//! Every number is little-endian; a string is a `u32` byte length and UTF-8.
//! [`decode`] checks everything and never panics on bad input (it's fuzzed),
//! and [`Tree`] is a host that applies ops to plain memory, used by the
//! headless host, the driver and tests.

use std::collections::BTreeMap;
use std::fmt::Write;

pub mod runs;

/// Bump when the encoding changes; hosts refuse other versions.
/// 2 added [`Op::Frame`].
pub const VERSION: u8 = 3;

pub type NodeId = u32;

#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Str(String),
    Num(f64),
    Bool(bool),
    /// `#0B6E4F`
    Color(String),
    /// A theme token or built-in case: `title`, `center`.
    Token(String),
    Point(f64, f64),
}

impl std::fmt::Display for Prop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Prop::Str(s) => write!(f, "{s:?}"),
            Prop::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{n}")
                }
            }
            Prop::Bool(b) => write!(f, "{b}"),
            Prop::Color(c) => f.write_str(c),
            Prop::Token(t) => write!(f, ".{t}"),
            Prop::Point(x, y) => write!(f, "({x}, {y})"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A new, detached node.
    Create {
        id: NodeId,
        kind: String,
    },
    Set {
        id: NodeId,
        name: String,
        value: Prop,
    },
    Unset {
        id: NodeId,
        name: String,
    },
    /// Attach a detached node as `parent`'s child at `index`.
    Insert {
        parent: NodeId,
        index: u32,
        child: NodeId,
    },
    /// Detach `child` from `parent` and destroy it and everything inside.
    Remove {
        parent: NodeId,
        child: NodeId,
    },
    /// Move an attached child to `index` among its siblings.
    Move {
        parent: NodeId,
        child: NodeId,
        index: u32,
    },
    /// Show this node as the whole screen.
    Root {
        id: NodeId,
    },
    /// Where the node goes, in points, relative to its parent. Hosts that
    /// lay out with `kente-layout` get one after any change that moves or
    /// resizes the node.
    Frame {
        id: NodeId,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    /// The changes after this, up to the end of the buffer, animate:
    /// `animate(.spring) { ... }`. `curve` is `smooth`, `spring`, `bouncy`
    /// or `quick`; `duration` in seconds (0: the curve's own).
    Animate {
        curve: String,
        duration: f32,
    },
}

pub fn encode(ops: &[Op]) -> Vec<u8> {
    let mut out = vec![b'K', VERSION];
    let u32_ = |out: &mut Vec<u8>, n: u32| out.extend_from_slice(&n.to_le_bytes());
    let str_ = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    for op in ops {
        match op {
            Op::Create { id, kind } => {
                out.push(1);
                u32_(&mut out, *id);
                str_(&mut out, kind);
            }
            Op::Set { id, name, value } => {
                out.push(2);
                u32_(&mut out, *id);
                str_(&mut out, name);
                match value {
                    Prop::Str(s) => {
                        out.push(1);
                        str_(&mut out, s);
                    }
                    Prop::Num(n) => {
                        out.push(2);
                        out.extend_from_slice(&n.to_le_bytes());
                    }
                    Prop::Bool(b) => {
                        out.push(3);
                        out.push(*b as u8);
                    }
                    Prop::Color(c) => {
                        out.push(4);
                        str_(&mut out, c);
                    }
                    Prop::Token(t) => {
                        out.push(5);
                        str_(&mut out, t);
                    }
                    Prop::Point(x, y) => {
                        out.push(6);
                        out.extend_from_slice(&x.to_le_bytes());
                        out.extend_from_slice(&y.to_le_bytes());
                    }
                }
            }
            Op::Unset { id, name } => {
                out.push(3);
                u32_(&mut out, *id);
                str_(&mut out, name);
            }
            Op::Insert {
                parent,
                index,
                child,
            } => {
                out.push(4);
                u32_(&mut out, *parent);
                u32_(&mut out, *index);
                u32_(&mut out, *child);
            }
            Op::Remove { parent, child } => {
                out.push(5);
                u32_(&mut out, *parent);
                u32_(&mut out, *child);
            }
            Op::Move {
                parent,
                child,
                index,
            } => {
                out.push(6);
                u32_(&mut out, *parent);
                u32_(&mut out, *child);
                u32_(&mut out, *index);
            }
            Op::Root { id } => {
                out.push(7);
                u32_(&mut out, *id);
            }
            Op::Frame {
                id,
                x,
                y,
                width,
                height,
            } => {
                out.push(8);
                u32_(&mut out, *id);
                for v in [x, y, width, height] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            Op::Animate { curve, duration } => {
                out.push(9);
                str_(&mut out, curve);
                out.extend_from_slice(&duration.to_le_bytes());
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    NotAnOpBuffer,
    /// Made by a different version of Kente.
    Version(u8),
    /// The buffer ends in the middle of an op.
    Truncated,
    BadTag(u8),
    BadText,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::NotAnOpBuffer => f.write_str("not a Kente op buffer"),
            DecodeError::Version(v) => {
                write!(f, "op buffer version {v}, but this host reads {VERSION}")
            }
            DecodeError::Truncated => f.write_str("the op buffer ends too early"),
            DecodeError::BadTag(t) => write!(f, "unknown op tag {t}"),
            DecodeError::BadText => f.write_str("text in the op buffer isn't UTF-8"),
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.i.checked_add(n).ok_or(DecodeError::Truncated)?;
        let s = self.b.get(self.i..end).ok_or(DecodeError::Truncated)?;
        self.i = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f64(&mut self) -> Result<f64, DecodeError> {
        let s = self.take(8)?;
        let mut a = [0; 8];
        a.copy_from_slice(s);
        Ok(f64::from_le_bytes(a))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let n = self.u32()? as usize;
        let s = self.take(n)?;
        String::from_utf8(s.to_vec()).map_err(|_| DecodeError::BadText)
    }
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    match bytes {
        [b'K', VERSION, ..] => {}
        [b'K', v, ..] => return Err(DecodeError::Version(*v)),
        _ => return Err(DecodeError::NotAnOpBuffer),
    }
    let mut r = Reader { b: bytes, i: 2 };
    let mut ops = Vec::new();
    while r.i < bytes.len() {
        let op = match r.u8()? {
            1 => Op::Create {
                id: r.u32()?,
                kind: r.str()?,
            },
            2 => {
                let id = r.u32()?;
                let name = r.str()?;
                let value = match r.u8()? {
                    1 => Prop::Str(r.str()?),
                    2 => Prop::Num(r.f64()?),
                    3 => match r.u8()? {
                        0 => Prop::Bool(false),
                        1 => Prop::Bool(true),
                        b => return Err(DecodeError::BadTag(b)),
                    },
                    4 => Prop::Color(r.str()?),
                    5 => Prop::Token(r.str()?),
                    6 => Prop::Point(r.f64()?, r.f64()?),
                    t => return Err(DecodeError::BadTag(t)),
                };
                Op::Set { id, name, value }
            }
            3 => Op::Unset {
                id: r.u32()?,
                name: r.str()?,
            },
            4 => Op::Insert {
                parent: r.u32()?,
                index: r.u32()?,
                child: r.u32()?,
            },
            5 => Op::Remove {
                parent: r.u32()?,
                child: r.u32()?,
            },
            6 => Op::Move {
                parent: r.u32()?,
                child: r.u32()?,
                index: r.u32()?,
            },
            7 => Op::Root { id: r.u32()? },
            8 => Op::Frame {
                id: r.u32()?,
                x: r.f32()?,
                y: r.f32()?,
                width: r.f32()?,
                height: r.f32()?,
            },
            9 => Op::Animate {
                curve: r.str()?,
                duration: r.f32()?,
            },
            t => return Err(DecodeError::BadTag(t)),
        };
        ops.push(op);
    }
    Ok(ops)
}

// ------------------------------------------------------------------ tree

/// The kind of a node for an app's own screen, component or game
/// (`@Menu`): never a built-in view's, whatever the app calls it, so hosts
/// and layout treat it as a plain container. Dumps show the bare name.
pub fn ui_kind(name: &str) -> String {
    format!("@{name}")
}

/// Whether `kind` is an app's own screen, component or game.
pub fn is_ui_kind(kind: &str) -> bool {
    kind.starts_with('@')
}

/// The prop a host's tab bar keeps on a `Tabs` node in a tree: which tab
/// shows (0 when unset). The runtime doesn't send it; hosts and the
/// headless host write it so the driver sees what a person sees.
pub const SHOWN_TAB: &str = "shownTab";

/// The prop of a screen pushed inside a tab (`Tabs(stacks: true)`): which
/// tab's stack it's on.
pub const SCREEN_TAB: &str = "tab";

/// The tab a `Tabs` shows: what `selection:` says when it's bound, else
/// the one last picked.
pub fn shown_tab(tabs: &Node) -> usize {
    match tabs.props.get("selection").or(tabs.props.get(SHOWN_TAB)) {
        Some(Prop::Num(i)) => i.max(0.0) as usize,
        _ => 0,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: String,
    pub props: BTreeMap<String, Prop>,
    pub children: Vec<NodeId>,
    pub parent: Option<NodeId>,
    /// x, y, width, height from the last [`Op::Frame`].
    pub frame: Option<[f32; 4]>,
}

/// A host that keeps the views in memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub nodes: BTreeMap<NodeId, Node>,
    pub root: Option<NodeId>,
}

/// An op that doesn't fit the tree: a bug in the runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyError(pub String);

impl Tree {
    /// Apply every op. One that doesn't fit is skipped, not the ops after
    /// it, so one bad op can't leave a mirror stale for good; the error
    /// names each one skipped, a line each.
    pub fn apply_all(&mut self, ops: &[Op]) -> Result<(), ApplyError> {
        let mut skipped = Vec::new();
        for op in ops {
            if let Err(e) = self.apply(op) {
                skipped.push(format!("{}, skipped {op:?}", e.0));
            }
        }
        if skipped.is_empty() {
            Ok(())
        } else {
            Err(ApplyError(skipped.join("\n")))
        }
    }

    pub fn apply(&mut self, op: &Op) -> Result<(), ApplyError> {
        let err = |m: String| Err(ApplyError(m));
        match op {
            Op::Create { id, kind } => {
                if self.nodes.contains_key(id) {
                    return err(format!("node {id} already exists"));
                }
                self.nodes.insert(
                    *id,
                    Node {
                        kind: kind.clone(),
                        props: BTreeMap::new(),
                        children: Vec::new(),
                        parent: None,
                        frame: None,
                    },
                );
            }
            Op::Set { id, name, value } => match self.nodes.get_mut(id) {
                Some(n) => {
                    n.props.insert(name.clone(), value.clone());
                }
                None => return err(format!("no node {id}")),
            },
            Op::Unset { id, name } => match self.nodes.get_mut(id) {
                Some(n) => {
                    n.props.remove(name);
                }
                None => return err(format!("no node {id}")),
            },
            Op::Insert {
                parent,
                index,
                child,
            } => {
                if parent == child || self.is_inside(*parent, *child) {
                    return err(format!("node {child} can't go inside itself"));
                }
                match self.nodes.get(child) {
                    None => return err(format!("no node {child}")),
                    Some(c) if c.parent.is_some() || self.root == Some(*child) => {
                        return err(format!("node {child} is already attached"));
                    }
                    _ => {}
                }
                let Some(p) = self.nodes.get_mut(parent) else {
                    return err(format!("no node {parent}"));
                };
                let i = *index as usize;
                if i > p.children.len() {
                    return err(format!("index {i} is past node {parent}'s children"));
                }
                p.children.insert(i, *child);
                if let Some(c) = self.nodes.get_mut(child) {
                    c.parent = Some(*parent);
                }
            }
            Op::Remove { parent, child } => {
                let Some(p) = self.nodes.get_mut(parent) else {
                    return err(format!("no node {parent}"));
                };
                let Some(i) = p.children.iter().position(|c| c == child) else {
                    return err(format!("node {child} isn't in node {parent}"));
                };
                p.children.remove(i);
                self.destroy(*child);
            }
            Op::Move {
                parent,
                child,
                index,
            } => {
                let Some(p) = self.nodes.get_mut(parent) else {
                    return err(format!("no node {parent}"));
                };
                let Some(i) = p.children.iter().position(|c| c == child) else {
                    return err(format!("node {child} isn't in node {parent}"));
                };
                let to = *index as usize;
                if to >= p.children.len() {
                    return err(format!("index {to} is past node {parent}'s children"));
                }
                let c = p.children.remove(i);
                p.children.insert(to, c);
            }
            Op::Frame {
                id,
                x,
                y,
                width,
                height,
            } => match self.nodes.get_mut(id) {
                Some(n) => n.frame = Some([*x, *y, *width, *height]),
                None => return err(format!("no node {id}")),
            },
            // How the changes show, not what they are.
            Op::Animate { .. } => {}
            Op::Root { id } => {
                match self.nodes.get(id) {
                    None => return err(format!("no node {id}")),
                    Some(n) if n.parent.is_some() => {
                        return err(format!("node {id} is inside another node"));
                    }
                    _ => {}
                }
                if let Some(old) = self.root
                    && old != *id
                {
                    self.destroy(old);
                }
                self.root = Some(*id);
            }
        }
        Ok(())
    }

    /// `node` is `ancestor` or inside it.
    fn is_inside(&self, node: NodeId, ancestor: NodeId) -> bool {
        let mut at = Some(node);
        let mut steps = 0;
        while let Some(n) = at {
            if n == ancestor {
                return true;
            }
            at = self.nodes.get(&n).and_then(|n| n.parent);
            steps += 1;
            if steps > self.nodes.len() {
                return false;
            }
        }
        false
    }

    fn destroy(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if let Some(node) = self.nodes.remove(&n) {
                stack.extend(node.children);
            }
        }
        if self.root == Some(id) {
            self.root = None;
        }
    }

    /// One line per node, indented: `Button #4 label="Tap me"`.
    pub fn dump(&self) -> String {
        self.dump_with(&|_| String::new())
    }

    /// The tree as text, with `extra(id)` after each node's name.
    pub fn dump_with(&self, extra: &dyn Fn(NodeId) -> String) -> String {
        self.dump_rows(extra, &|_| Vec::new())
    }

    /// The tree as text, with the rows a native list holds (`rows(list)`:
    /// cells laid out on their own) under each list.
    pub fn dump_rows(
        &self,
        extra: &dyn Fn(NodeId) -> String,
        rows: &dyn Fn(NodeId) -> Vec<NodeId>,
    ) -> String {
        let mut out = String::new();
        if let Some(r) = self.root {
            self.dump_node(r, 0, extra, rows, &mut out);
        }
        out
    }

    fn dump_node(
        &self,
        id: NodeId,
        depth: usize,
        extra: &dyn Fn(NodeId) -> String,
        rows: &dyn Fn(NodeId) -> Vec<NodeId>,
        out: &mut String,
    ) {
        let Some(n) = self.nodes.get(&id) else {
            return;
        };
        // `@Menu` (an app's own UI) and `+Stars` (a native view) show bare.
        let kind = n.kind.trim_start_matches(['@', '+']);
        let _ = write!(out, "{}{kind} #{id}{}", "  ".repeat(depth), extra(id));
        for (k, v) in &n.props {
            let _ = write!(out, " {k}={v}");
        }
        // A screen under the top of the navigation stack (the `App`
        // root's children, bottom first): one line, as it isn't showing.
        if self.under_top(id) {
            out.push_str(" (under the screen showing)\n");
            return;
        }
        out.push('\n');
        for c in n.children.iter().copied().chain(rows(id)) {
            self.dump_node(c, depth + 1, extra, rows, out);
        }
    }

    /// The screens of the navigation stack that show, bottom first: the
    /// `App` root's children but the leave guard's dialog; with a stack
    /// per tab (`Tabs(stacks: true)`, ADR-020), only the tab showing's
    /// screens of those pushed inside a tab (they carry `tab`).
    pub fn stack(&self) -> Vec<NodeId> {
        let Some(app) = self.root.and_then(|r| self.nodes.get(&r)) else {
            return Vec::new();
        };
        if app.kind != "App" {
            return Vec::new();
        }
        let tabbed = app.children.iter().any(|c| {
            self.nodes
                .get(c)
                .is_some_and(|n| n.props.contains_key(SCREEN_TAB))
        });
        let shown = if tabbed {
            self.stack_tabs().map(|t| shown_tab(&self.nodes[&t]))
        } else {
            None
        };
        app.children
            .iter()
            .copied()
            .filter(|c| {
                self.nodes.get(c).is_some_and(|n| {
                    n.kind != "Confirm"
                        && match n.props.get(SCREEN_TAB) {
                            Some(Prop::Num(t)) => shown == Some(*t as usize),
                            _ => true,
                        }
                })
            })
            .collect()
    }

    /// The first screen's `Tabs(stacks: true)`, if it has one.
    pub fn stack_tabs(&self) -> Option<NodeId> {
        let app = self.root.and_then(|r| self.nodes.get(&r))?;
        // Depth first, as the runtime looks; tabs aren't looked inside.
        let mut todo = vec![*app.children.first()?];
        while let Some(id) = todo.pop() {
            let Some(n) = self.nodes.get(&id) else {
                continue;
            };
            if n.kind == "Tabs" {
                if n.props.get("stacks") == Some(&Prop::Bool(true)) {
                    return Some(id);
                }
                continue;
            }
            todo.extend(n.children.iter().rev());
        }
        None
    }

    /// Under the screen showing, so out of sight: a screen the runtime
    /// keeps mounted (a child of the `App` root not on top, or on another
    /// tab's stack); or, while a screen pushed inside a tab shows, that
    /// tab's own content (its bar still shows).
    pub fn under_top(&self, id: NodeId) -> bool {
        let Some(app) = self.root.and_then(|r| self.nodes.get(&r)) else {
            return false;
        };
        if app.kind != "App" {
            return false;
        }
        // Only the app's screens and a tab bar's tabs can be under it.
        let Some(parent) = self.nodes.get(&id).and_then(|n| n.parent) else {
            return false;
        };
        let by_tabs = self.nodes.get(&parent).is_some_and(|p| p.kind == "Tabs");
        if Some(parent) != self.root && !by_tabs {
            return false;
        }
        let stack = self.stack();
        let top = stack.last().copied();
        let in_tab = |s: Option<NodeId>| {
            s.and_then(|s| self.nodes.get(&s))
                .is_some_and(|n| n.props.contains_key(SCREEN_TAB))
        };
        if app.children.contains(&id) {
            let Some(n) = self.nodes.get(&id) else {
                return false;
            };
            // The first screen shows its tab bar under a tab's screen.
            let first = app.children.first() == Some(&id);
            return n.kind != "Confirm" && top != Some(id) && !(first && in_tab(top));
        }
        if in_tab(top)
            && let Some(tabs) = self.stack_tabs()
            && let Some(p) = self.nodes.get(&id).and_then(|n| n.parent)
            && p == tabs
        {
            return self.nodes[&tabs]
                .children
                .get(shown_tab(&self.nodes[&tabs]))
                == Some(&id);
        }
        false
    }

    /// Nodes in depth-first order from the root.
    pub fn walk(&self) -> Vec<NodeId> {
        match self.root {
            Some(r) => self.walk_from(r),
            None => Vec::new(),
        }
    }

    /// Nodes in depth-first order from the root, with the rows a native
    /// list holds (`rows(list)`) after its children.
    pub fn walk_rows(&self, rows: &dyn Fn(NodeId) -> Vec<NodeId>) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack: Vec<NodeId> = self.root.into_iter().collect();
        while let Some(n) = stack.pop() {
            out.push(n);
            if let Some(node) = self.nodes.get(&n) {
                let mut next: Vec<NodeId> = node.children.iter().copied().chain(rows(n)).collect();
                next.reverse();
                stack.extend(next);
            }
        }
        out
    }

    /// Nodes in depth-first order from `start` (a detached list cell too).
    pub fn walk_from(&self, start: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack: Vec<NodeId> = vec![start];
        while let Some(n) = stack.pop() {
            out.push(n);
            if let Some(node) = self.nodes.get(&n) {
                stack.extend(node.children.iter().rev());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Op> {
        vec![
            Op::Create {
                id: 1,
                kind: "Column".into(),
            },
            Op::Set {
                id: 1,
                name: "gap".into(),
                value: Prop::Num(16.0),
            },
            Op::Create {
                id: 2,
                kind: "Text".into(),
            },
            Op::Set {
                id: 2,
                name: "value".into(),
                value: Prop::Str("Tapped 0 times".into()),
            },
            Op::Create {
                id: 3,
                kind: "Button".into(),
            },
            Op::Set {
                id: 3,
                name: "label".into(),
                value: Prop::Str("Tap me".into()),
            },
            Op::Insert {
                parent: 1,
                index: 0,
                child: 2,
            },
            Op::Insert {
                parent: 1,
                index: 1,
                child: 3,
            },
            Op::Root { id: 1 },
            Op::Frame {
                id: 1,
                x: 0.0,
                y: 8.5,
                width: 390.0,
                height: 44.0,
            },
        ]
    }

    #[test]
    fn round_trips() {
        let ops = sample();
        assert_eq!(decode(&encode(&ops)), Ok(ops));
    }

    #[test]
    fn applies_to_a_tree() {
        let mut t = Tree::default();
        t.apply_all(&sample()).unwrap();
        assert_eq!(
            t.dump(),
            "Column #1 gap=16\n  Text #2 value=\"Tapped 0 times\"\n  Button #3 label=\"Tap me\"\n"
        );
        t.apply(&Op::Move {
            parent: 1,
            child: 3,
            index: 0,
        })
        .unwrap();
        t.apply(&Op::Remove {
            parent: 1,
            child: 2,
        })
        .unwrap();
        assert_eq!(t.dump(), "Column #1 gap=16\n  Button #3 label=\"Tap me\"\n");
        assert!(!t.nodes.contains_key(&2));
    }

    #[test]
    fn refuses_bad_buffers_and_ops() {
        assert_eq!(decode(b"xx"), Err(DecodeError::NotAnOpBuffer));
        assert_eq!(decode(&[b'K', 99]), Err(DecodeError::Version(99)));
        let mut b = encode(&sample());
        b.truncate(b.len() - 2);
        assert_eq!(decode(&b), Err(DecodeError::Truncated));
        // Found by fuzzing: a Bool byte other than 0 or 1 wouldn't re-encode
        // to the same buffer.
        let bad_bool = [b'K', VERSION, 2, 0, 0, 0, 0, 1, 0, 0, 0, b'x', 3, 9];
        assert_eq!(decode(&bad_bool), Err(DecodeError::BadTag(9)));
        let mut t = Tree::default();
        t.apply_all(&sample()).unwrap();
        assert!(
            t.apply(&Op::Insert {
                parent: 2,
                index: 0,
                child: 1
            })
            .is_err()
        );
        assert!(
            t.apply(&Op::Create {
                id: 1,
                kind: "X".into()
            })
            .is_err()
        );
    }

    #[test]
    fn a_bad_op_is_skipped_not_the_rest() {
        let mut t = Tree::default();
        let mut ops = vec![Op::Set {
            id: 99,
            name: "loadingMore".into(),
            value: Prop::Bool(false),
        }];
        ops.extend(sample());
        let e = t.apply_all(&ops).unwrap_err();
        assert!(e.0.starts_with("no node 99, skipped Set"), "{}", e.0);
        assert_eq!(e.0.lines().count(), 1);
        assert!(
            t.dump().contains("Button #3 label=\"Tap me\""),
            "{}",
            t.dump()
        );
    }
}
