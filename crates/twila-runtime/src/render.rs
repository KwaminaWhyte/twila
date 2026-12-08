//! Views to nodes, and nodes to mount ops.
//!
//! A screen's first frame (and a new screen, a crash, a reload) runs its
//! whole `view` and diffs the nodes against the mounted ones. After that,
//! a change runs only what reads it (ADR-005's update plans, from
//! `twila-reactive`): a spot gives one property its new value; a block of
//! children whose shape depends on the change runs again and is diffed
//! alone. [`Subs`] keeps, per node, what to run. Children are matched by
//! key: a list row's `id`, else its position and kind.

use std::collections::{BTreeMap, HashMap};

use std::rc::Rc;
use twila_ui_proto::{NodeId, Op, Prop};
use twila_vm::{InstanceId, Value, ViewNode};

/// What brings one node up to date after a change.
#[derive(Debug, Clone, Default)]
pub struct Subs {
    /// Properties a spot computes: name, closure.
    pub spots: Vec<(String, Value)>,
    /// Properties bound to a place (`text: $draft`): name, binding.
    pub binds: Vec<(String, Value)>,
    /// A `Picker`, as the view made it: its selection is a binding too.
    pub picker: Option<Rc<ViewNode>>,
    /// A `Map`, as the view made it: its center is a binding.
    pub map: Option<Rc<ViewNode>>,
    /// How its children are made.
    pub region: Option<Region>,
}

impl Subs {
    pub fn is_empty(&self) -> bool {
        self.spots.is_empty()
            && self.binds.is_empty()
            && self.picker.is_none()
            && self.map.is_none()
            && self.region.is_none()
    }
}

/// The children of a node, as the parts that make them, in order.
#[derive(Debug, Clone)]
pub struct Region {
    /// The instance whose view made them: components inside belong to it.
    pub owner: InstanceId,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone)]
pub enum Part {
    /// A screen's or component's whole `view`.
    View(InstanceId),
    /// A block of children (`content`, `actions`): the closure, and where
    /// it is in the view.
    Block(Value, String),
    /// A screen's bar buttons (`Screen(leading:, trailing:)`): the
    /// closure, where it is, and which end of the bar. They go in a `Bar`
    /// node of their own.
    Bar(Value, String, &'static str),
    /// A game's canvas: drawn by the game's frames, never by the views.
    Game(InstanceId),
    /// A `RichText`'s article, as the view made it (ADR-040).
    Rich(Rc<ViewNode>),
    /// A list's rows.
    Rows {
        items: Value,
        row: Value,
        path: String,
        /// `sections: { it.day }`: each item's section title.
        sections: Option<Value>,
    },
}

/// A node as the view describes it.
#[derive(Debug, Clone)]
pub struct RNode {
    pub kind: String,
    pub key: String,
    pub props: BTreeMap<String, Prop>,
    /// `tap` (a function), `change` (a binding).
    pub handlers: Vec<(&'static str, Value)>,
    pub children: Vec<RNode>,
    pub subs: Subs,
}

impl RNode {
    pub fn new(kind: impl Into<String>, key: String) -> RNode {
        RNode {
            kind: kind.into(),
            key,
            props: BTreeMap::new(),
            handlers: Vec::new(),
            children: Vec::new(),
            subs: Subs::default(),
        }
    }
}

/// A node the host has.
#[derive(Debug, Clone)]
pub struct Mounted {
    pub id: NodeId,
    pub kind: String,
    pub key: String,
    pub props: BTreeMap<String, Prop>,
    pub children: Vec<Mounted>,
}

pub struct Differ<'a> {
    pub next_id: &'a mut NodeId,
    pub ops: &'a mut Vec<Op>,
    pub handlers: &'a mut HashMap<NodeId, Vec<(&'static str, Value)>>,
    pub subs: &'a mut HashMap<NodeId, Rc<Subs>>,
}

