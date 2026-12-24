//! Reading and changing places: `x`, `$x`, `next.x`, `rows[i]`.

use twila_mir::{Expr, Lit, Place, Slot};

use crate::{Compiler, Op};

/// Whether any of `args` reads local `slot`.
pub(crate) fn mentions(args: &[Option<Expr>], slot: Slot) -> bool {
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

impl Compiler<'_> {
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
