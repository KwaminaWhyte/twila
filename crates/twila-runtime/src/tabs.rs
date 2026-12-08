//! A stack per tab (ADR-020): with `Tabs(stacks: true)` in the first
//! screen, a screen pushed while a tab shows goes inside that tab, under
//! its bar. Each tab keeps its own stack while another tab shows.
//!
//! `screens` stays the stack that shows: the first screen, the stack of the
//! tab showing, then what covers the tab bar (a modal, a sheet, a
//! full-screen modal, and anything opened over them). The other tabs'
//! stacks wait in `parked`. `back`, `back to`, `replace`, `await go` and
//! the leave guard work on `screens` as without tabs.

use twila_ui_proto::{NodeId, Prop};

use crate::render::{Mounted, RNode};
use crate::{InstanceId, Runtime};

/// Whether a screen's view holds `Tabs(stacks: true)`.
pub(crate) fn has_stacks(n: &RNode) -> bool {
    if n.kind == "Tabs" {
        return n.props.get("stacks") == Some(&Prop::Bool(true));
    }
    n.children.iter().any(has_stacks)
}

fn find_stacks(m: &Mounted) -> Option<&Mounted> {
    if m.kind == "Tabs" {
        return (m.props.get("stacks") == Some(&Prop::Bool(true))).then_some(m);
    }
    m.children.iter().find_map(find_stacks)
}

impl Runtime {
    /// The first screen's `Tabs(stacks: true)`, as last drawn: its node,
    /// and the tab its `selection:` says, if it has one.
    fn stack_tabs(&self) -> Option<(NodeId, Option<usize>)> {
        let first = self.screens.first().copied().or(self.app)?;
        let key = format!("screen{}", first.0);
        let screen = self
            .mounted
            .as_ref()?
            .children
            .iter()
            .find(|c| c.key == key)?;
        let tabs = find_stacks(screen)?;
        let selection = match tabs.props.get("selection") {
            Some(Prop::Num(i)) => Some(i.max(0.0) as usize),
            _ => None,
        };
        Some((tabs.id, selection))
    }

    /// How many screens over the first belong to the tab showing.
    pub(crate) fn in_tab(&self) -> usize {
        self.screens
            .iter()
            .skip(1)
            .take_while(|s| self.tabbed.contains(s))
            .count()
    }

    /// A screen pushed now goes inside the tab showing: nothing covers
    /// its bar. (Whether the first screen has such tabs is known when it's
    /// drawn; see `build`.)
    pub(crate) fn joins_tab(&self) -> bool {
        !self.screens.is_empty() && self.in_tab() + 1 == self.screens.len()
    }

    /// Show tab `to`'s stack in place of the one showing. Screens opened
    /// since the last render go along: `app.tab = 2` then `go Card(...)`
    /// opens the card on tab 2, whichever comes first.
    fn switch_tab(&mut self, to: usize) {
        if to == self.tab {
            return;
        }
        let n = self.in_tab();
        let moved: Vec<InstanceId> = self.screens.drain(1..1 + n).collect();
        let (fresh, stay): (Vec<InstanceId>, Vec<InstanceId>) =
            moved.into_iter().partition(|s| self.fresh.contains(s));
        if !stay.is_empty() {
            self.parked.insert(self.tab, stay);
        }
        let mut shown = self.parked.remove(&to).unwrap_or_default();
        shown.extend(fresh);
        let at = 1.min(self.screens.len());
        self.screens.splice(at..at, shown);
        self.tab = to;
        self.dirty = true;
        self.full = true;
    }

    /// After a render: when code set the tabs' `selection:`, the tab
    /// showing changed under the stacks. True when they moved.
    pub(crate) fn follow_tab(&mut self) -> bool {
        match self.stack_tabs() {
            Some((_, Some(t))) if t != self.tab => {
                self.switch_tab(t);
                true
            }
            _ => false,
        }
    }

    /// Back to the first screen of the tab showing (the tab tapped again).
    /// With `ask`, a screen with `confirmLeave:` on top asks first.
    pub(crate) fn pop_tab(&mut self, ask: bool) {
        let n = self.in_tab();
        if n == 0 || self.screens.len() != n + 1 {
            return;
        }
        if ask
            && self.confirming.is_none()
            && let Some(text) = self.leave_guard()
        {
            self.confirming = Some(text);
            self.leave_tab = true;
            self.full = true;
            self.dirty = true;
            return;
        }
        while self.in_tab() > 0 {
            if let Some(top) = self.screens.pop() {
                self.leave(top);
            }
        }
        self.dirty = true;
    }

    /// A new first screen: the stacks of the old one's tabs go.
    pub(crate) fn drop_tabs(&mut self) {
        for (_, stack) in std::mem::take(&mut self.parked) {
            for s in stack.into_iter().rev() {
                self.leave(s);
            }
        }
        self.tabbed.clear();
        self.tab = 0;
    }

    /// The person chose tab `index` of the `Tabs` node `tabs` (the host's
    /// tab bar shows it already). With `stacks: true`, that tab's stack
    /// shows as it was.
    pub fn tab_shown(&mut self, tabs: NodeId, index: usize) -> Result<(), String> {
        if self.stack_tabs().is_some_and(|t| t.0 == tabs) && index != self.tab {
            self.switch_tab(index);
            // `Tabs(selection: $tab)` hears of it now, so the stacks don't
            // follow its old value back.
            if self.handler(tabs, "change").is_some() {
                return self.change(tabs, Prop::Num(index as f64));
            }
            self.end_event();
        }
        Ok(())
    }

    /// The person tapped the tab already showing: with `stacks: true`, its
    /// stack goes back to the tab's first screen. (The host scrolls a tab
    /// at its first screen back to the top.)
    pub fn tab_again(&mut self, tabs: NodeId) -> Result<(), String> {
        if self.stack_tabs().is_some_and(|t| t.0 == tabs) {
            self.crash = None;
            self.pop_tab(true);
            self.end_event();
        }
        Ok(())
    }

    /// The tab showing, of the first screen's `Tabs(stacks: true)`, and
    /// how many screens each tab has over its own (for tests and tools).
    pub fn tab_stacks(&self) -> (usize, Vec<(usize, usize)>) {
        if self.stack_tabs().is_none() {
            return (self.tab, Vec::new());
        }
        let mut out: Vec<(usize, usize)> = self.parked.iter().map(|(t, s)| (*t, s.len())).collect();
        out.push((self.tab, self.in_tab()));
        out.sort();
        out.retain(|t| t.1 > 0);
        (self.tab, out)
    }
}
