//! Reactivity analysis (ADR-005): which `state` each part of a view reads,
//! so a change re-runs only the parts that read it.
//!
//! [`plan`] works on MIR, before it becomes bytecode:
//! - every function gets a summary of the `state` it reads, through
//!   `derived` values, member functions and closures;
//! - in a `view`, and in each block of children inside it, a view argument
//!   that reads `state` becomes a *spot*: a closure the runtime calls for
//!   the value, then again only when something it reads changes, and the
//!   result goes straight to that one native property;
//! - the `view` and each block of children get the reads that shape them
//!   (`if`, `match`, `for`, `let`, a component's arguments): a change to
//!   one of those re-runs that block alone.
//!
//! What it can't follow (a binding, a function value, a built-in global)
//! counts as reading anything: that part runs again after every change.

use std::collections::{BTreeSet, HashMap};

use twila_mir::{
    Callee, Expr, FnId, Func, LocalInfo, Pat, Place, Program, Reads, Slot, UiId, UiMember,
};

#[cfg(test)]
mod tests;

/// Fill in [`Program::reads`], [`Func::reads`] and spots.
pub fn plan(mut p: Program) -> Program {
    let mut cx = Cx::new(&p);
    cx.summarize(&p);
    let mut work: Vec<FnId> = p.uis.iter().filter_map(|u| u.view).collect();
    let mut done = BTreeSet::new();
    let mut values = BTreeSet::new();
    while let Some(f) = work.pop() {
        if !done.insert(f) {
            continue;
        }
        let mut body = std::mem::replace(&mut p.fns[f.index()].body, Expr::unit());
        let mut spots = Vec::new();
        cx.rewrite(&p, f, &mut body, &mut spots, &mut work, &mut values);
        p.fns[f.index()].body = body;
        for (func, caps) in spots {
            let id = FnId(p.fns.len() as u32);
            p.fns.push(func);
            cx.adopt(&p, f, id, &caps);
            let sum = cx.read_fn(&p, id, false);
            cx.sums.push(sum);
            let r = cx.reads(id, &cx.sums[id.index()]);
            p.fns[id.index()].reads = Some(p.reads.len() as u32);
            p.reads.push(r);
        }
        let shape = cx.read_fn(&p, f, true);
        let r = cx.reads(f, &shape);
        p.fns[f.index()].reads = Some(p.reads.len() as u32);
        p.reads.push(r);
    }
    for f in values {
        let r = cx.reads(f, &cx.sums[f.index()]);
        p.fns[f.index()].reads = Some(p.reads.len() as u32);
        p.reads.push(r);
    }
    p
}

/// What a function reads.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Sum {
    /// Members of its own instance.
    state: BTreeSet<u32>,
    /// Members of the app.
    app: BTreeSet<u32>,
    /// Tables of stored entities, by type (ADR-027).
    tables: BTreeSet<u32>,
    any: bool,
}

impl Sum {
    fn is_empty(&self) -> bool {
        self.state.is_empty() && self.app.is_empty() && self.tables.is_empty() && !self.any
    }

    /// What's read outside the instance: the app's state and tables.
    fn add_global(&mut self, s: &Sum) {
        self.app.extend(&s.app);
        self.tables.extend(&s.tables);
        self.any |= s.any;
    }
}

struct Cx {
    /// The ui a function belongs to, and the slot holding its instance.
    owner: HashMap<FnId, (UiId, Slot)>,
    sums: Vec<Sum>,
    /// Methods of `type`s, by name: a method call could be any of them.
    methods: HashMap<String, Vec<FnId>>,
}

/// View arguments that are never spots: the runtime reads them while it
/// builds the node (rows, options), or one value sets several properties
/// (`style`).
const NOT_SPOTS: &[&str] = &[
    "items",
    "row",
    "content",
    "actions",
    "action",
    "options",
    "selection",
    "style",
];

/// Blocks of children: each is its own part of the view. The buttons in a
/// screen's bar and in a `menu:` are blocks too: unplanned, the whole
/// screen they're on would run again after every change.
const BLOCKS: &[&str] = &["content", "actions", "row", "leading", "trailing", "menu"];

/// Functions the runtime calls for values while it builds a view: what they
/// read shapes it, but they have no views inside.
const VALUES: &[&str] = &["sections"];

