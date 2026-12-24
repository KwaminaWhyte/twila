//! Reading and changing places: `x`, `$x`, `next.x`, `rows[i]`.

use twila_mir::{Expr, Lit, Place, Slot};

use crate::{Compiler, Op, Path, Step};

/// Whether any of `args` reads local `slot`.
fn mentions(args: &[Option<Expr>], slot: Slot) -> bool {
    args.iter().flatten().any(|a| reads(a, slot))
}

fn reads(a: &Expr, slot: Slot) -> bool {
    let mut found = false;
    a.walk(&mut |e| match e {
        Expr::Local(s) => found |= *s == slot,
        Expr::Closure(_, caps) => found |= caps.contains(&slot),
        Expr::Binding(Place::Local(s) | Place::Deref(s)) => found |= *s == slot,
        _ => {}
    });
    found
}

/// Whether working out `e` only reads values: it can't leave halfway (`break`)
/// or run code that would see a local without its value.
fn only_reads(e: &Expr) -> bool {
    match e {
        Expr::Lit(Lit::Int(_)) | Expr::Local(_) => true,
        Expr::Binary(_, a, b) => only_reads(a) && only_reads(b),
        _ => false,
    }
}

/// What a place starts from, and how many fields and indexes in it is.
fn root(p: &Place) -> (&Place, usize) {
    match p {
        Place::Field(p, _) | Place::Index(p, _) => {
            let (r, n) = root(p);
            (r, n + 1)
        }
        p => (p, 0),
    }
}