impl Differ<'_> {
    fn fresh(&mut self) -> NodeId {
        *self.next_id += 1;
        *self.next_id
    }

    /// Create `n` and everything inside it (detached).
    pub fn mount(&mut self, n: RNode) -> Mounted {
        let id = self.fresh();
        self.ops.push(Op::Create {
            id,
            kind: n.kind.clone(),
        });
        for (k, v) in &n.props {
            self.ops.push(Op::Set {
                id,
                name: k.clone(),
                value: v.clone(),
            });
        }
        if !n.handlers.is_empty() {
            self.handlers.insert(id, n.handlers);
        }
        if !n.subs.is_empty() {
            self.subs.insert(id, Rc::new(n.subs));
        }
        let mut children = Vec::new();
        for (i, c) in n.children.into_iter().enumerate() {
            let m = self.mount(c);
            self.ops.push(Op::Insert {
                parent: id,
                index: i as u32,
                child: m.id,
            });
            children.push(m);
        }
        Mounted {
            id,
            kind: n.kind,
            key: n.key,
            props: n.props,
            children,
        }
    }

    /// Forget the handlers of a removed subtree.
    fn forget(&mut self, m: &Mounted) {
        self.handlers.remove(&m.id);
        self.subs.remove(&m.id);
        for c in &m.children {
            self.forget(c);
        }
    }

    /// Update `old` (same kind) to look like `new`.
    pub fn patch(&mut self, mut old: Mounted, new: RNode) -> Mounted {
        let id = old.id;
        for (k, v) in &new.props {
            if old.props.get(k) != Some(v) {
                self.ops.push(Op::Set {
                    id,
                    name: k.clone(),
                    value: v.clone(),
                });
            }
        }
        for k in old.props.keys() {
            if !new.props.contains_key(k) {
                self.ops.push(Op::Unset {
                    id,
                    name: k.clone(),
                });
            }
        }
        old.props = new.props;
        if new.handlers.is_empty() {
            self.handlers.remove(&id);
        } else {
            self.handlers.insert(id, new.handlers);
        }
        if new.subs.is_empty() {
            self.subs.remove(&id);
        } else {
            self.subs.insert(id, Rc::new(new.subs));
        }
        old.children = self.patch_children(id, std::mem::take(&mut old.children), new.children);
        old
    }

    /// Update the children of node `id` from `old` to `new`.
    pub fn patch_children(
        &mut self,
        id: NodeId,
        mut old: Vec<Mounted>,
        new: Vec<RNode>,
    ) -> Vec<Mounted> {
        // The same children in the same order (most updates, and a
        // recycled list row): patch each in place, with no lookups.
        if old.len() == new.len()
            && old
                .iter()
                .zip(&new)
                .all(|(o, n)| o.key == n.key && o.kind == n.kind)
        {
            return old
                .into_iter()
                .zip(new)
                .map(|(o, n)| self.patch(o, n))
                .collect();
        }
        // Children, matched by key and kind. `old` is in the host's order.
        let old_pos: HashMap<NodeId, usize> =
            old.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        let mut pool: HashMap<(String, String), Mounted> = old
            .drain(..)
            .map(|c| ((c.key.clone(), c.kind.clone()), c))
            .collect();
        let mut kept: Vec<(bool, Mounted)> = Vec::new();
        for c in new {
            match pool.remove(&(c.key.clone(), c.kind.clone())) {
                Some(m) => kept.push((true, self.patch(m, c))),
                None => kept.push((false, self.mount(c))),
            }
        }
        // What's left in the pool is gone.
        let mut gone: Vec<Mounted> = pool.into_values().collect();
        gone.sort_by_key(|m| old_pos[&m.id]);
        for g in gone {
            self.forget(&g);
            self.ops.push(Op::Remove {
                parent: id,
                child: g.id,
            });
        }
        // The host now has the kept old children in their old order. Insert
        // the new ones and move the others where they belong.
        let mut attached: Vec<NodeId> = kept
            .iter()
            .filter(|(was, _)| *was)
            .map(|(_, m)| m.id)
            .collect();
        attached.sort_by_key(|id| old_pos[id]);
        for (i, (was, m)) in kept.iter().enumerate() {
            if *was {
                let at = attached.iter().position(|x| *x == m.id).unwrap_or(i);
                if at != i {
                    attached.remove(at);
                    attached.insert(i, m.id);
                    self.ops.push(Op::Move {
                        parent: id,
                        child: m.id,
                        index: i as u32,
                    });
                }
            } else {
                attached.insert(i, m.id);
                self.ops.push(Op::Insert {
                    parent: id,
                    index: i as u32,
                    child: m.id,
                });
            }
        }
        kept.into_iter().map(|(_, m)| m).collect()
    }
}