impl Cx {
    fn new(p: &Program) -> Cx {
        let mut owner = HashMap::new();
        let mut work = Vec::new();
        for (i, u) in p.uis.iter().enumerate() {
            let ui = UiId(i as u32);
            let mut fns: Vec<FnId> = u.view.into_iter().chain(u.start).chain(u.canvas).collect();
            fns.extend(u.on.iter().map(|h| h.1));
            fns.extend(
                u.watches
                    .iter()
                    .flat_map(|w| w.values.iter().copied().chain([w.handler])),
            );
            for m in &u.members {
                match m {
                    UiMember::State { init: Some(f), .. }
                    | UiMember::Derived { compute: f, .. }
                    | UiMember::Let { init: f, .. }
                    | UiMember::Fn { func: f, .. } => fns.push(*f),
                    _ => {}
                }
            }
            for f in fns {
                owner.insert(f, (ui, 0));
                work.push(f);
            }
        }
        // Closures belong where they're made, if they capture the instance.
        while let Some(f) = work.pop() {
            let (ui, this) = owner[&f];
            p.func(f).body.walk(&mut |e| {
                if let Expr::Closure(c, caps) = e
                    && let Some(j) = caps.iter().position(|s| *s == this)
                    && !owner.contains_key(c)
                {
                    owner.insert(*c, (ui, p.func(*c).params.len() as Slot + j as Slot));
                    work.push(*c);
                }
            });
        }
        let mut methods: HashMap<String, Vec<FnId>> = HashMap::new();
        for t in &p.types {
            for (name, f) in &t.methods {
                methods.entry(name.clone()).or_default().push(*f);
            }
        }
        Cx {
            owner,
            sums: Vec::new(),
            methods,
        }
    }

