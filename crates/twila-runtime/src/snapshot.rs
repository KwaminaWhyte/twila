//! `Share.image { ... }` (ADR-044): a view drawn as a picture, as the
//! phone draws it, and shared.
//!
//! The runtime draws the view as a `Snapshot` node under the screen
//! showing, laid out far off the screen (so nobody sees it) as wide as its
//! content and at most the screen. Once it's mounted the phone hears
//! `share.view` with the node: it draws that node's views into a picture at
//! the screen's sharpness, shows the share sheet, and answers. The node
//! goes when the answer comes.
//!
//! The stand-in (tests, the web preview) answers at once and notes what
//! the picture says: `shared a picture: Lisbon, 12 days`.
//!
//! `Picture.of { ... }` (ADR-058) is drawn the same way and kept as a file:
//! the phone hears `picture.view` and answers with its path.

use twila_ui_proto::Prop;
use twila_vm::mir::Shape;
use twila_vm::{InstanceId, Value};

use crate::render::{Mounted, RNode};
use crate::standin::HandOff;
use crate::{Runtime, Timer};

/// A view waiting to be drawn, then shared or kept.
pub(crate) struct Snap {
    /// The call's id: the phone's answer comes back with it.
    id: u64,
    /// `fn() -> View`: what to draw.
    content: Value,
    /// Who asked: components inside belong to it.
    owner: InstanceId,
    text: String,
    /// `Picture.of`: its file is the answer, and nothing is shared.
    keep: bool,
    /// The phone has it.
    sent: bool,
}

impl Runtime {
    /// `Share.image(text:) { ... }`: draw the view, then share it. True
    /// when the person shared it.
    pub(crate) fn share_view(&mut self, args: &[Value]) -> twila_vm::Result<Value> {
        let text = args
            .first()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let content = args.get(1).cloned().unwrap_or(Value::Unit);
        Ok(self.snap(content, text, false))
    }

    /// `Picture.of { ... }`: draw the view and keep it as a file, whose
    /// path is the answer.
    pub(crate) fn picture_of(&mut self, args: &[Value]) -> twila_vm::Result<Value> {
        let content = args.first().cloned().unwrap_or(Value::Unit);
        Ok(self.snap(content, String::new(), true))
    }

    fn snap(&mut self, content: Value, text: String, keep: bool) -> Value {
        let nothing = if keep {
            Value::None
        } else {
            Value::Bool(false)
        };
        let owner = self.acting.or_else(|| self.screen());
        // Started with no screen, nothing is drawn: nothing to share.
        let (Some(owner), false) = (owner, self.quiet) else {
            return self.pending(0.0, Timer::Ready(nothing));
        };
        self.next_pending += 1;
        let id = self.next_pending;
        let shape = if keep {
            Shape::Optional(Box::new(Shape::Str))
        } else {
            Shape::Bool
        };
        self.native_waits.insert(id, Some(shape));
        self.snaps.push(Snap {
            id,
            content,
            owner,
            text,
            keep,
            sent: false,
        });
        let what = if keep { "picture.of" } else { "share.image" };
        self.log.push(format!("{what} {id}"));
        self.full = true;
        self.dirty = true;
        Value::Pending(id)
    }

    /// The views waiting to be shared, as nodes for the screen showing.
    pub(crate) fn snapshot_nodes(&mut self) -> Vec<RNode> {
        let snaps: Vec<(u64, Value, InstanceId)> = self
            .snaps
            .iter()
            .map(|s| (s.id, s.content.clone(), s.owner))
            .collect();
        let mut out = Vec::new();
        for (id, content, owner) in snaps {
            let key = format!("snapshot{id}");
            let mut n = RNode::new("Snapshot", key.clone());
            n.props.insert("call".into(), Prop::Num(id as f64));
            let vm = self.vm.clone();
            match vm.call(&content, Vec::new(), self) {
                Ok(v) => self.expand(v, owner, &key, &mut n.children),
                Err(c) => self.inline_crash(c, &mut n.children),
            }
            out.push(n);
        }
        out
    }

    /// After a render: give each view just mounted to the phone to draw
    /// and share. The stand-in shares it at once.
    pub(crate) fn send_snapshots(&mut self) {
        let waiting: Vec<(u64, String, bool)> = self
            .snaps
            .iter()
            .filter(|s| !s.sent)
            .map(|s| (s.id, s.text.clone(), s.keep))
            .collect();
        for (id, text, keep) in waiting {
            let key = format!("snapshot{id}");
            let Some(node) = self.mounted.as_ref().and_then(|m| find(m, &key)) else {
                continue;
            };
            if let Some(s) = self.snaps.iter_mut().find(|s| s.id == id) {
                s.sent = true;
            }
            let (node_id, words) = (node.id, words(node));
            if let Some(stand_in) = self.stand_in.as_mut() {
                let answer = if !keep {
                    stand_in.handed_off.push(HandOff::SharedView(words));
                    Value::Bool(true)
                } else if stand_in.browser {
                    // A browser can't turn a page into a picture.
                    Value::None
                } else {
                    Value::str(&format!("/pictures/{id}.png"))
                };
                self.native_waits.remove(&id);
                self.timers.insert(id, (self.now, Timer::Ready(answer)));
                self.snapshot_done(id);
                continue;
            }
            let args = format!(
                "{{\"node\":{node_id},\"text\":{}}}",
                twila_vm::json::quote(&text)
            );
            let answer = self
                .native
                .as_mut()
                .map(|n| n.call(id, if keep { "picture" } else { "share" }, "view", &args));
            match answer {
                Some(crate::native::Answer::Later) => {}
                Some(crate::native::Answer::Now(reply)) => self.native_reply(id, &reply),
                // No phone draws it (a preview): nothing was shared.
                _ => {
                    self.native_waits.remove(&id);
                    let nothing = if keep {
                        Value::None
                    } else {
                        Value::Bool(false)
                    };
                    self.timers.insert(id, (self.now, Timer::Ready(nothing)));
                    self.snapshot_done(id);
                }
            }
        }
    }

    /// The phone answered call `id`: if it was a picture, its node goes.
    pub(crate) fn snapshot_done(&mut self, id: u64) {
        let before = self.snaps.len();
        self.snaps.retain(|s| s.id != id);
        if self.snaps.len() != before {
            self.full = true;
            self.dirty = true;
        }
    }

    /// Views are waiting to be shared: the next render draws them all.
    pub(crate) fn sharing_views(&self) -> bool {
        !self.snaps.is_empty()
    }
}

/// The node with `key` under `m`.
fn find<'a>(m: &'a Mounted, key: &str) -> Option<&'a Mounted> {
    if m.key == key {
        return Some(m);
    }
    m.children.iter().find_map(|c| find(c, key))
}

/// What a picture says: its text, in order.
fn words(m: &Mounted) -> String {
    fn walk(m: &Mounted, out: &mut Vec<String>) {
        for name in ["value", "label", "title"] {
            if let Some(Prop::Str(s)) = m.props.get(name)
                && !s.is_empty()
            {
                out.push(s.clone());
            }
        }
        for c in &m.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(m, &mut out);
    out.join(", ")
}
