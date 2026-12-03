//! The headless host: the runtime plus a [`Tree`] that applies its mount
//! ops, with the operations `kente drive` and UI tests use. Nodes are found
//! by what a person sees: a button's label, a field's placeholder, a text.

use kente_ui_proto::{Node, NodeId, Prop, Tree};
use kente_vm::bytecode::Module;

use crate::{Mock, Runtime, Storage};

pub struct Headless {
    pub rt: Runtime,
    pub tree: Tree,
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
];

impl Headless {
    pub fn new(module: Module, storage: Box<dyn Storage>, mocks: Vec<Mock>) -> Headless {
        let mut rt = Runtime::new(module, storage);
        for m in mocks {
            rt.add_mock(m);
        }
        Headless {
            rt,
            tree: Tree::default(),
        }
    }

    pub fn launch(&mut self) {
        self.rt.launch(None);
        self.sync();
    }

    /// Apply the runtime's latest ops to the tree.
    pub fn sync(&mut self) {
        let ops = self.rt.take_ops();
        if let Err(e) = self.tree.apply_all(&ops) {
            self.rt.log.push(format!("host: {}", e.0));
        }
    }

    pub fn dump(&self) -> String {
        self.tree.dump()
    }

    fn shows(n: &Node, text: &str, exact: bool) -> bool {
        SHOWN.iter().any(|k| match n.props.get(*k) {
            Some(Prop::Str(s)) => {
                if exact {
                    s == text
                } else {
                    s.contains(text)
                }
            }
            _ => false,
        })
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
        let order = self.tree.walk();
        for exact in [true, false] {
            for id in &order {
                let n = &self.tree.nodes[id];
                if Self::shows(n, query, exact) && self.rt.handler(*id, event).is_some() {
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
        let verb = if event == "tap" { "tap" } else { "type into" };
        Err(format!("nothing to {verb} shows \"{query}\""))
    }

    pub fn tap(&mut self, query: &str) -> Result<(), String> {
        let id = self.find(query, "tap")?;
        self.rt.tap(id)?;
        self.sync();
        Ok(())
    }

    /// Type into a text field, or set a control's value.
    pub fn set(&mut self, query: &str, value: Prop) -> Result<(), String> {
        let id = self.find(query, "change")?;
        self.rt.change(id, value)?;
        self.sync();
        Ok(())
    }

    /// Some node shows this text.
    pub fn sees(&self, text: &str) -> bool {
        self.tree
            .nodes
            .values()
            .any(|n| Self::shows(n, text, false))
    }

    /// Let virtual time pass until the text shows, for up to `timeout`
    /// seconds.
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
            self.rt.advance(step);
            self.sync();
            waited += step;
        }
    }
}