    /// Every function's summary, to a fixed point (functions call each
    /// other, and reads only grow).
    fn summarize(&mut self, p: &Program) {
        self.sums = vec![Sum::default(); p.fns.len()];
        loop {
            let mut changed = false;
            for i in 0..p.fns.len() {
                let s = self.read_fn(p, FnId(i as u32), false);
                if s != self.sums[i] {
                    self.sums[i] = s;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn read_fn(&self, p: &Program, f: FnId, view: bool) -> Sum {
        let mut out = Sum::default();
        self.read(p, f, &p.func(f).body, view, &mut out);
        out
    }

    /// What `e`, in function `f`, reads. In a `view` (`view: true`), the
    /// arguments of built-in views that are closures (blocks, handlers,
    /// spots) and bindings run on their own, so they aren't counted.
    fn read(&self, p: &Program, f: FnId, e: &Expr, view: bool, out: &mut Sum) {
        let mine = self.owner.get(&f).copied();
        let is_this = |e: &Expr| matches!(e, Expr::Local(s) if Some(*s) == mine.map(|o| o.1));
        match e {
            Expr::Member(base, k) => {
                if is_this(base) {
                    let (ui, _) = mine.expect("checked");
                    self.member(p, ui, *k, false, out);
                } else if matches!(**base, Expr::App) {
                    if let Some(app) = p.app {
                        self.member(p, app, *k, true, out);
                    }
                } else {
                    out.any = true;
                    self.read(p, f, base, view, out);
                }
                return;
            }
            Expr::Deref(_) | Expr::Global(_) => out.any = true,
            Expr::Closure(c, _) => {
                self.closure(f, *c, out);
                return;
            }
            Expr::Call {
                callee,
                args,
                extra,
            } => match callee {
                Callee::Fn(g) => {
                    let recv = args.first().and_then(|a| a.as_ref());
                    self.call(f, *g, recv, out);
                }
                Callee::Value(v) => match &**v {
                    Expr::Bound(g, recv) => self.call(f, *g, Some(recv), out),
                    _ => out.any = true,
                },
                Callee::Method(name) => {
                    for m in self.methods.get(name).into_iter().flatten() {
                        let s = &self.sums[m.index()];
                        out.add_global(s);
                        out.any |= !s.state.is_empty();
                    }
                }
                // `Payee.all`, `Payee.filter { ... }`: the table is first.
                Callee::Builtin(module, _) if module == "table" => {
                    if let Some(Some(Expr::Lit(twila_mir::Lit::Int(t)))) = args.first() {
                        out.tables.insert(*t as u32);
                    }
                }
                Callee::View(..) if view => {
                    for a in args.iter().flatten().chain(extra.iter().map(|x| &x.1)) {
                        self.view_arg(p, f, a, out);
                    }
                    return;
                }
                _ => {}
            },
            _ => {}
        }
        e.each_child(&mut |c| self.read(p, f, c, view, out));
    }

    /// A built-in view's argument, counted in the shape of a `view`.
    fn view_arg(&self, p: &Program, f: FnId, a: &Expr, out: &mut Sum) {
        match a {
            Expr::Closure(..) => {}
            // The bound value refreshes on its own; what picks the place
            // (`$todos[selected]`) is part of the shape.
            Expr::Binding(place) => place.walk(&mut |e| {
                if !matches!(e, Expr::Local(_) | Expr::App) {
                    self.read(p, f, e, true, out);
                }
            }),
            _ => self.read(p, f, a, true, out),
        }
    }

    /// Reading member `k` of a `ui`: its own instance, or the app.
    fn member(&self, p: &Program, ui: UiId, k: u32, app: bool, out: &mut Sum) {
        match p.ui(ui).members.get(k as usize) {
            Some(UiMember::State { .. }) => {
                if app {
                    out.app.insert(k);
                } else {
                    out.state.insert(k);
                }
            }
            Some(UiMember::Derived { compute, .. }) => {
                let s = &self.sums[compute.index()];
                if app {
                    out.app.extend(&s.state);
                } else {
                    out.state.extend(&s.state);
                }
                out.add_global(s);
            }
            // A `let` keeps its first value; a `fn` is code.
            _ => {}
        }
    }

    /// Calling `g`, maybe a member function with `recv` as its instance.
    fn call(&self, f: FnId, g: FnId, recv: Option<&Expr>, out: &mut Sum) {
        let s = &self.sums[g.index()];
        let mine = self.owner.get(&f);
        let theirs = self.owner.get(&g);
        match (recv, mine, theirs) {
            (Some(Expr::Local(r)), Some((ui, this)), Some((gui, _))) if r == this && ui == gui => {
                out.state.extend(&s.state);
            }
            (Some(Expr::App), _, Some(_)) => out.app.extend(&s.state),
            _ => out.any |= !s.state.is_empty(),
        }
        out.add_global(s);
    }

    /// A closure made in `f`: it runs with `f`'s instance, if it took it.
    fn closure(&self, f: FnId, c: FnId, out: &mut Sum) {
        let s = &self.sums[c.index()];
        let same = matches!(
            (self.owner.get(&f), self.owner.get(&c)),
            (Some((a, _)), Some((b, _))) if a == b
        );
        if same {
            out.state.extend(&s.state);
        } else {
            out.any |= !s.state.is_empty();
        }
        out.add_global(s);
    }

    /// The runtime's form of a summary for function `f`.
    fn reads(&self, f: FnId, s: &Sum) -> Reads {
        Reads {
            state: s.state.iter().copied().collect(),
            app: s.app.iter().copied().collect(),
            tables: s.tables.iter().copied().collect(),
            any: s.any,
            this: self.owner.get(&f).map(|o| o.1),
        }
    }

    /// Spot `s`, made from function `f` capturing `caps`, belongs to the
    /// same instance.
    fn adopt(&mut self, p: &Program, f: FnId, s: FnId, caps: &[Slot]) {
        if let Some((ui, this)) = self.owner.get(&f).copied()
            && let Some(j) = caps.iter().position(|c| *c == this)
        {
            self.owner
                .insert(s, (ui, p.func(s).params.len() as Slot + j as Slot));
        }
    }

    /// Make the arguments of built-in views in `e` (in view function `f`)
    /// that read `state` spots; queue the blocks of children found.
    fn rewrite(
        &self,
        p: &Program,
        f: FnId,
        e: &mut Expr,
        spots: &mut Vec<(Func, Vec<Slot>)>,
        work: &mut Vec<FnId>,
        values: &mut BTreeSet<FnId>,
    ) {
        if let Expr::Call {
            callee: Callee::View(kind, params),
            args,
            extra,
        } = e
        {
            let named = args
                .iter_mut()
                .enumerate()
                .filter_map(|(i, a)| Some((params.get(i)?.as_str(), a.as_mut()?)))
                .chain(extra.iter_mut().map(|(n, a)| (n.as_str(), a)));
            for (name, a) in named {
                match a {
                    Expr::Closure(c, _) => {
                        if BLOCKS.contains(&name) {
                            work.push(*c);
                        } else if VALUES.contains(&name) {
                            values.insert(*c);
                        }
                    }
                    Expr::Binding(_) => {}
                    _ => {
                        if kind != "Picker"
                            && kind != "Map"
                            && !NOT_SPOTS.contains(&name)
                            && plain(a)
                            && {
                                let mut s = Sum::default();
                                self.read(p, f, a, false, &mut s);
                                !s.is_empty()
                            }
                        {
                            let id = FnId((p.fns.len() + spots.len()) as u32);
                            let (func, caps) = spot(p.func(f), a);
                            *a = Expr::Closure(id, caps.clone());
                            spots.push((func, caps));
                        } else {
                            self.rewrite(p, f, a, spots, work, values);
                        }
                    }
                }
            }
            return;
        }
        e.each_child_mut(&mut |c| self.rewrite(p, f, c, spots, work, values));
    }
}

/// `e` can move into a closure of its own: it binds no locals and doesn't
/// jump out, wait, or change anything.
fn plain(e: &Expr) -> bool {
    let mut ok = true;
    e.walk(&mut |x| {
        ok &= !matches!(
            x,
            Expr::Let(..)
                | Expr::For(..)
                | Expr::ForViews(..)
                | Expr::IfLet(..)
                | Expr::Catch { .. }
                | Expr::Await(_)
                | Expr::Try(_)
                | Expr::Return(_)
                | Expr::Break
                | Expr::Continue
                | Expr::Background(_)
                | Expr::Views(_)
                | Expr::Assign(..)
                | Expr::Mutate(..)
                | Expr::Nav(..)
                | Expr::BackTo(_)
                | Expr::Draw(_)
                | Expr::While(..)
        );
        if let Expr::Match(_, arms) = x {
            ok &= arms.iter().all(|a| {
                a.pats
                    .iter()
                    .all(|p| !matches!(p, Pat::Case(_, s) if s.iter().any(Option::is_some)))
            });
        }
    });
    ok
}

/// `e`, from function `parent`, as a closure: the function, and the
/// parent's slots it captures.
fn spot(parent: &Func, e: &Expr) -> (Func, Vec<Slot>) {
    let mut caps = BTreeSet::new();
    e.walk(&mut |x| match x {
        Expr::Local(s) => {
            caps.insert(*s);
        }
        Expr::Closure(_, cs) => caps.extend(cs),
        Expr::Binding(pl) => place_slots(pl, &mut caps),
        _ => {}
    });
    let caps: Vec<Slot> = caps.into_iter().collect();
    let map: HashMap<Slot, Slot> = caps
        .iter()
        .enumerate()
        .map(|(i, s)| (*s, i as Slot))
        .collect();
    let mut body = e.clone();
    renumber(&mut body, &map);
    let locals: Vec<LocalInfo> = caps
        .iter()
        .map(|s| parent.locals[*s as usize].clone())
        .collect();
    let func = Func {
        name: format!("{}.spot", parent.name),
        params: Vec::new(),
        captures: caps.len() as u32,
        locals,
        is_async: false,
        body,
        at: parent.at.clone(),
        reads: None,
        spot: true,
    };
    (func, caps)
}

fn place_slots(p: &Place, out: &mut BTreeSet<Slot>) {
    match p {
        Place::Local(s) | Place::Deref(s) => {
            out.insert(*s);
        }
        Place::Field(p, _) | Place::Index(p, _) => place_slots(p, out),
        _ => {}
    }
}

fn renumber(e: &mut Expr, map: &HashMap<Slot, Slot>) {
    match e {
        Expr::Local(s) => *s = map[s],
        Expr::Closure(_, cs) => cs.iter_mut().for_each(|s| *s = map[s]),
        Expr::Binding(p) => renumber_place(p, map),
        _ => {}
    }
    e.each_child_mut(&mut |c| renumber(c, map));
}

fn renumber_place(p: &mut Place, map: &HashMap<Slot, Slot>) {
    match p {
        Place::Local(s) | Place::Deref(s) => *s = map[s],
        Place::Field(p, _) | Place::Index(p, _) => renumber_place(p, map),
        _ => {}
    }
}