impl Compiler<'_> {
    /// `rows.append(x)`, for a method that changes what it's called on.
    pub(crate) fn mutate(&mut self, p: &Place, name: &str, args: &[Option<Expr>]) {
        // A local list: take it out of its slot so nothing else holds it
        // and the change doesn't copy it (a loop of `append`s stays linear).
        if let Place::Local(s) = p
            && !self.boxed[*s as usize]
            && !mentions(args, *s)
        {
            self.op(Op::Take(*s));
            let n = self.args(args);
            let name = self.name(name);
            self.op(Op::Mutate(name, n));
            self.op(Op::Swap);
            self.op(Op::Store(*s));
            return;
        }
        let p = &self.settle_root(p);
        let (path, indexes) = self.path(p);
        let n = self.args(args);
        self.start(p);
        let name = self.name(name);
        self.op(Op::MutateAt(path, name, indexes + n + 1));
        self.op(Op::Swap);
        self.end(p);
    }

    /// The way `p` goes, with its indexes pushed: how many.
    fn path(&mut self, p: &Place) -> (u32, u16) {
        let mut path = Path::default();
        let mut indexes = 0;
        self.steps(p, &mut path, &mut indexes);
        self.paths.push(path);
        (self.paths.len() as u32 - 1, indexes)
    }

    fn steps(&mut self, p: &Place, path: &mut Path, indexes: &mut u16) {
        match p {
            Place::Field(inner, name) => {
                self.steps(inner, path, indexes);
                path.steps.push(Step::Field(self.name(name)));
            }
            Place::Index(inner, i) => {
                self.steps(inner, path, indexes);
                self.expr(i);
                *indexes += 1;
                path.steps.push(Step::Index);
            }
            Place::Member(_, k) => path.member = Some(*k),
            _ => {}
        }
    }

    /// Push what the path to `p` starts from. An unshared local gives its
    /// value up until [`Self::end`].
    fn start(&mut self, p: &Place) {
        match root(p).0 {
            Place::Local(s) if self.boxed[*s as usize] => {
                self.op(Op::Load(*s));
            }
            Place::Local(s) => {
                self.op(Op::Take(*s));
            }
            Place::Deref(s) => self.load(*s),
            Place::Member(e, _) | Place::Value(e) => self.expr(e),
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
            }
            Place::Field(..) | Place::Index(..) => unreachable!("not a root"),
        }
    }

    /// Pop what the path to `p` starts from, changed.
    fn end(&mut self, p: &Place) {
        match root(p).0 {
            Place::Local(s) if !self.boxed[*s as usize] => self.op(Op::Store(*s)),
            _ => self.op(Op::Pop),
        };
    }

    /// `p`, with what it starts from worked out now if that runs code:
    /// `makeRock().hits += 1` makes one rock.
    fn settle_root(&mut self, p: &Place) -> Place {
        match p {
            Place::Field(p, n) => Place::Field(Box::new(self.settle_root(p)), n.clone()),
            Place::Index(p, i) => Place::Index(Box::new(self.settle_root(p)), i.clone()),
            Place::Value(e) => Place::Value(self.once(e)),
            p => p.clone(),
        }
    }

    /// `p`, to be read and then written: what runs code in it is worked out
    /// now, once. `xs[next()] += 1` moves on by one.
    pub(crate) fn settle(&mut self, p: &Place) -> Place {
        match p {
            Place::Field(p, n) => Place::Field(Box::new(self.settle(p)), n.clone()),
            Place::Index(p, i) => {
                let p = Box::new(self.settle(p));
                Place::Index(p, self.once(i))
            }
            Place::Value(e) => Place::Value(self.once(e)),
            p => p.clone(),
        }
    }

    fn once(&mut self, e: &Expr) -> Box<Expr> {
        if only_reads(e) || matches!(e, Expr::App | Expr::Lit(_)) {
            return Box::new(e.clone());
        }
        let t = self.temp();
        self.expr(e);
        self.op(Op::Store(t));
        Box::new(Expr::Local(t))
    }

    /// Push the value at a place.
    pub(crate) fn read(&mut self, p: &Place) {
        match p {
            Place::Local(s) => self.load(*s),
            Place::Deref(s) => {
                self.load(*s);
                self.op(Op::Deref);
            }
            Place::Member(e, k) => {
                self.expr(e);
                self.op(Op::Member(*k));
            }
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
                self.op(Op::Deref);
            }
            Place::Field(p, name) => {
                self.read(p);
                let n = self.name(name);
                self.op(Op::Field(n));
            }
            Place::Index(p, i) => {
                self.read(p);
                self.expr(i);
                self.op(Op::Index);
            }
            Place::Value(e) => self.expr(e),
        }
    }

    /// [`Self::read`], for a value about to be changed and stored back. A
    /// local gives it up, so nothing else holds it: `next.x += 1` and
    /// `rows[i] = row` change it in place, not a copy of it. `index` is
    /// worked out while it's gone.
    fn take(&mut self, p: &Place, index: Option<&Expr>) {
        match p {
            Place::Local(s)
                if !self.boxed[*s as usize]
                    && index.is_none_or(|i| only_reads(i) && !reads(i, *s)) =>
            {
                self.op(Op::Take(*s));
            }
            _ => self.read(p),
        }
    }

    /// Store the value on top of the stack into a place (popping it).
    pub(crate) fn store(&mut self, p: &Place) {
        // Inside something others hold, or deeper than one step: changed
        // where it is, so what's on the way isn't copied.
        let (from, depth) = root(p);
        let held = match from {
            Place::Local(s) => self.boxed[*s as usize],
            Place::Value(_) => false,
            _ => true,
        };
        if depth > 1 || (depth == 1 && held) {
            let (path, indexes) = self.path(p);
            self.start(p);
            self.op(Op::SetAt(path, indexes + 2));
            self.end(p);
            return;
        }
        match p {
            Place::Local(s) => {
                if self.boxed[*s as usize] {
                    self.op(Op::StoreBox(*s));
                } else {
                    self.op(Op::Store(*s));
                }
            }
            Place::Deref(s) => {
                self.load(*s);
                self.op(Op::Swap);
                self.op(Op::SetBinding);
            }
            Place::Member(e, k) => {
                self.expr(e);
                self.op(Op::Swap);
                self.op(Op::SetMember(*k));
            }
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
                self.op(Op::Swap);
                self.op(Op::SetBinding);
            }
            Place::Field(inner, name) => {
                self.take(inner, None);
                self.op(Op::Swap);
                let n = self.name(name);
                self.op(Op::SetField(n));
                self.store(inner);
            }
            Place::Index(inner, i) => {
                self.take(inner, Some(i));
                self.op(Op::Swap);
                self.expr(i);
                self.op(Op::SetIndex);
                self.store(inner);
            }
            Place::Value(_) => {
                self.op(Op::Pop);
            }
        }
    }
}
