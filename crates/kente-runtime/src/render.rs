//! Views to nodes, and nodes to mount ops.
//!
//! The dev runtime re-runs the current screen's `view` after an event that
//! changed state, then diffs the new nodes against the mounted ones, so the
//! host gets only what changed (ADR-005's runtime tracking; compiled update
//! plans come in Phase 4). Children are matched by key: a list row's `id`,
//! else its position and kind.

use std::collections::{BTreeMap, HashMap};

use kente_ui_proto::{NodeId, Op, Prop};
use kente_vm::Value;

/// A node as the view describes it.
#[derive(Debug, Clone)]
pub struct RNode {
    pub kind: String,
    pub key: String,
    pub props: BTreeMap<String, Prop>,
    /// `tap` (a function), `change` (a binding).
    pub handlers: Vec<(&'static str, Value)>,
    pub children: Vec<RNode>,
}

impl RNode {
    pub fn new(kind: impl Into<String>, key: String) -> RNode {
        RNode {
            kind: kind.into(),
            key,
            props: BTreeMap::new(),
            handlers: Vec::new(),
            children: Vec::new(),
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

        // Children, matched by key and kind. `old.children` is in the
        // host's order.
        let old_pos: HashMap<NodeId, usize> = old
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id, i))
            .collect();
        let mut pool: HashMap<(String, String), Mounted> = old
            .children
            .drain(..)
            .map(|c| ((c.key.clone(), c.kind.clone()), c))
            .collect();
        let mut kept: Vec<(bool, Mounted)> = Vec::new();
        for c in new.children {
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
        old.children = kept.into_iter().map(|(_, m)| m).collect();
        old
    }
}
