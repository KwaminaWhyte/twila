//! Types, and the unification table used for inference.

use std::fmt::Write;

use twila_hir::hir::{FileId, ItemId};

/// A declaration: an item in some file. Built-in types are items of
/// `std/core.twl`, so they're `Def`s like any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Def {
    pub file: FileId,
    pub item: ItemId,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    /// `Int`, `List<Todo>`, `Checkout`, ...
    Named(Def, Vec<Ty>),
    Optional(Box<Ty>),
    Fn(Box<FnTy>),
    /// An unknown being inferred.
    Var(u32),
    /// A type parameter inside the declaration that has it: the `T` in the
    /// body of `fn total<T: Priced>(...)`.
    Param(Def, String),
    /// What a statement or a function with no result gives.
    Unit,
    /// What `return`, `fail(...)` and `break` give: it never arrives.
    Never,
    /// Already reported; fits anywhere, so one mistake gives one error.
    Error,
    /// A type used as a value, for its statics and cases: `Id.new()`, `PayStatus.idle`.
    TypeValue(Def),
    /// A module used as a value: `http.get(...)`.
    Module(Def),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FnTy {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub err: Option<Ty>,
    pub is_async: bool,
}

impl Ty {
    pub fn fun(params: Vec<Ty>, ret: Ty, err: Option<Ty>, is_async: bool) -> Ty {
        Ty::Fn(Box::new(FnTy {
            params,
            ret,
            err,
            is_async,
        }))
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Ty::Error)
    }

    pub fn has_vars(&self) -> bool {
        match self {
            Ty::Var(_) => true,
            Ty::Named(_, args) => args.iter().any(Ty::has_vars),
            Ty::Optional(t) => t.has_vars(),
            Ty::Fn(f) => {
                f.params.iter().any(Ty::has_vars)
                    || f.ret.has_vars()
                    || f.err.as_ref().is_some_and(Ty::has_vars)
            }
            _ => false,
        }
    }
}

/// Inference variables, solved by unification.
#[derive(Default)]
pub struct Table {
    vars: Vec<Option<Ty>>,
}

impl Table {
    pub fn fresh(&mut self) -> Ty {
        self.vars.push(None);
        Ty::Var(self.vars.len() as u32 - 1)
    }

    /// Follow solved variables at the top.
    pub fn shallow(&self, t: &Ty) -> Ty {
        let mut t = t.clone();
        while let Ty::Var(v) = t {
            match &self.vars[v as usize] {
                Some(s) => t = s.clone(),
                None => break,
            }
        }
        t
    }

    /// Follow solved variables everywhere.
    pub fn resolve(&self, t: &Ty) -> Ty {
        match self.shallow(t) {
            Ty::Named(d, args) => Ty::Named(d, args.iter().map(|a| self.resolve(a)).collect()),
            Ty::Optional(t) => Ty::Optional(Box::new(self.resolve(&t))),
            Ty::Fn(f) => Ty::fun(
                f.params.iter().map(|p| self.resolve(p)).collect(),
                self.resolve(&f.ret),
                f.err.as_ref().map(|e| self.resolve(e)),
                f.is_async,
            ),
            t => t,
        }
    }

    fn occurs(&self, v: u32, t: &Ty) -> bool {
        match self.shallow(t) {
            Ty::Var(w) => v == w,
            Ty::Named(_, args) => args.iter().any(|a| self.occurs(v, a)),
            Ty::Optional(t) => self.occurs(v, &t),
            Ty::Fn(f) => {
                f.params.iter().any(|p| self.occurs(v, p))
                    || self.occurs(v, &f.ret)
                    || f.err.as_ref().is_some_and(|e| self.occurs(v, e))
            }
            _ => false,
        }
    }

    /// Make `a` and `b` the same type. On failure nothing useful is bound,
    /// and the caller reports the mismatch.
    pub fn unify(&mut self, a: &Ty, b: &Ty) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        match (&a, &b) {
            (Ty::Error, _) | (_, Ty::Error) => true,
            (Ty::Var(x), Ty::Var(y)) if x == y => true,
            (Ty::Var(v), t) | (t, Ty::Var(v)) => {
                if self.occurs(*v, t) {
                    return false;
                }
                self.vars[*v as usize] = Some(t.clone());
                true
            }
            (Ty::Named(d1, a1), Ty::Named(d2, a2)) => {
                d1 == d2 && a1.len() == a2.len() && a1.iter().zip(a2).all(|(x, y)| self.unify(x, y))
            }
            (Ty::Optional(x), Ty::Optional(y)) => self.unify(x, y),
            (Ty::Fn(f), Ty::Fn(g)) => {
                f.params.len() == g.params.len()
                    && f.params
                        .iter()
                        .zip(&g.params)
                        .all(|(x, y)| self.unify(x, y))
                    && self.unify(&f.ret, &g.ret)
                    && match (&f.err, &g.err) {
                        (Some(x), Some(y)) => self.unify(x, y),
                        (None, None) => true,
                        _ => false,
                    }
            }
            (Ty::Param(d1, n1), Ty::Param(d2, n2)) => d1 == d2 && n1 == n2,
            (Ty::Unit, Ty::Unit) | (Ty::Never, Ty::Never) => true,
            (Ty::TypeValue(x), Ty::TypeValue(y)) | (Ty::Module(x), Ty::Module(y)) => x == y,
            _ => false,
        }
    }

    /// Like `unify`, but undoes any bindings if it fails.
    pub fn try_unify(&mut self, a: &Ty, b: &Ty) -> bool {
        let saved = self.vars.clone();
        let ok = self.unify(a, b);
        if !ok {
            self.vars = saved;
        }
        ok
    }
}

/// Names for messages: `Int`, `List<Todo>`, `String?`, `fn(Todo) -> Bool`.
pub fn show(t: &Ty, name: &dyn Fn(Def) -> String) -> String {
    let mut s = String::new();
    write_ty(&mut s, t, name);
    s
}

fn write_ty(s: &mut String, t: &Ty, name: &dyn Fn(Def) -> String) {
    match t {
        Ty::Named(d, args) => {
            s.push_str(&name(*d));
            if !args.is_empty() {
                s.push('<');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    write_ty(s, a, name);
                }
                s.push('>');
            }
        }
        Ty::Optional(inner) => {
            let wrap = matches!(**inner, Ty::Fn(_));
            if wrap {
                s.push('(');
            }
            write_ty(s, inner, name);
            if wrap {
                s.push(')');
            }
            s.push('?');
        }
        Ty::Fn(f) => {
            s.push_str("fn(");
            for (i, p) in f.params.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                write_ty(s, p, name);
            }
            s.push(')');
            if f.is_async {
                s.push_str(" async");
            }
            if f.ret != Ty::Unit {
                s.push_str(" -> ");
                write_ty(s, &f.ret, name);
            }
            if let Some(e) = &f.err {
                s.push_str(" ! ");
                write_ty(s, e, name);
            }
        }
        Ty::Var(_) => s.push('_'),
        Ty::Param(_, n) => s.push_str(n),
        Ty::Unit => s.push_str("nothing"),
        Ty::Never => s.push_str("never"),
        Ty::Error => s.push('?'),
        Ty::TypeValue(d) => {
            let _ = write!(s, "the type {}", name(*d));
        }
        Ty::Module(d) => {
            let _ = write!(s, "the module {}", name(*d));
        }
    }
}
