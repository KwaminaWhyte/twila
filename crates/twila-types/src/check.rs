//! The type checker: bidirectional inference over the HIR.
//!
//! `expr(e, expected)` works out a type, using `expected` where it decides
//! the answer (number literals, `.cases`, closures, `[]`, generic results).
//! `check(e, expected)` does that and then reports a mismatch. A mistake gives
//! `Ty::Error`, which fits anywhere, so it's reported once.

use std::collections::{HashMap, HashSet};

use twila_diagnostics::idioms::{self, ArgTo, On};
use twila_diagnostics::{Confidence, Diagnostic, Edit, Fix, Span, closest};
use twila_hir::Program;
use twila_hir::hir::*;
use twila_syntax::SyntaxKind;

use crate::ty::{Def, FnTy, Table, Ty, show};

// ------------------------------------------------------------------ signatures

#[derive(Clone, Debug)]
pub(crate) struct PSig {
    pub name: String,
    pub ty: Ty,
    pub has_default: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Sig {
    /// How to name the callee in messages: "`Button`", "`pay`".
    pub what: String,
    pub params: Vec<PSig>,
    pub ret: Ty,
    pub err: Option<Ty>,
    pub is_async: bool,
    /// Takes the common view arguments too (docs/02 §12).
    pub view: bool,
    /// The fresh variables standing for the callee's own type parameters.
    pub generics: Vec<Ty>,
    /// Interfaces each type parameter must satisfy: (variable, bounds).
    pub bounds: Vec<(Ty, Vec<Ty>)>,
}

enum Member {
    Field { ty: Ty, mutable: bool },
    Method(Sig),
    Case(Def, usize),
}

// ------------------------------------------------------------------ context

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BodyKind {
    Fn,
    Handler,
    View,
    Init,
    Closure,
    Test,
}

#[derive(Clone)]
struct Body {
    kind: BodyKind,
    ret: Ty,
    err: Option<Ty>,
    can_await: bool,
    /// "`fn pay`", "`on appear`", "this block"
    what: String,
    /// The `fn` declaration, for fix-its that change its signature.
    fn_span: Option<Span>,
}

#[derive(Clone)]
struct Ctx {
    file: FileId,
    ui: Option<Def>,
    adt: Option<Def>,
    env: HashMap<String, Ty>,
    bounds: HashMap<String, Vec<Ty>>,
    body: Body,
}

/// `try`, `await` and `catch` waiting for the call they apply to.
#[derive(Default, Clone, Copy)]
struct Pending {
    try_: Option<Span>,
    await_: Option<Span>,
    catch: bool,
}

/// Why something used inside `background { }` can't go there.
enum Capture {
    State(&'static str),
    NotValue(Ty),
}

pub(crate) struct Std {
    pub file: FileId,
    pub types: HashMap<String, Def>,
    pub modules: HashMap<String, Def>,
    pub int: Def,
    pub float: Def,
    pub bool_: Def,
    pub string: Def,
    pub list: Def,
    pub map: Def,
    pub set: Def,
    pub range: Def,
    pub point: Def,
    pub view: Def,
    pub binding: Def,
    pub money: Def,
    pub color: Def,
    pub input: Def,
    pub view_args: Def,
    /// Theme token types: any `.name` is accepted.
    pub open: Vec<Def>,
    /// Built-in types with reference semantics, whose fields can change.
    pub entities: Vec<Def>,
}

const MUTATING: &[&str] = &["append", "insert", "remove", "removeWhere", "clear", "set"];

pub(crate) struct Checker<'p> {
    p: &'p Program,
    pub std: Std,
    t: Table,
    pub diags: Vec<Vec<Diagnostic>>,
    pub expr_tys: HashMap<(FileId, ExprId), Ty>,
    /// Which argument went to which parameter, at each call.
    pub call_args: HashMap<(FileId, ExprId), crate::CallArgs>,
    /// The type each `.case` was expected to be, known or not (for editors).
    implicit_tys: HashMap<(FileId, ExprId), Ty>,
    /// Filled by `call_args`, taken by `call`.
    last_args: Option<crate::CallArgs>,
    locals: HashMap<(FileId, LocalId), Ty>,
    members: HashMap<(Def, u32), Ty>,
    consts: HashMap<Def, Ty>,
    in_progress: HashSet<(Def, u32)>,
    ctx: Ctx,
    pending: Pending,
    /// Declarations already reported as E0208, by (file, offset).
    unchangeable: HashSet<(FileId, u32)>,
    /// The error type of the last call a `catch` applied to.
    caught: Option<Ty>,
    /// The last line of the `catch` block being checked.
    catch_end: Option<ExprId>,
    /// The keys of twila.toml's `[env]` tables and their types (`env.x`);
    /// `None` when there's no twila.toml beside the entry file.
    pub env: Option<std::collections::BTreeMap<String, crate::env::EnvKind>>,
    /// The sign-in providers twila.toml's `[auth.<name>]` tables name.
    pub auth: Vec<String>,
    /// Above 0 while checking the arguments of a call already reported:
    /// "can't tell what this is" (E0205) inside them is the same mistake.
    quiet: u32,
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

fn replace(title: impl Into<String>, span: Span, with: impl Into<String>, c: Confidence) -> Fix {
    Fix {
        title: title.into(),
        confidence: c,
        edits: vec![Edit {
            span,
            insert: with.into(),
        }],
    }
}

fn strip(name: &str) -> &str {
    name.strip_suffix('_').unwrap_or(name)
}

impl<'p> Checker<'p> {
    pub fn new(p: &'p Program, std_file: FileId) -> Self {
        let std = Std::index(p, std_file);
        let body = Body {
            kind: BodyKind::Init,
            ret: Ty::Unit,
            err: None,
            can_await: false,
            what: String::new(),
            fn_span: None,
        };
        Checker {
            p,
            std,
            t: Table::default(),
            diags: p.files.iter().map(|_| Vec::new()).collect(),
            expr_tys: HashMap::new(),
            call_args: HashMap::new(),
            implicit_tys: HashMap::new(),
            last_args: None,
            locals: HashMap::new(),
            members: HashMap::new(),
            consts: HashMap::new(),
            in_progress: HashSet::new(),
            ctx: Ctx {
                file: std_file,
                ui: None,
                adt: None,
                env: HashMap::new(),
                bounds: HashMap::new(),
                body,
            },
            pending: Pending::default(),
            unchangeable: HashSet::new(),
            caught: None,
            catch_end: None,
            env: None,
            auth: Vec::new(),
            quiet: 0,
        }
    }

    // -------------------------------------------------------------- helpers

    fn m(&self, f: FileId) -> &'p Module {
        &self.p.files[f.index()].module
    }

    fn item(&self, d: Def) -> &'p Item {
        &self.m(d.file).items[d.item.index()]
    }

    fn def_name(&self, d: Def) -> String {
        self.item(d)
            .name
            .as_ref()
            .map(|n| n.text.clone())
            .unwrap_or_default()
    }

    fn show(&self, t: &Ty) -> String {
        let t = self.t.resolve(t);
        show(&t, &|d| self.def_name(d))
    }

    /// "a number (`Int`)", "text (`String`)", "a `Todo`".
    fn describe(&self, t: &Ty) -> String {
        let t = self.t.resolve(t);
        match &t {
            Ty::Named(d, _) if *d == self.std.int || *d == self.std.float => {
                format!("a number (`{}`)", self.show(&t))
            }
            Ty::Named(d, _) if *d == self.std.string => "text (`String`)".into(),
            Ty::Named(d, _) if *d == self.std.bool_ => "`true` or `false` (`Bool`)".into(),
            Ty::Named(d, _) if *d == self.std.view => "a view".into(),
            Ty::Unit => "nothing".into(),
            Ty::Optional(_) => format!("an optional `{}`", self.show(&t)),
            Ty::Fn(_) => format!("a function (`{}`)", self.show(&t)),
            Ty::TypeValue(d) => format!("the type `{}`", self.def_name(*d)),
            Ty::Module(d) => format!("the module `{}`", self.def_name(*d)),
            _ => {
                let s = self.show(&t);
                format!("{} `{s}`", article(&s))
            }
        }
    }

    fn span(&self, e: ExprId) -> Span {
        self.m(self.ctx.file).expr_spans[e.index()]
    }

    fn snippet(&self, span: Span) -> &'p str {
        let text = &self.p.files[self.ctx.file.index()].text;
        &text[span.start as usize..span.end as usize]
    }

    /// The last character of `span` (which may be more than one byte).
    fn last_char(&self, span: Span) -> Span {
        let text = &self.p.files[self.ctx.file.index()].text[..span.end as usize];
        let len = text.chars().next_back().map_or(0, char::len_utf8) as u32;
        Span::new(span.end - len.min(span.end - span.start), span.end)
    }

    fn report(&mut self, d: Diagnostic) {
        if self.quiet > 0 && d.code == "E0205" {
            return;
        }
        self.diags[self.ctx.file.index()].push(d);
    }

    fn named(&self, d: Def) -> Ty {
        Ty::Named(d, Vec::new())
    }

    fn int(&self) -> Ty {
        self.named(self.std.int)
    }
    fn float(&self) -> Ty {
        self.named(self.std.float)
    }
    fn bool_(&self) -> Ty {
        self.named(self.std.bool_)
    }
    fn string(&self) -> Ty {
        self.named(self.std.string)
    }
    fn view(&self) -> Ty {
        self.named(self.std.view)
    }

    /// Whether a block, `if` or `match` here builds views: in a view body,
    /// where a view is expected. In an argument (`Text(if a { "x" } else {
    /// "y" })`) or a `let`, it gives a value like anywhere else.
    fn builds(&self, exp: Option<&Ty>) -> bool {
        self.ctx.body.kind == BodyKind::View && exp.is_some_and(|t| self.is(t, self.std.view))
    }

    fn is(&self, t: &Ty, d: Def) -> bool {
        matches!(self.t.shallow(t), Ty::Named(x, _) if x == d)
    }

    /// E0135: a whole number no `Int` can hold.
    fn fits_int(&mut self, digits: &str, span: Span) {
        if digits.replace('_', "").parse::<i64>().is_ok() {
            return;
        }
        self.report(
            Diagnostic::error("E0135", "this number is too big for an `Int`", span)
                .with_label("an `Int` goes up to 9,223,372,036,854,775,807")
                .with_note("keep an id or a card number as text: `\"99999999999999999999\"`")
                .with_note("for a size that needn't be exact, use a `Float`: write `.0` after it"),
        );
    }

    fn is_number(&self, t: &Ty) -> bool {
        self.is(t, self.std.int) || self.is(t, self.std.float)
    }

    /// Whether `<` works on it: numbers, text, money, dates and durations
    /// (and a type not known yet).
    fn orderable(&self, t: &Ty) -> bool {
        let t = self.t.shallow(t);
        matches!(t, Ty::Var(_))
            || t.is_error()
            || self.is_number(&t)
            || self.is(&t, self.std.string)
            || self.is(&t, self.std.money)
            || ["Date", "Duration"]
                .iter()
                .any(|n| self.std.types.get(*n).is_some_and(|d| self.is(&t, *d)))
    }

    fn binding_of(&self, t: Ty) -> Ty {
        Ty::Named(self.std.binding, vec![t])
    }

    /// `Binding<T>` → `T`; anything else unchanged.
    fn deref(&self, t: &Ty) -> Ty {
        match self.t.shallow(t) {
            Ty::Named(d, args) if d == self.std.binding && args.len() == 1 => {
                self.t.shallow(&args[0])
            }
            t => t,
        }
    }

    fn generics_of(&self, d: Def) -> Vec<String> {
        let names = |g: &Vec<GenericParam>| g.iter().map(|g| g.name.text.clone()).collect();
        match &self.item(d).kind {
            ItemKind::Adt(a) => names(&a.generics),
            ItemKind::Interface(i) => names(&i.generics),
            _ => Vec::new(),
        }
    }

    fn with_ctx<T>(&mut self, ctx: Ctx, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = std::mem::replace(&mut self.ctx, ctx);
        let saved_pending = std::mem::take(&mut self.pending);
        let out = f(self);
        self.ctx = saved;
        self.pending = saved_pending;
        out
    }

    fn item_ctx(&self, d: Def) -> Ctx {
        let mut ctx = Ctx {
            file: d.file,
            ui: None,
            adt: None,
            env: HashMap::new(),
            bounds: HashMap::new(),
            body: Body {
                kind: BodyKind::Init,
                ret: Ty::Unit,
                err: None,
                can_await: false,
                what: String::new(),
                fn_span: None,
            },
        };
        match &self.item(d).kind {
            ItemKind::Ui(_) => ctx.ui = Some(d),
            ItemKind::Adt(a) => {
                ctx.adt = Some(d);
                for g in &a.generics {
                    ctx.env
                        .insert(g.name.text.clone(), Ty::Param(d, g.name.text.clone()));
                }
            }
            _ => {}
        }
        ctx
    }

    // -------------------------------------------------------------- types

    pub fn lower(&mut self, file: FileId, t: TypeId) -> Ty {
        let m = self.m(file);
        match m.ty(t) {
            TypeRef::Missing => Ty::Error,
            TypeRef::Optional(inner) => Ty::Optional(Box::new(self.lower(file, *inner))),
            TypeRef::Fn {
                params,
                is_async,
                ret,
                err,
            } => {
                let params = params.iter().map(|p| self.lower(file, *p)).collect();
                let ret = ret.map(|r| self.lower(file, r)).unwrap_or(Ty::Unit);
                let err = err.map(|e| self.lower(file, e));
                Ty::fun(params, ret, err, *is_async)
            }
            TypeRef::Path { res, args, .. } => {
                let args: Vec<Ty> = args.iter().map(|a| self.lower(file, *a)).collect();
                let def = match res {
                    Res::Item(f, i) => Def { file: *f, item: *i },
                    Res::Builtin(b) => match self.std.types.get(b.name) {
                        Some(d) => *d,
                        None => return Ty::Error,
                    },
                    Res::Generic(n) => {
                        return self.ctx.env.get(n).cloned().unwrap_or(Ty::Error);
                    }
                    _ => return Ty::Error,
                };
                let want = self.generics_of(def).len();
                let mut args = args;
                args.resize(want, Ty::Error);
                Ty::Named(def, args)
            }
        }
    }

    /// Lower `t` with `env` standing for type parameters.
    fn lower_in(&mut self, file: FileId, t: TypeId, env: &HashMap<String, Ty>) -> Ty {
        let saved = std::mem::replace(&mut self.ctx.env, env.clone());
        let out = self.lower(file, t);
        self.ctx.env = saved;
        out
    }

    /// The signature of `func`, declared in `file`, with `env` for the type
    /// parameters around it. Its own type parameters become fresh variables.
    fn sig(
        &mut self,
        file: FileId,
        func: &'p Function,
        what: String,
        env: &HashMap<String, Ty>,
    ) -> Sig {
        let mut env = env.clone();
        let mut generics = Vec::new();
        for g in &func.generics {
            let v = self.t.fresh();
            env.insert(g.name.text.clone(), v.clone());
            generics.push(v);
        }
        let mut bounds = Vec::new();
        for (g, v) in func.generics.iter().zip(&generics) {
            if !g.bounds.is_empty() {
                let b = g
                    .bounds
                    .iter()
                    .map(|b| self.lower_in(file, *b, &env))
                    .collect();
                bounds.push((v.clone(), b));
            }
        }
        let m = self.m(file);
        let params = func
            .params
            .iter()
            .map(|p| {
                let ty =
                    p.ty.map(|t| self.lower_in(file, t, &env))
                        .unwrap_or(Ty::Error);
                PSig {
                    name: strip(&m.local(p.local).name.text).to_string(),
                    ty: if p.bind { self.binding_of(ty) } else { ty },
                    has_default: p.default.is_some(),
                }
            })
            .collect();
        let ret = func
            .ret
            .map(|r| self.lower_in(file, r, &env))
            .unwrap_or(Ty::Unit);
        let err = func.err.map(|e| self.lower_in(file, e, &env));
        Sig {
            what,
            params,
            ret,
            err,
            is_async: func.is_async,
            view: false,
            generics,
            bounds,
        }
    }

    fn fn_ty(sig: &Sig) -> Ty {
        Ty::fun(
            sig.params.iter().map(|p| p.ty.clone()).collect(),
            sig.ret.clone(),
            sig.err.clone(),
            sig.is_async,
        )
    }

    /// A function in a module of `std/core.twl`.
    fn std_fn(&mut self, module: &str, name: &str) -> Option<Sig> {
        let d = *self.std.modules.get(module)?;
        let ItemKind::Extern(e) = &self.item(d).kind else {
            return None;
        };
        let m = e.fns.iter().find(|f| f.name.text == name)?;
        let shown = if name == "init" {
            self.def_name(d)
        } else {
            name.to_string()
        };
        let mut s = self.sig(d.file, &m.func, format!("`{shown}`"), &HashMap::new());
        s.view = module == "views";
        Some(s)
    }

    /// The constructor `X(...)` of a built-in type, from `extern module x`.
    fn std_init(&mut self, type_name: &str) -> Option<Sig> {
        let mut s = self.std_fn(&type_name.to_lowercase(), "init")?;
        s.what = format!("`{type_name}`");
        Some(s)
    }

    // -------------------------------------------------------------- members

    /// Field, method or case `name` of a value of type `t`.
    fn member(&mut self, t: &Ty, name: &str, want_call: bool) -> Option<Member> {
        let t = self.deref(t);
        match t {
            Ty::Named(d, args) => self.member_of(d, &args, name, want_call),
            Ty::Param(_, n) => {
                let bounds = self.ctx.bounds.get(&n).cloned().unwrap_or_default();
                bounds.iter().find_map(|b| self.member(b, name, want_call))
            }
            Ty::TypeValue(d) => self.static_member(d, name),
            Ty::Module(d) => {
                if self.is_env(d) {
                    let kind = *self.env.as_ref()?.get(name)?;
                    let ty = match kind {
                        crate::env::EnvKind::Text => self.string(),
                        crate::env::EnvKind::Int => self.int(),
                        crate::env::EnvKind::Float => self.float(),
                        crate::env::EnvKind::Bool => self.named(self.std.bool_),
                    };
                    return Some(Member::Field { ty, mutable: false });
                }
                let ItemKind::Extern(e) = &self.item(d).kind else {
                    return None;
                };
                let m = e.fns.iter().find(|f| f.name.text == name)?;
                let sig = self.sig(
                    d.file,
                    &m.func,
                    format!("`{}.{name}`", self.def_name(d)),
                    &HashMap::new(),
                );
                Some(Member::Method(sig))
            }
            _ => None,
        }
    }

    fn member_of(&mut self, d: Def, args: &[Ty], name: &str, want_call: bool) -> Option<Member> {
        let env: HashMap<String, Ty> = self
            .generics_of(d)
            .into_iter()
            .zip(args.iter().cloned())
            .collect();
        let item = self.item(d);
        let (fields, methods): (&'p [Field], &'p [Method]) = match &item.kind {
            ItemKind::Adt(a) => (&a.fields, &a.methods),
            ItemKind::Interface(i) => (&i.fields, &i.fns),
            _ => return None,
        };
        let entity = matches!(&item.kind, ItemKind::Adt(a) if a.kind == AdtKind::Entity)
            || self.std.entities.contains(&d);
        let field = fields.iter().find(|f| strip(&f.name.text) == name);
        let method = methods.iter().find(|m| m.name.text == name);
        let as_field = |this: &mut Self, f: &'p Field| {
            let ty =
                f.ty.map(|t| this.lower_in(d.file, t, &env))
                    .unwrap_or(Ty::Error);
            Member::Field {
                ty,
                mutable: entity && (f.mutable == Some(true) || d.file == this.std.file),
            }
        };
        match (field, method) {
            (Some(f), Some(m)) => Some(if want_call {
                Member::Method(self.sig(d.file, &m.func, format!("`{name}`"), &env))
            } else {
                as_field(self, f)
            }),
            (Some(f), None) => Some(as_field(self, f)),
            (None, Some(m)) => Some(Member::Method(self.sig(
                d.file,
                &m.func,
                format!("`{name}`"),
                &env,
            ))),
            (None, None) => {
                // Every `type` can make a changed copy: `user.with(name: "Ama")`.
                if name == "with"
                    && let ItemKind::Adt(a) = &item.kind
                    && a.kind == AdtKind::Type
                {
                    let params = a
                        .fields
                        .iter()
                        .map(|f| PSig {
                            name: f.name.text.clone(),
                            ty: f
                                .ty
                                .map(|t| self.lower_in(d.file, t, &env))
                                .unwrap_or(Ty::Error),
                            has_default: true,
                        })
                        .collect();
                    return Some(Member::Method(Sig {
                        what: "`with`".into(),
                        params,
                        ret: Ty::Named(d, args.to_vec()),
                        err: None,
                        is_async: false,
                        view: false,
                        generics: Vec::new(),
                        bounds: Vec::new(),
                    }));
                }
                None
            }
        }
    }

    fn static_member(&mut self, d: Def, name: &str) -> Option<Member> {
        if let ItemKind::Adt(a) = &self.item(d).kind
            && let Some(i) = a.cases.iter().position(|c| c.name.text == name)
        {
            return Some(Member::Case(d, i));
        }
        // `Payee.all`: a stored entity's name is its table (ADR-027).
        if let ItemKind::Adt(a) = &self.item(d).kind
            && a.stored
        {
            let table = *self.std.types.get("Table")?;
            return self.member_of(table, &[Ty::Named(d, Vec::new())], name, true);
        }
        if d.file == self.std.file {
            let type_name = self.def_name(d);
            return self
                .std_fn(&type_name.to_lowercase(), name)
                .map(Member::Method);
        }
        None
    }

    fn member_names(&self, t: &Ty) -> Vec<String> {
        let names = |fields: &[Field], methods: &[Method]| {
            fields
                .iter()
                .map(|f| strip(&f.name.text).to_string())
                .chain(methods.iter().map(|m| m.name.text.clone()))
                .collect::<Vec<_>>()
        };
        match self.deref(t) {
            Ty::Named(d, _) => match &self.item(d).kind {
                ItemKind::Adt(a) => names(&a.fields, &a.methods),
                ItemKind::Interface(i) => names(&i.fields, &i.fns),
                _ => Vec::new(),
            },
            Ty::TypeValue(d) => match &self.item(d).kind {
                // A stored entity's table (ADR-027).
                ItemKind::Adt(a) if a.stored => match self.std.types.get("Table") {
                    Some(t) => self.member_names(&Ty::Named(*t, Vec::new())),
                    None => Vec::new(),
                },
                ItemKind::Adt(a) => a.cases.iter().map(|c| c.name.text.clone()).collect(),
                _ => {
                    let lower = self.def_name(d).to_lowercase();
                    self.module_fns(&lower)
                }
            },
            Ty::Module(d) => self.module_fns(&self.def_name(d)),
            _ => Vec::new(),
        }
    }

    fn module_fns(&self, module: &str) -> Vec<String> {
        let Some(d) = self.std.modules.get(module) else {
            return Vec::new();
        };
        match &self.item(*d).kind {
            ItemKind::Extern(e) => e
                .fns
                .iter()
                .map(|f| f.name.text.clone())
                .filter(|n| n != "init")
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The enum behind `t`, if it is one (looking through `?` and bindings).
    fn enum_of(&self, t: &Ty) -> Option<(Def, &'p Adt)> {
        let t = match self.deref(t) {
            Ty::Optional(inner) => self.t.shallow(&inner),
            t => t,
        };
        match t {
            Ty::Named(d, _) => match &self.item(d).kind {
                ItemKind::Adt(a) if a.kind == AdtKind::Enum => Some((d, a)),
                _ => None,
            },
            _ => None,
        }
    }

    fn case_fields(&mut self, d: Def, case: usize, args: &[Ty]) -> Vec<PSig> {
        let env: HashMap<String, Ty> = self
            .generics_of(d)
            .into_iter()
            .zip(args.iter().cloned())
            .collect();
        let ItemKind::Adt(a) = &self.item(d).kind else {
            return Vec::new();
        };
        a.cases[case]
            .fields
            .iter()
            .map(|(n, t)| PSig {
                name: n.text.clone(),
                ty: t
                    .map(|t| self.lower_in(d.file, t, &env))
                    .unwrap_or(Ty::Error),
                has_default: false,
            })
            .collect()
    }

    // -------------------------------------------------------------- declarations

    /// The declared type of every field and case field in user files.
    /// Run after checking: any diagnostics it makes were made already,
    /// so they're dropped.
    pub fn field_types(&mut self) -> HashMap<(FileId, TypeId), Ty> {
        let saved = self.diags.clone();
        let mut out = HashMap::new();
        for (f, file) in self.p.files.iter().enumerate() {
            let fid = FileId(f as u32);
            for item in &file.module.items {
                // Native functions' parameter and result types (ADR-017),
                // the built-in ones' too.
                if let ItemKind::Extern(x) = &item.kind {
                    for m in &x.fns {
                        let tys = m.func.params.iter().filter_map(|p| p.ty);
                        for t in tys.chain(m.func.ret) {
                            out.insert((fid, t), Ty::Unit);
                        }
                    }
                    continue;
                }
                // Built-in interfaces of plain fields a native reply fills
                // in (`Transaction`), ADR-036.
                if let ItemKind::Interface(i) = &item.kind
                    && fid == self.std.file
                    && i.generics.is_empty()
                {
                    for t in i.fields.iter().filter_map(|f| f.ty) {
                        out.insert((fid, t), Ty::Unit);
                    }
                    continue;
                }
                if fid == self.std.file {
                    continue;
                }
                let ItemKind::Adt(a) = &item.kind else {
                    continue;
                };
                let tys = a.fields.iter().filter_map(|f| f.ty).chain(
                    a.cases
                        .iter()
                        .flat_map(|c| c.fields.iter().filter_map(|f| f.1)),
                );
                for t in tys {
                    out.insert((fid, t), Ty::Unit);
                }
            }
        }
        let keys: Vec<_> = out.keys().copied().collect();
        for (fid, t) in keys {
            let ty = self.lower(fid, t);
            out.insert((fid, t), ty);
        }
        self.diags = saved;
        out
    }

    /// Every expression's type, with solved inference variables filled in.
    pub fn finished_types(&mut self) -> HashMap<(FileId, ExprId), Ty> {
        std::mem::take(&mut self.expr_tys)
            .into_iter()
            .map(|(k, t)| (k, self.t.resolve(&t)))
            .collect()
    }

    /// The type of every local, with inference finished.
    pub fn finished_locals(&mut self) -> HashMap<(FileId, LocalId), Ty> {
        std::mem::take(&mut self.locals)
            .into_iter()
            .map(|(k, t)| (k, self.t.resolve(&t)))
            .collect()
    }

    /// What each `.case` was expected to be, with inference finished.
    pub fn finished_implicit(&mut self) -> HashMap<(FileId, ExprId), Ty> {
        std::mem::take(&mut self.implicit_tys)
            .into_iter()
            .map(|(k, t)| (k, self.t.resolve(&t)))
            .collect()
    }

    pub fn run(&mut self) {
        for f in 0..self.p.files.len() {
            let file = FileId(f as u32);
            if file == self.std.file {
                continue;
            }
            for i in 0..self.m(file).items.len() {
                self.check_item(Def {
                    file,
                    item: ItemId(i as u32),
                });
            }
        }
        // Record final types.
        let tys: Vec<_> = self.expr_tys.keys().copied().collect();
        for k in tys {
            let t = self.t.resolve(&self.expr_tys[&k]);
            self.expr_tys.insert(k, t);
        }
    }

    fn check_item(&mut self, d: Def) {
        let item = self.item(d);
        let ctx = self.item_ctx(d);
        match &item.kind {
            ItemKind::Const { .. } => {
                self.const_ty(d);
            }
            ItemKind::Fn(func) => {
                let name = item
                    .name
                    .as_ref()
                    .map(|n| n.text.clone())
                    .unwrap_or_default();
                self.with_ctx(ctx, |this| this.check_fn(func, &name, item.span));
            }
            ItemKind::Adt(a) => self.with_ctx(ctx, |this| this.check_adt(d, a)),
            ItemKind::Test(body, _) => {
                let mut ctx = ctx;
                ctx.body = Body {
                    kind: BodyKind::Test,
                    ret: Ty::Unit,
                    err: None,
                    can_await: true,
                    what: "the test".into(),
                    fn_span: None,
                };
                self.with_ctx(ctx, |this| {
                    this.expr(*body, Some(&Ty::Unit));
                });
            }
            ItemKind::Ui(ui) => self.with_ctx(ctx, |this| this.check_ui(d, ui)),
            _ => {}
        }
    }

    fn check_fn(&mut self, func: &'p Function, name: &str, span: Span) {
        let file = self.ctx.file;
        let mut env = self.ctx.env.clone();
        let mut bounds = self.ctx.bounds.clone();
        let owner = self.ctx.adt.or(self.ctx.ui).unwrap_or(Def {
            file,
            item: ItemId(u32::MAX),
        });
        for g in &func.generics {
            env.insert(g.name.text.clone(), Ty::Param(owner, g.name.text.clone()));
        }
        for g in &func.generics {
            let b = g
                .bounds
                .iter()
                .map(|b| self.lower_in(file, *b, &env))
                .collect();
            bounds.insert(g.name.text.clone(), b);
        }
        self.ctx.env = env;
        self.ctx.bounds = bounds;
        for p in &func.params {
            let ty = p.ty.map(|t| self.lower(file, t)).unwrap_or(Ty::Error);
            let ty = if p.bind { self.binding_of(ty) } else { ty };
            if let Some(default) = p.default {
                self.check(default, &ty);
            }
            self.locals.insert((file, p.local), ty);
        }
        let ret = func.ret.map(|r| self.lower(file, r)).unwrap_or(Ty::Unit);
        let err = func.err.map(|e| self.lower(file, e));
        self.ctx.body = Body {
            kind: BodyKind::Fn,
            ret: ret.clone(),
            err,
            can_await: func.is_async,
            what: format!("`fn {name}`"),
            fn_span: Some(span),
        };
        if let Some(body) = func.body {
            let t = self.expr(body, Some(&ret));
            self.missing_result(body, &t, &ret);
        }
    }

    /// E0212: a body that should give a value ends without one.
    fn missing_result(&mut self, body: ExprId, got: &Ty, want: &Ty) {
        if *want == Ty::Unit
            || want.is_error()
            || matches!(got, Ty::Never | Ty::Error)
            || *got != Ty::Unit
        {
            return;
        }
        let span = self.span(body);
        let end = self.last_char(span);
        let what = self.ctx.body.what.clone();
        let want = self.describe(want);
        self.report(
            Diagnostic::error(
                "E0212",
                format!("{what} should give {want}, but it ends without one"),
                end,
            )
            .with_label("the last line here should be the result")
            .with_note(
                "the last expression of a body is its result; `return x` leaves early with one",
            ),
        );
    }

    fn check_adt(&mut self, d: Def, a: &'p Adt) {
        let file = d.file;
        for f in &a.fields {
            if let (Some(t), Some(default)) = (f.ty, f.default) {
                let ty = self.lower(file, t);
                self.check(default, &ty);
            }
        }
        if a.stored {
            self.check_stored(d, a);
        }
        for m in &a.methods {
            let saved = self.ctx.clone();
            self.check_fn(&m.func, &m.name.text, m.span);
            self.ctx = saved;
        }
        // E0211: `type Product: Priced` must have what `Priced` needs.
        for c in &a.conforms {
            let iface = self.lower(file, *c);
            let span = self.m(file).type_spans[c.index()];
            let self_ty = Ty::Named(d, Vec::new());
            if let Some(missing) = self.missing_members(&self_ty, &iface) {
                let name = self.def_name(d);
                let iface_name = self.show(&iface);
                let first = missing[0].clone();
                let mut diag = Diagnostic::error(
                    "E0211",
                    format!(
                        "`{name}` says it's `{iface_name}`, but it has no `{}`",
                        first.0
                    ),
                    span,
                )
                .with_label(format!("`{iface_name}` needs `{}`", first.1));
                if missing.len() > 1 {
                    let rest: Vec<String> =
                        missing[1..].iter().map(|m| format!("`{}`", m.1)).collect();
                    diag = diag.with_note(format!("it also needs {}", rest.join(", ")));
                }
                // Add the missing fields before the closing `}`.
                let fields: Vec<&(String, String, bool)> = missing.iter().filter(|m| m.2).collect();
                let item_span = self.item(d).span;
                let text = &self.p.files[file.index()].text;
                if fields.len() == missing.len() && text[..item_span.end as usize].ends_with('}') {
                    let close = item_span.end - 1;
                    let line_start = text[..close as usize]
                        .rfind('\n')
                        .map(|i| i as u32 + 1)
                        .unwrap_or(0);
                    let insert: String = fields.iter().map(|m| format!("  {}\n", m.1)).collect();
                    diag = diag.with_fix(
                        Fix::insert("add the missing fields", line_start, insert).medium(),
                    );
                }
                self.report(diag);
            }
        }
    }

    /// A `stored entity` (ADR-027): an `id: Id` that never changes (E0214),
    /// fields that can be saved (E0215), and indexes on fields a column can
    /// hold (E0216).
    fn check_stored(&mut self, d: Def, a: &'p Adt) {
        let file = d.file;
        let name = self.def_name(d);
        let id_ty = self.std.types.get("Id").copied();
        let text = &self.p.files[file.index()].text;
        match a.fields.iter().find(|f| f.name.text == "id") {
            None => {
                let item = self.item(d);
                let at = item.name.as_ref().map_or(item.span, |n| n.span);
                let mut diag = Diagnostic::error(
                    "E0214",
                    format!("`stored entity {name}` needs an `id`"),
                    at,
                )
                .with_label("each record is kept under its id")
                .with_note("`id: Id = Id.new()` gives each new record its own; `Id(\"...\")` keeps a server's");
                if let Some(open) = text[item.span.start as usize..item.span.end as usize].find('{')
                {
                    let at = item.span.start + open as u32 + 1;
                    diag = diag.with_fix(Fix::insert(
                        "add `id: Id = Id.new()`",
                        at,
                        "\n  id: Id = Id.new()",
                    ));
                }
                self.report(diag);
            }
            Some(f) => {
                let ty = f.ty.map(|t| self.lower(file, t));
                let is_id = matches!(&ty, Some(Ty::Named(t, _)) if Some(*t) == id_ty);
                if ty.as_ref().is_some_and(|t| !t.is_error()) && !is_id {
                    let shown = self.show(ty.as_ref().expect("checked"));
                    self.report(
                        Diagnostic::error(
                            "E0214",
                            format!("a stored record's `id` is an `Id`, not `{shown}`"),
                            f.name.span,
                        )
                        .with_label("records are kept and found by an `Id`")
                        .with_note("`Id(\"...\")` makes an `Id` from a server's text id"),
                    );
                } else if f.mutable == Some(true) {
                    let start = text[..f.name.span.start as usize]
                        .rfind("var")
                        .unwrap_or(f.name.span.start as usize)
                        as u32;
                    self.report(
                        Diagnostic::error(
                            "E0214",
                            "a stored record's `id` can't change",
                            f.name.span,
                        )
                        .with_label("each record is kept under its id")
                        .with_fix(Fix::remove(
                            "remove `var`",
                            Span::new(start, f.name.span.start),
                        )),
                    );
                }
            }
        }
        for f in &a.fields {
            let Some(t) = f.ty else { continue };
            let ty = self.lower(file, t);
            if ty.is_error() {
                continue;
            }
            if !self.sendable(&ty) {
                let shown = self.show(&ty);
                let inner = match self.t.shallow(&ty) {
                    Ty::Optional(inner) => *inner,
                    t => t,
                };
                let label = match &inner {
                    Ty::Fn(_) => "a function can't be saved".to_string(),
                    _ if self.is_entity(&inner) => {
                        format!("`{}` is an entity; keep its id instead", self.show(&inner))
                    }
                    _ => format!("`{shown}` isn't plain data"),
                };
                self.report(
                    Diagnostic::error(
                        "E0215",
                        format!("a stored record can't keep `{shown}`"),
                        f.name.span,
                    )
                    .with_label(label)
                    .with_note("stored records keep plain data: text, numbers, dates, ids, enums, records and lists of them"),
                );
                continue;
            }
            if let Some(span) = f.indexed
                && !self.indexable(&ty)
            {
                let shown = self.show(&ty);
                self.report(
                    Diagnostic::error(
                        "E0216",
                        format!("an `indexed` field can't be `{shown}`"),
                        span,
                    )
                    .with_label("an index holds one simple value per record")
                    .with_note("index text, numbers, `Bool`, `Id`, `Date`, `Duration` or an `enum` without values")
                    .with_fix(Fix::remove(
                        "remove `indexed`",
                        Span::new(span.start, f.name.span.start.min(span.end + 1)),
                    )),
                );
            }
        }
    }

    /// A value an index column can hold (ADR-027).
    fn indexable(&self, t: &Ty) -> bool {
        match self.t.shallow(t) {
            Ty::Optional(inner) => self.indexable(&inner),
            Ty::Named(d, _) => {
                ["Int", "Float", "Bool", "String", "Id", "Date", "Duration"]
                    .iter()
                    .any(|n| self.std.types.get(*n) == Some(&d))
                    || matches!(
                        &self.item(d).kind,
                        ItemKind::Adt(a) if a.kind == AdtKind::Enum
                            && a.generics.is_empty()
                            && a.cases.iter().all(|c| c.fields.is_empty())
                    )
            }
            _ => false,
        }
    }

    /// What `t` lacks to satisfy the interface `iface`: (name, `name: Type`, is a field).
    fn missing_members(&mut self, t: &Ty, iface: &Ty) -> Option<Vec<(String, String, bool)>> {
        let Ty::Named(i, args) = self.t.shallow(iface) else {
            return None;
        };
        let ItemKind::Interface(spec) = &self.item(i).kind else {
            return None;
        };
        let env: HashMap<String, Ty> = self.generics_of(i).into_iter().zip(args).collect();
        let mut missing = Vec::new();
        for f in &spec.fields {
            let want =
                f.ty.map(|t| self.lower_in(i.file, t, &env))
                    .unwrap_or(Ty::Error);
            let ok = match self.member(t, &f.name.text, false) {
                Some(Member::Field { ty, .. }) => self.t.try_unify(&ty, &want),
                _ => false,
            };
            if !ok {
                missing.push((
                    f.name.text.clone(),
                    format!("{}: {}", f.name.text, self.show(&want)),
                    true,
                ));
            }
        }
        for m in &spec.fns {
            if !matches!(self.member(t, &m.name.text, true), Some(Member::Method(_))) {
                missing.push((m.name.text.clone(), format!("fn {}", m.name.text), false));
            }
        }
        (!missing.is_empty()).then_some(missing)
    }

    fn check_ui(&mut self, d: Def, ui: &'p Ui) {
        let file = d.file;
        for p in &ui.params {
            if let (Some(t), Some(default)) = (p.ty, p.default) {
                let ty = self.lower(file, t);
                self.check(default, &ty);
            }
        }
        for (i, m) in ui.members.iter().enumerate() {
            match &m.kind {
                MemberKind::State {
                    secure: true, name, ..
                } => {
                    let t = self.member_ty(d, i as u32);
                    self.secure_state(d, name, &t);
                }
                MemberKind::State { .. } | MemberKind::Derived { .. } | MemberKind::Let { .. } => {
                    self.member_ty(d, i as u32);
                }
                MemberKind::View(body) => {
                    let mut ctx = self.item_ctx(d);
                    ctx.body = Body {
                        kind: BodyKind::View,
                        ret: self.view(),
                        err: None,
                        can_await: false,
                        what: "the `view`".into(),
                        fn_span: None,
                    };
                    let view = self.view();
                    self.with_ctx(ctx, |this| {
                        this.expr(*body, Some(&view));
                    });
                }
                MemberKind::On {
                    event,
                    params,
                    body,
                } => {
                    let mut ctx = self.item_ctx(d);
                    ctx.body = Body {
                        kind: BodyKind::Handler,
                        ret: Ty::Unit,
                        err: None,
                        can_await: true,
                        what: format!("`on {}`", event.text),
                        fn_span: None,
                    };
                    for p in params {
                        // `on open(link)`: the link that opened the app.
                        // `on location(here)`: where the phone is now.
                        // `on region(crossing)`: a watched region crossed.
                        // `on tick(dt)`: seconds, a Float (docs/02 §13).
                        // `on drag(d)`, `on pinch(p)`, `on swipe(dir)`: what
                        // the gesture did.
                        let std = match event.text.as_str() {
                            "open" => "Link",
                            "crash" => "CrashReport",
                            "track" => "Tracked",
                            // A purchase that completed outside `Store.buy`.
                            "purchase" => "Transaction",
                            "push" => "PushMessage",
                            "location" => "Location",
                            "region" => "RegionCrossing",
                            // `on visit(place)`: the phone arrived in another
                            // city or country (ADR-044).
                            "visit" => "Visit",
                            // `on stop(stop)`: it stayed somewhere, or left
                            // (ADR-059).
                            "stop" => "Stop",
                            // Bluetooth (ADR-056): a device found while
                            // scanning, a subscribed characteristic's value.
                            "found" => "BluetoothDevice",
                            "reading" => "BluetoothReading",
                            "drag" | "dragEnd" => "Drag",
                            "pinch" | "pinchEnd" => "Pinch",
                            "rotate" | "rotateEnd" => "Rotate",
                            "swipe" => "Direction",
                            _ => "",
                        };
                        let ty = match self.std.types.get(std) {
                            Some(t) => self.named(*t),
                            // `on pushToken(token)`: the phone's push token.
                            None if event.text == "pushToken" => self.string(),
                            None => self.float(),
                        };
                        self.locals.insert((file, *p), ty);
                    }
                    self.with_ctx(ctx, |this| {
                        this.expr(*body, Some(&Ty::Unit));
                    });
                }
                MemberKind::Change {
                    event,
                    values,
                    body,
                } => {
                    // Read after every event, like a `derived`: no waiting.
                    for v in values {
                        let ctx = self.item_ctx(d);
                        self.with_ctx(ctx, |this| {
                            this.infer(*v);
                        });
                    }
                    let mut ctx = self.item_ctx(d);
                    ctx.body = Body {
                        kind: BodyKind::Handler,
                        ret: Ty::Unit,
                        err: None,
                        can_await: true,
                        what: format!("`on {}`", event.text),
                        fn_span: None,
                    };
                    self.with_ctx(ctx, |this| {
                        this.expr(*body, Some(&Ty::Unit));
                    });
                }
                MemberKind::Fn(method) => {
                    let ctx = self.item_ctx(d);
                    self.with_ctx(ctx, |this| {
                        this.check_fn(&method.func, &method.name.text, method.span)
                    });
                }
                MemberKind::Start(target) => {
                    let ctx = self.item_ctx(d);
                    self.with_ctx(ctx, |this| this.screen_ref(target));
                }
                MemberKind::Missing => {}
                MemberKind::Canvas(args) => {
                    let ctx = self.item_ctx(d);
                    self.with_ctx(ctx, |this| {
                        if let Some(sig) = this.std_fn("stage", "canvas") {
                            let span = m.span;
                            this.call_args(sig, args, None, span, None);
                        }
                    });
                }
            }
        }
    }

    /// The type of a `state`, `derived` or member `let`, worked out once.
    fn member_ty(&mut self, ui: Def, index: u32) -> Ty {
        if let Some(t) = self.members.get(&(ui, index)) {
            return t.clone();
        }
        let ItemKind::Ui(u) = &self.item(ui).kind else {
            return Ty::Error;
        };
        let Some(member) = u.members.get(index as usize) else {
            return Ty::Error;
        };
        let (name, ty, value) = match &member.kind {
            MemberKind::State {
                name, ty, value, ..
            }
            | MemberKind::Derived { name, ty, value }
            | MemberKind::Let { name, ty, value } => (name, ty, value),
            MemberKind::Fn(m) => {
                let s = self.sig(
                    ui.file,
                    &m.func,
                    format!("`{}`", m.name.text),
                    &HashMap::new(),
                );
                return Self::fn_ty(&s);
            }
            _ => return Ty::Error,
        };
        if !self.in_progress.insert((ui, index)) {
            let ctx = self.item_ctx(ui);
            self.with_ctx(ctx, |this| {
                this.report(
                    Diagnostic::error(
                        "E0205",
                        format!(
                            "Twila can't work out the type of `{}`: it depends on itself",
                            name.text
                        ),
                        name.span,
                    )
                    .with_label("give it a type here, like `: Int`"),
                )
            });
            return Ty::Error;
        }
        let ctx = self.item_ctx(ui);
        let t = self.with_ctx(ctx, |this| {
            let declared = ty.map(|t| this.lower(ui.file, t));
            match (declared, value) {
                (Some(t), Some(v)) => {
                    // Known before the value is checked, so the value
                    // can mention it.
                    this.members.insert((ui, index), t.clone());
                    this.check(*v, &t);
                    t
                }
                (Some(t), None) => t,
                (None, Some(v)) => {
                    let t = this.infer(*v);
                    this.t.resolve(&t)
                }
                (None, None) => Ty::Error,
            }
        });
        self.in_progress.remove(&(ui, index));
        self.members.insert((ui, index), t.clone());
        t
    }

    /// E0213: `secure stored state` holds plain data (a token, a PIN), the
    /// way a background thread takes it: no functions, views or entities.
    fn secure_state(&mut self, ui: Def, name: &Name, t: &Ty) {
        if t.is_error() || self.sendable(t) {
            return;
        }
        let shown = self.show(t);
        let inner = match self.t.shallow(t) {
            Ty::Optional(inner) => *inner,
            t => t,
        };
        let label = match &inner {
            Ty::Fn(_) => "a function can't be saved".to_string(),
            _ if self.is_entity(&inner) => format!(
                "`{}` is an entity; keep the fields you need, or its id",
                self.show(&inner)
            ),
            _ => format!("`{shown}` isn't plain data"),
        };
        let ctx = self.item_ctx(ui);
        self.with_ctx(ctx, |this| {
            this.report(
                Diagnostic::error(
                    "E0213",
                    format!("`secure stored state` can't keep `{shown}`"),
                    name.span,
                )
                .with_label(label)
                .with_note(
                    "the Keychain and Keystore keep small secrets: text, numbers, records and lists of them",
                ),
            )
        });
    }

    fn const_ty(&mut self, d: Def) -> Ty {
        if let Some(t) = self.consts.get(&d) {
            return t.clone();
        }
        let ItemKind::Const { ty, value } = &self.item(d).kind else {
            return Ty::Error;
        };
        let key = (d, u32::MAX);
        if !self.in_progress.insert(key) {
            return Ty::Error;
        }
        let ctx = self.item_ctx(d);
        let t = self.with_ctx(ctx, |this| {
            let declared = ty.map(|t| this.lower(d.file, t));
            match (declared, value) {
                (Some(t), Some(v)) => {
                    this.check(*v, &t);
                    t
                }
                (Some(t), None) => t,
                (None, Some(v)) => {
                    let t = this.infer(*v);
                    this.t.resolve(&t)
                }
                (None, None) => Ty::Error,
            }
        });
        self.in_progress.remove(&key);
        self.consts.insert(d, t.clone());
        t
    }

    fn ui_param_ty(&mut self, ui: Def, index: u32) -> Ty {
        let ItemKind::Ui(u) = &self.item(ui).kind else {
            return Ty::Error;
        };
        let Some(p) = u.params.get(index as usize) else {
            return Ty::Error;
        };
        let ctx = self.item_ctx(ui);
        self.with_ctx(ctx, |this| {
            p.ty.map(|t| this.lower(ui.file, t)).unwrap_or(Ty::Error)
        })
    }

    /// The app that `app.x` means: the one in this file, or the only one.
    fn app(&self) -> Option<Def> {
        let apps_in = |f: usize| {
            self.p.files[f]
                .module
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| matches!(&i.kind, ItemKind::Ui(u) if u.kind == UiKind::App))
                .map(move |(i, _)| Def {
                    file: FileId(f as u32),
                    item: ItemId(i as u32),
                })
        };
        if let Some(a) = apps_in(self.ctx.file.index()).next() {
            return Some(a);
        }
        let mut all = (0..self.p.files.len()).flat_map(apps_in);
        let first = all.next()?;
        all.next().is_none().then_some(first)
    }

    // -------------------------------------------------------------- expressions

    fn infer(&mut self, e: ExprId) -> Ty {
        self.expr(e, None)
    }

    /// The type of what's before a `.`: as `infer`, except that a name
    /// that is both a view and a type (`Link`) is the type there, for its
    /// statics (`Link.open(url)`).
    fn infer_base(&mut self, e: ExprId) -> Ty {
        let m = self.m(self.ctx.file);
        if let Expr::Name {
            res: Res::Builtin(b),
            ..
        } = m.expr(e)
            && b.kind == twila_hir::prelude::BuiltinKind::TypeAndView
            && let Some(d) = self.std.types.get(b.name).copied()
        {
            let t = Ty::TypeValue(d);
            self.expr_tys.insert((self.ctx.file, e), t.clone());
            return t;
        }
        self.infer(e)
    }

    /// Work out `e`'s type with `exp` as the expected type, and report a mismatch.
    pub fn check(&mut self, e: ExprId, exp: &Ty) -> Ty {
        let t = self.expr(e, Some(exp));
        if self.coerce(e, &t, exp, None) {
            exp.clone()
        } else {
            Ty::Error
        }
    }

    fn expr(&mut self, e: ExprId, exp: Option<&Ty>) -> Ty {
        let t = self.expr_inner(e, exp);
        self.expr_tys.insert((self.ctx.file, e), t.clone());
        t
    }

    fn expr_inner(&mut self, e: ExprId, exp: Option<&Ty>) -> Ty {
        let file = self.ctx.file;
        let m = self.m(file);
        let span = self.span(e);
        if !matches!(
            m.expr(e),
            Expr::Call { .. }
                | Expr::Try(_)
                | Expr::Await(_)
                | Expr::Catch { .. }
                | Expr::Field { .. }
                | Expr::Background(_)
                | Expr::Go(..)
        ) {
            // `try`, `await` and `catch` apply to the call right after them.
            self.pending = Pending::default();
        }
        match m.expr(e) {
            Expr::Missing => Ty::Error,
            Expr::Literal(l) => match l {
                Literal::Int(n) => match exp.map(|t| self.t.shallow(t)) {
                    Some(t) if self.is(&t, self.std.float) => t,
                    Some(Ty::Optional(inner)) if self.is(&inner, self.std.float) => self.float(),
                    _ => {
                        self.fits_int(n, span);
                        self.int()
                    }
                },
                Literal::Float(_) => self.float(),
                Literal::Bool(_) => self.bool_(),
                Literal::Color(_) => self.named(self.std.color),
                Literal::None => match exp.map(|t| self.t.shallow(t)) {
                    Some(t @ Ty::Optional(_)) => t,
                    Some(Ty::Error) => Ty::Error,
                    Some(t) => {
                        let want = self.describe(&t);
                        self.report(
                            Diagnostic::error(
                                "E0206",
                                format!("this needs {want}, so it can't be `none`"),
                                span,
                            )
                            .with_label("`none` only fits an optional, like `String?`")
                            .with_note("to allow `none`, add `?` to the type"),
                        );
                        Ty::Error
                    }
                    None => {
                        self.report(
                            Diagnostic::error(
                                "E0205",
                                "Twila can't tell what type this `none` is",
                                span,
                            )
                            .with_label("`none` of what?")
                            .with_note("give it a type, like `let email: String? = none`"),
                        );
                        Ty::Error
                    }
                },
            },
            Expr::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.infer(*x);
                    }
                }
                self.string()
            }
            Expr::Name { name, res } => self.name(name, res),
            Expr::SelfRef => match self.ctx.adt {
                Some(d) => {
                    let args = self
                        .generics_of(d)
                        .into_iter()
                        .map(|g| Ty::Param(d, g))
                        .collect();
                    Ty::Named(d, args)
                }
                None => Ty::Error,
            },
            Expr::AppRef => Ty::Error,
            Expr::Field {
                base,
                name,
                optional,
            } => self.field(*base, name, *optional),
            Expr::ImplicitMember(name) => {
                if let Some(exp) = exp {
                    self.implicit_tys.insert((file, e), exp.clone());
                }
                self.implicit_member(name, span, exp)
            }
            Expr::Call {
                callee,
                generic_args,
                args,
                trailing,
            } => self.call(e, *callee, generic_args, args, *trailing, exp),
            Expr::Index { base, index } => {
                let bt = self.infer(*base);
                let bt = self.deref(&bt);
                match self.t.shallow(&bt) {
                    Ty::Named(d, args) if d == self.std.list => {
                        let int = self.int();
                        self.check(*index, &int);
                        args[0].clone()
                    }
                    Ty::Named(d, args) if d == self.std.map => {
                        self.check(*index, &args[0]);
                        Ty::Optional(Box::new(args[1].clone()))
                    }
                    Ty::Error => Ty::Error,
                    t => {
                        self.infer(*index);
                        let what = self.describe(&t);
                        let bspan = self.span(*base);
                        self.report(
                            Diagnostic::error(
                                "E0207",
                                format!("`[ ]` works on a list or a map, not {what}"),
                                bspan,
                            )
                            .with_label(format!("this is {what}")),
                        );
                        Ty::Error
                    }
                }
            }
            // Sums of number literals where a Float is wanted are Floats:
            // `aspectRatio: 16 / 9` is 1.77…, not 1.
            Expr::Binary { op, lhs, rhs }
                if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div)
                    && is_number_literal(self.m(self.ctx.file), e)
                    && exp.is_some_and(|t| {
                        let t = self.t.shallow(t);
                        self.is(&t, self.std.float)
                            || matches!(&t, Ty::Optional(i) if self.is(i, self.std.float))
                    }) =>
            {
                let f = self.float();
                self.check(*lhs, &f);
                self.check(*rhs, &f);
                f
            }
            Expr::Binary { op, lhs, rhs } => self.binary(e, *op, *lhs, *rhs),
            Expr::Range { lhs, rhs, .. } => {
                let want = match exp.map(|t| self.t.shallow(t)) {
                    Some(Ty::Named(d, args)) if d == self.std.range => Some(args[0].clone()),
                    _ => None,
                };
                let elem = match want {
                    Some(w) => {
                        self.check(*lhs, &w);
                        self.check(*rhs, &w);
                        w
                    }
                    None => {
                        let (l, _) = self.operands(*lhs, *rhs);
                        l
                    }
                };
                Ty::Named(self.std.range, vec![elem])
            }
            Expr::Unary { op, expr } => match op {
                UnOp::Not => {
                    let b = self.bool_();
                    self.check(*expr, &b)
                }
                UnOp::Neg => {
                    let t = self.expr(*expr, exp);
                    if !self.is_number(&t) && !t.is_error() && !self.is(&t, self.std.money) {
                        let what = self.describe(&t);
                        let s = self.span(*expr);
                        self.report(
                            Diagnostic::error(
                                "E0204",
                                format!("`-` needs a number, but this is {what}"),
                                s,
                            )
                            .with_label(format!("this is {what}")),
                        );
                        return Ty::Error;
                    }
                    t
                }
            },
            Expr::Try(inner) => {
                self.pending.try_ = Some(Span::new(span.start, self.span(*inner).start));
                let t = self.expr(*inner, exp);
                // An error already reported there: it may well fail.
                if let Some(at) = self.pending.try_.take()
                    && !matches!(self.t.resolve(&t), Ty::Error)
                {
                    self.report(
                        Diagnostic::error("E0306", "`try` isn't needed: nothing here can fail", at)
                            .with_label("`try` goes before a call that can fail")
                            .with_fix(Fix::remove("remove `try`", at)),
                    );
                }
                t
            }
            Expr::Await(inner) => {
                self.pending.await_ = Some(Span::new(span.start, self.span(*inner).start));
                let t = self.expr(*inner, exp);
                if let Some(at) = self.pending.await_.take()
                    && !matches!(self.t.resolve(&t), Ty::Error)
                {
                    self.report(
                        Diagnostic::error(
                            "E0306",
                            "`await` isn't needed: this doesn't take time",
                            at,
                        )
                        .with_label("`await` goes before a call to an `async` function")
                        .with_fix(Fix::remove("remove `await`", at)),
                    );
                }
                t
            }
            Expr::Catch {
                expr,
                binding,
                handler,
            } => {
                self.pending.catch = true;
                self.caught = None;
                // `try load() catch { ... }`: the `try` would pass the
                // failure on before the `catch` could see it.
                let mut call = *expr;
                if let Expr::Await(inner) = m.expr(call) {
                    call = *inner;
                }
                if let Expr::Try(inner) = m.expr(call) {
                    let at = Span::new(self.span(call).start, self.span(*inner).start);
                    self.report(
                        Diagnostic::error(
                            "E0306",
                            "`try` isn't needed: `catch` handles the failure",
                            at,
                        )
                        .with_label("`try` passes a failure on, `catch` deals with it here")
                        .with_fix(Fix::remove("remove `try`", at)),
                    );
                }
                let t = self.expr(*expr, exp);
                let pending = std::mem::take(&mut self.pending);
                let err = self.caught.take();
                if (pending.catch || err.is_none()) && !matches!(self.t.resolve(&t), Ty::Error) {
                    // In code that didn't parse, the call can end past the `catch`.
                    let at = Span::new(self.span(*expr).end.min(span.end), span.end);
                    self.report(
                        Diagnostic::error(
                            "E0306",
                            "`catch` isn't needed: nothing here can fail",
                            at,
                        )
                        .with_label("`catch` handles a call that can fail"),
                    );
                }
                if let Some(b) = binding {
                    self.locals.insert((file, *b), err.unwrap_or(Ty::Error));
                }
                // The handler gives a fallback value, or leaves. Where an
                // optional goes, `none` is one: `let n: Int? =
                // Int.parse(text) catch { none }`.
                let mut want = self.t.resolve(&t);
                if let Some(x) = exp.map(|x| self.t.resolve(x))
                    && let Ty::Optional(inner) = &x
                    && x != want
                    && !want.is_error()
                    && self.t.try_unify(&want, inner)
                {
                    want = x;
                }
                let last = match m.expr(*handler) {
                    Expr::Block(stmts) => stmts.last().copied(),
                    _ => None,
                };
                let outer = std::mem::replace(&mut self.catch_end, last);
                self.check(*handler, &want);
                self.catch_end = outer;
                want
            }
            Expr::Closure { params, body, .. } => self.closure(e, params, *body, exp),
            Expr::Block(stmts) => self.block(e, stmts, exp),
            Expr::If { cond, then, else_ } => self.if_(cond, *then, *else_, exp, span),
            Expr::Match { scrutinee, arms } => self.match_(e, *scrutinee, arms, exp),
            Expr::List(items) => {
                let elem = match exp.map(|t| self.deref(t)) {
                    Some(Ty::Named(d, args)) if d == self.std.list || d == self.std.set => {
                        Some(args[0].clone())
                    }
                    _ => None,
                };
                let set = exp.is_some_and(|t| self.is(&self.deref(t), self.std.set));
                let holder = if set { self.std.set } else { self.std.list };
                let wrap = |elem: Ty| Ty::Named(holder, vec![elem]);
                match elem {
                    Some(t) => {
                        for i in items {
                            self.check(*i, &t);
                        }
                        wrap(t)
                    }
                    None if items.is_empty() => {
                        self.report(
                            Diagnostic::error(
                                "E0205",
                                "Twila can't tell what this empty list will hold",
                                span,
                            )
                            .with_label("a list of what?")
                            .with_note("give it a type, like `let names: List<String> = []`"),
                        );
                        Ty::Error
                    }
                    None => {
                        let first = self.infer(items[0]);
                        for i in &items[1..] {
                            self.check(*i, &first);
                        }
                        wrap(self.t.resolve(&first))
                    }
                }
            }
            Expr::Map(entries) => {
                let kv = match exp.map(|t| self.deref(t)) {
                    Some(Ty::Named(d, args)) if d == self.std.map => {
                        Some((args[0].clone(), args[1].clone()))
                    }
                    _ => None,
                };
                let (k, v) = match kv {
                    Some(kv) => kv,
                    None if entries.is_empty() => {
                        self.report(
                            Diagnostic::error(
                                "E0205",
                                "Twila can't tell what this empty map will hold",
                                span,
                            )
                            .with_label("a map of what?")
                            .with_note("give it a type, like `let prices: Map<String, Int> = [:]`"),
                        );
                        return Ty::Error;
                    }
                    None => {
                        let k = self.infer(entries[0].0);
                        let v = self.infer(entries[0].1);
                        (k, v)
                    }
                };
                for (key, value) in entries {
                    self.check(*key, &k);
                    self.check(*value, &v);
                }
                Ty::Named(self.std.map, vec![self.t.resolve(&k), self.t.resolve(&v)])
            }
            Expr::Point(x, y) => {
                let f = self.float();
                self.check(*x, &f);
                self.check(*y, &f);
                self.named(self.std.point)
            }
            Expr::Binding(place) => self.binding(*place),
            Expr::Background(body) => self.background(e, *body, exp),
            Expr::Fail(args) => {
                let s = self.string();
                if let Some(a) = args.first() {
                    self.check(a.value, &s);
                }
                Ty::Never
            }
            Expr::Let { local, ty, value } => {
                let declared = ty.map(|t| self.lower(file, t));
                let t = match (declared, value) {
                    (Some(t), Some(v)) => {
                        self.check(*v, &t);
                        t
                    }
                    (Some(t), None) => t,
                    (None, Some(v)) => {
                        let t = self.infer(*v);
                        self.t.resolve(&t)
                    }
                    (None, None) => Ty::Error,
                };
                self.locals.insert((file, *local), t);
                Ty::Unit
            }
            Expr::Assign { op, target, value } => {
                self.assign(e, *op, *target, *value);
                Ty::Unit
            }
            Expr::For {
                local,
                second: Some(second),
                iter,
                body,
            } => {
                let it = self.infer(*iter);
                let it = self.deref(&it);
                let (first, other) = match self.t.shallow(&it) {
                    Ty::Named(d, args) if d == self.std.list => (self.int(), args[0].clone()),
                    Ty::Named(d, args) if d == self.std.map => (args[0].clone(), args[1].clone()),
                    Ty::Error => (Ty::Error, Ty::Error),
                    t => {
                        let what = self.describe(&t);
                        let s = self.span(*iter);
                        let ones = if self.enum_of(&t).is_none()
                            && matches!(t, Ty::Named(d, _) if d == self.std.set || d == self.std.range)
                        {
                            " (a set or a range gives one thing each time: `for x in ...`)"
                        } else {
                            ""
                        };
                        self.report(
                            Diagnostic::error(
                                "E0201",
                                format!("a `for` with two names goes through a list or a map, not {what}"),
                                s,
                            )
                            .with_label(format!("this is {what}"))
                            .with_note(format!("a list gives each place and item: `for i, item in items`; a map each key and value: `for key, value in prices`{ones}")),
                        );
                        (Ty::Error, Ty::Error)
                    }
                };
                self.locals.insert((file, *local), first);
                self.locals.insert((file, *second), other);
                let want = if self.ctx.body.kind == BodyKind::View {
                    self.view()
                } else {
                    Ty::Unit
                };
                self.expr(*body, Some(&want));
                Ty::Unit
            }
            Expr::For {
                local, iter, body, ..
            } => {
                let it = self.infer(*iter);
                let it = self.deref(&it);
                let elem = match self.t.shallow(&it) {
                    Ty::Named(d, args)
                        if d == self.std.list || d == self.std.set || d == self.std.range =>
                    {
                        args[0].clone()
                    }
                    Ty::Named(d, args) if d == self.std.map => args[0].clone(),
                    Ty::Error => Ty::Error,
                    t => {
                        let what = self.describe(&t);
                        let s = self.span(*iter);
                        self.report(
                            Diagnostic::error(
                                "E0201",
                                format!("`for` goes through a list or a range, not {what}"),
                                s,
                            )
                            .with_label(format!("this is {what}")),
                        );
                        Ty::Error
                    }
                };
                self.locals.insert((file, *local), elem);
                let want = if self.ctx.body.kind == BodyKind::View {
                    self.view()
                } else {
                    Ty::Unit
                };
                self.expr(*body, Some(&want));
                Ty::Unit
            }
            Expr::While { cond, body } => {
                let b = self.bool_();
                self.check(*cond, &b);
                self.expr(*body, Some(&Ty::Unit));
                Ty::Unit
            }
            Expr::Break | Expr::Continue => Ty::Never,
            Expr::Throw(value) => {
                match self.ctx.body.err.clone() {
                    Some(err) => {
                        self.check(*value, &err);
                    }
                    None => {
                        // `throw .offline` has no type to say here: E0303
                        // is the error, not "can't tell what `.offline` is".
                        self.quiet += 1;
                        let t = self.infer(*value);
                        self.quiet -= 1;
                        let body = self.ctx.body.clone();
                        self.throw_cant_fail(span, &t, &body);
                    }
                }
                Ty::Never
            }
            Expr::Return(value) => {
                let ret = self.ctx.body.ret.clone();
                match value {
                    Some(v) if ret == Ty::Unit => {
                        self.infer(*v);
                        let what = self.ctx.body.what.clone();
                        let vs = self.span(*v);
                        self.report(
                            Diagnostic::error(
                                "E0201",
                                format!(
                                    "{what} doesn't give a result, so `return` can't have a value"
                                ),
                                vs,
                            )
                            .with_label("this value has nowhere to go")
                            .with_fix(Fix::remove(
                                "return without a value",
                                Span::new(span.start + 6, vs.end),
                            )),
                        );
                    }
                    Some(v) => {
                        self.check(*v, &ret);
                    }
                    None if ret != Ty::Unit && !ret.is_error() => {
                        let what = self.ctx.body.what.clone();
                        let want = self.describe(&ret);
                        self.report(
                            Diagnostic::error(
                                "E0212",
                                format!("{what} gives {want}, so `return` needs one"),
                                span,
                            )
                            .with_label("return what?"),
                        );
                    }
                    None => {}
                }
                Ty::Never
            }
            Expr::Go(r, how) => {
                // `await go Pick()` waits for what the screen hands back.
                let saved = std::mem::take(&mut self.pending);
                let waits = saved.await_;
                self.screen_ref(r);
                // A `try` or `catch` before `go` is still unclaimed.
                self.pending.try_ = saved.try_;
                self.pending.catch = saved.catch;
                if let Some(how) = how {
                    match self.std.types.get("Presentation").copied() {
                        Some(p) => {
                            let t = self.named(p);
                            self.check(*how, &t);
                        }
                        None => {
                            self.infer(*how);
                        }
                    }
                }
                match (waits, self.screen_returns(r)) {
                    (Some(_), Some(t)) => Ty::Optional(Box::new(t)),
                    (Some(at), None) => {
                        let name = &r.name.text;
                        self.report(
                            Diagnostic::error(
                                "E0306",
                                "`await` isn't needed: this screen doesn't hand anything back",
                                at,
                            )
                            // No fix-it: `let p = go X()` wouldn't parse either.
                            .with_label(format!(
                                "to wait for a value, give it one: `screen {name} returns T` and close it with `back with value`"
                            )),
                        );
                        Ty::Unit
                    }
                    _ => Ty::Unit,
                }
            }
            Expr::BackWith(v) => {
                let want = self.ctx.ui.and_then(|d| match &self.item(d).kind {
                    ItemKind::Ui(u) if u.kind == UiKind::Screen => Some((d, u.returns)),
                    _ => None,
                });
                match want {
                    Some((d, Some(t))) => {
                        let t = self.lower(d.file, t);
                        self.check(*v, &t);
                    }
                    other => {
                        self.infer(*v);
                        let what = match other {
                            Some((d, None)) => {
                                format!("`{}` doesn't say what it returns", self.def_name(d))
                            }
                            _ => "only a screen can hand a value back".to_string(),
                        };
                        let label = match other {
                            Some((d, None)) => format!(
                                "say what it hands back: `screen {} returns T`",
                                self.def_name(d)
                            ),
                            _ => "use `back` here, or move this into the screen".to_string(),
                        };
                        self.report(
                            Diagnostic::error(
                                "E0307",
                                format!("`back with` hands a value back, but {what}"),
                                span,
                            )
                            .with_label(label),
                        );
                    }
                }
                Ty::Unit
            }
            Expr::Replace(r) => {
                self.screen_ref(r);
                Ty::Unit
            }
            Expr::Back(_) => Ty::Unit,
            Expr::Draw(x) => {
                self.infer(*x);
                Ty::Unit
            }
        }
    }

    fn name(&mut self, name: &Name, res: &Res) -> Ty {
        let file = self.ctx.file;
        match res {
            Res::Local(l) => match self.locals.get(&(file, *l)) {
                Some(t) => t.clone(),
                None => {
                    let v = self.t.fresh();
                    self.locals.insert((file, *l), v.clone());
                    v
                }
            },
            Res::Item(f, i) => {
                let d = Def { file: *f, item: *i };
                match &self.item(d).kind {
                    ItemKind::Const { .. } => self.const_ty(d),
                    ItemKind::Fn(func) => {
                        let s = self.sig(d.file, func, format!("`{}`", name.text), &HashMap::new());
                        Self::fn_ty(&s)
                    }
                    ItemKind::Extern(_) => Ty::Module(d),
                    _ => Ty::TypeValue(d),
                }
            }
            Res::UiMember(f, i, r) => {
                let d = Def { file: *f, item: *i };
                match r {
                    MemberRef::Param(k) => self.ui_param_ty(d, *k),
                    MemberRef::Member(k) => self.member_ty(d, *k),
                }
            }
            Res::AdtMember(f, i, n) => {
                let d = Def { file: *f, item: *i };
                let args: Vec<Ty> = self
                    .generics_of(d)
                    .into_iter()
                    .map(|g| Ty::Param(d, g))
                    .collect();
                match self.member_of(d, &args, n, false) {
                    Some(Member::Field { ty, .. }) => ty,
                    Some(Member::Method(s)) => Self::fn_ty(&s),
                    _ => Ty::Error,
                }
            }
            Res::Module(m) => match self.std.modules.get(*m) {
                Some(d) => Ty::Module(*d),
                None => Ty::Error,
            },
            Res::Builtin(b) => {
                if b.name == "input" {
                    return self.named(self.std.input);
                }
                if let Some(s) = self.builtin_fn(b.name) {
                    return Self::fn_ty(&s);
                }
                match self.std.types.get(b.name) {
                    Some(d) => Ty::TypeValue(*d),
                    None => Ty::Error,
                }
            }
            Res::Generic(_) | Res::Error => Ty::Error,
        }
    }

    /// A built-in callable by name: a view, a global function, or a function
    /// a module brings in by name (`GHS`).
    fn builtin_fn(&mut self, name: &str) -> Option<Sig> {
        if let Some(s) = self.std_fn("views", name) {
            return Some(s);
        }
        if let Some(s) = self.std_fn("global", name) {
            return Some(s);
        }
        for m in twila_hir::prelude::STD {
            if m.types.iter().any(|t| t.name == name)
                && let Some(s) = self.std_fn(m.name, name)
            {
                return Some(s);
            }
        }
        None
    }

    /// The app's `fn` called `name`: the app, and which member it is.
    fn app_fn(&self, name: &str) -> Option<(Def, usize)> {
        let app = self.app()?;
        let ItemKind::Ui(u) = &self.item(app).kind else {
            return None;
        };
        let k = u
            .members
            .iter()
            .position(|m| matches!(&m.kind, MemberKind::Fn(f) if f.name.text == name))?;
        Some((app, k))
    }

    fn field(&mut self, base: ExprId, name: &Name, optional: bool) -> Ty {
        let m = self.m(self.ctx.file);
        if matches!(m.expr(base), Expr::AppRef) {
            self.expr_tys.insert((self.ctx.file, base), Ty::Error);
            let Some(app) = self.app() else {
                return Ty::Error;
            };
            let ItemKind::Ui(u) = &self.item(app).kind else {
                return Ty::Error;
            };
            return match u
                .members
                .iter()
                .position(|m| m.kind.name().is_some_and(|n| n.text == name.text))
            {
                Some(i) => self.member_ty(app, i as u32),
                None => Ty::Error, // reported by name resolution
            };
        }
        let bt = self.infer_base(base);
        let bt = self.t.shallow(&self.deref(&bt));
        let (target, wrap) = match (&bt, optional) {
            (Ty::Optional(inner), true) => ((**inner).clone(), true),
            (Ty::Optional(_), false) => {
                if self.member(&bt, &name.text, false).is_none() {
                    let what = self.snippet(self.span(base)).to_string();
                    let dot = Span::new(name.span.start - 1, name.span.start);
                    self.report(
                        Diagnostic::error(
                            "E0206",
                            format!("`{what}` might be `none`"),
                            self.span(base),
                        )
                        .with_label(format!("check it before using `.{}`", name.text))
                        .with_note("`?.` gives `none` if it's `none`; `if let` checks it first")
                        .with_fix(replace(
                            "use `?.`",
                            dot,
                            "?.",
                            Confidence::Medium,
                        )),
                    );
                    return Ty::Error;
                }
                (bt.clone(), false)
            }
            _ => (bt.clone(), false),
        };
        let out = match self.member(&target, &name.text, false) {
            Some(Member::Field { ty, .. }) => ty,
            Some(Member::Method(s)) => Self::fn_ty(&s),
            Some(Member::Case(d, i)) => {
                let fields = self.case_fields(d, i, &[]);
                let enum_ty = Ty::Named(
                    d,
                    self.generics_of(d).iter().map(|_| self.t.fresh()).collect(),
                );
                if fields.is_empty() {
                    enum_ty
                } else {
                    Ty::fun(
                        fields.into_iter().map(|f| f.ty).collect(),
                        enum_ty,
                        None,
                        false,
                    )
                }
            }
            None => {
                self.unknown_member(&target, name);
                return Ty::Error;
            }
        };
        if wrap && !matches!(out, Ty::Optional(_)) {
            Ty::Optional(Box::new(out))
        } else {
            out
        }
    }

    /// `d` is `extern module env` (twila.toml's `[env]`).
    fn is_env(&self, d: Def) -> bool {
        d.file == self.std.file && self.def_name(d) == "env"
    }

    /// `Auth.signIn(...)` and the rest, or a test's `willSignIn(...)`: the
    /// first argument names a sign-in provider (ADR-033).
    fn names_provider(&self, base: &Ty, method: &str) -> bool {
        match self.t.shallow(base) {
            Ty::TypeValue(d) => d.file == self.std.file && self.def_name(d) == "Auth",
            Ty::Named(d, _) => {
                method == "willSignIn" && d.file == self.std.file && self.def_name(d) == "TestApp"
            }
            _ => false,
        }
    }

    /// E0221: a provider, written as text, that twila.toml has no
    /// `[auth.<name>]` for.
    fn auth_provider(&mut self, args: &[Arg]) {
        let Some(arg) = args
            .iter()
            .find(|a| a.name.as_ref().is_none_or(|n| n.text == "provider"))
        else {
            return;
        };
        let m = self.m(self.ctx.file);
        let Expr::Str(parts) = m.expr(arg.value) else {
            return;
        };
        let mut written = String::new();
        for p in parts {
            match p {
                StrPart::Text(t) => written.push_str(t),
                StrPart::Expr(_) => return,
            }
        }
        if self.auth.contains(&written) {
            return;
        }
        let span = self.span(arg.value);
        let mut d = Diagnostic::error(
            "E0221",
            format!("twila.toml has no sign-in provider `{written}`"),
            span,
        );
        let names = self.auth.clone();
        if let Some(s) = closest(&written, names.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `{s}`?"))
                .with_fix(replace(
                    format!("use \"{s}\""),
                    span,
                    format!("\"{s}\""),
                    Confidence::Medium,
                ));
        } else {
            d = d.with_label("no `[auth.<name>]` table gives this");
            if !names.is_empty() {
                let list: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
                d = d.with_note(format!("twila.toml has {}", list.join(", ")));
            }
        }
        let help = match written.as_str() {
            "google" => "add `[auth.google]` to twila.toml with `client = \"<id>.apps.googleusercontent.com\"`".to_string(),
            "apple" => "add `[auth.apple]` to twila.toml (on an iPhone it needs nothing more)".to_string(),
            _ => format!(
                "add `[auth.{written}]` to twila.toml with its `issuer` and `client`"
            ),
        };
        self.report(d.with_note(help));
    }

    /// E0220: `env.<name>` that twila.toml's `[env]` tables don't give.
    fn unknown_env(&mut self, name: &Name) {
        let keys: Vec<String> = self
            .env
            .as_ref()
            .map(|e| e.keys().cloned().collect())
            .unwrap_or_default();
        let mut d = Diagnostic::error(
            "E0220",
            format!("twila.toml has no `{}` in `[env]`", name.text),
            name.span,
        );
        if let Some(s) = closest(&name.text, keys.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `{s}`?"))
                .with_fix(replace(
                    format!("use `env.{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else {
            d = d.with_label("no environment gives this a value");
            if !keys.is_empty() && keys.len() <= 8 {
                let list: Vec<String> = keys.iter().map(|n| format!("`{n}`")).collect();
                d = d.with_note(format!("`[env]` has {}", list.join(", ")));
            }
        }
        let help = if self.env.is_none() {
            format!(
                "add a twila.toml beside the app with `[env]` and a line `{} = \"...\"`",
                name.text
            )
        } else {
            format!(
                "add `{} = \"...\"` under `[env]` in twila.toml, or under `[env.dev]`, `[env.staging]` and `[env.production]`",
                name.text
            )
        };
        self.report(d.with_note(help));
    }

    /// E0203: `Text("Hi").font(.title)`. A view takes its options as
    /// arguments; where the modifier names one, the fix moves it there.
    fn view_modifier(&mut self, base: ExprId, name: &Name, args: &[Arg]) {
        let file = self.ctx.file;
        for a in args {
            // `.font(.title)`: with nothing to say what `.title` is, it
            // would be a second error for the same mistake.
            if !matches!(self.m(file).expr(a.value), Expr::ImplicitMember(_)) {
                self.infer(a.value);
            }
        }
        let view = match self.m(file).expr(base) {
            Expr::Call { callee, .. } => match self.m(file).expr(*callee) {
                Expr::Name { name, .. } => name.text.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        let shown = if view.is_empty() {
            "a view".to_string()
        } else {
            format!("`{view}`")
        };
        let arg = match idioms::argument(&view, &name.text) {
            Some((ArgTo::Named(n), _)) => Some(n.to_string()),
            _ if self.view_takes(&view, &name.text) => Some(name.text.clone()),
            _ => None,
        };
        let mut d = Diagnostic::error(
            "E0203",
            format!("{shown} has no `.{}()`", name.text),
            name.span,
        )
        .with_note(format!(
            "a view's options go inside its `( )`, not after it: `{}(\"Hi\", style: .title)`",
            if view.is_empty() { "Text" } else { &view }
        ));
        let bspan = self.span(base);
        let text = &self.p.files[file.index()].text;
        let base_text = &text[bspan.start as usize..bspan.end as usize];
        let call_end = args
            .last()
            .map(|a| self.span(a.value).end)
            .and_then(|end| text[end as usize..].find(')').map(|at| end + at as u32 + 1));
        match (&arg, args) {
            (Some(n), [a]) if a.name.is_none() && base_text.ends_with(')') => {
                d = d.with_label(format!("give `{view}` `{n}:` instead"));
                if let Some(end) = call_end {
                    let value = self.snippet(self.span(a.value)).to_string();
                    let close = bspan.end - 1;
                    let empty = base_text.ends_with("()");
                    d = d.with_fix(Fix {
                        title: format!("pass it as `{n}:`"),
                        confidence: Confidence::Medium,
                        edits: vec![
                            Edit {
                                span: Span::at(close),
                                insert: if empty {
                                    format!("{n}: {value}")
                                } else {
                                    format!(", {n}: {value}")
                                },
                            },
                            Edit {
                                span: Span::new(bspan.end, end),
                                insert: String::new(),
                            },
                        ],
                    });
                }
            }
            (Some(n), _) => {
                d = d.with_label(format!("give `{view}` `{n}:` instead"));
            }
            _ => d = d.with_label("Twila has no view modifiers"),
        }
        self.report(d);
    }

    /// Whether every view takes an argument called `arg` (`padding:`,
    /// `background:`, ...).
    fn view_takes(&mut self, _view: &str, arg: &str) -> bool {
        matches!(
            self.member_of(self.std.view_args, &[], arg, false),
            Some(Member::Field { .. })
        )
    }

    fn unknown_member(&mut self, t: &Ty, name: &Name) {
        let t = self.t.shallow(t);
        if t.is_error() {
            return;
        }
        if let Ty::Module(m) = &t
            && self.is_env(*m)
        {
            self.unknown_env(name);
            return;
        }
        if let Ty::Var(_) = t {
            self.report(
                Diagnostic::error("E0205", format!("Twila can't tell what this is, so it can't find `.{}`", name.text), name.span)
                    .with_label("the type isn't known yet here")
                    .with_note("give the value a type where it's declared, like `{ (todo: Todo) in ... }` or `let x: Todo = ...`"),
            );
            return;
        }
        let names = self.member_names(&t);
        let what = match &t {
            Ty::TypeValue(d) => format!("`{}`", self.def_name(*d)),
            Ty::Module(d) => format!("the module `{}`", self.def_name(*d)),
            _ => self.describe(&t),
        };
        // `screen Photos` hides the phone's `Photos`: say so, rather than
        // "`Photos` has no `pick`" with a note that it has `pick`.
        if let Ty::TypeValue(def) = &t
            && matches!(self.item(*def).kind, ItemKind::Ui(_) | ItemKind::Adt(_))
        {
            let own = self.def_name(*def);
            if self.module_fns(&own.to_lowercase()).contains(&name.text) {
                let kind = self.item(*def).kind.describe();
                let kind = kind
                    .strip_prefix("an ")
                    .or(kind.strip_prefix("a "))
                    .unwrap_or(kind);
                self.report(
                    Diagnostic::error(
                        "E0203",
                        format!("`{own}` here is your own {kind}, not the built-in `{own}`"),
                        name.span,
                    )
                    .with_label(format!("your {kind} `{own}` hides the built-in one"))
                    .with_note(format!(
                        "rename yours, like `{own}Screen` or `My{own}`, and `{own}.{}` is the built-in one again",
                        name.text
                    )),
                );
                return;
            }
        }
        let mut d = Diagnostic::error("E0203", format!("{what} has no `{}`", name.text), name.span);
        let on = match &t {
            Ty::Named(d, _) if *d == self.std.list || *d == self.std.set => Some(On::List),
            Ty::Named(d, _) if *d == self.std.string => Some(On::Text),
            Ty::Named(d, _) if *d == self.std.int || *d == self.std.float => Some(On::Number),
            Ty::Named(d, _) if *d == self.std.map => Some(On::Map),
            Ty::Named(d, _) if d.file == self.std.file && self.def_name(*d) == "TestApp" => {
                Some(On::App)
            }
            _ => None,
        };
        if let Some(i) = on.and_then(|on| idioms::member(on, &name.text)) {
            d = d.with_note(i.note);
            if i.rename {
                d = d.with_label(format!("Twila calls it `{}`", i.twila));
                // `items.length()` is `items.count`: a field takes no `( )`.
                let field = i.twila == "count";
                let text = &self.p.files[self.ctx.file.index()].text;
                let span = if field && text[name.span.end as usize..].starts_with("()") {
                    Span::new(name.span.start, name.span.end + 2)
                } else {
                    name.span
                };
                d = d.with_fix(replace(
                    format!("use `{}`", i.twila),
                    span,
                    i.twila,
                    Confidence::Medium,
                ));
            } else {
                d = d.with_label("not a field or method of it");
            }
            self.report(d);
            return;
        }
        if let Some(s) = closest(&name.text, names.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `{s}`?"))
                .with_fix(replace(
                    format!("use `{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else {
            d = d.with_label("not a field or method of it");
            if !names.is_empty() && names.len() <= 8 {
                let list: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
                d = d.with_note(format!("it has {}", list.join(", ")));
            }
        }
        self.report(d);
    }

    fn implicit_member(&mut self, name: &Name, span: Span, exp: Option<&Ty>) -> Ty {
        let Some(exp) = exp else {
            self.report(
                Diagnostic::error(
                    "E0205",
                    format!("Twila can't tell what `.{}` belongs to", name.text),
                    span,
                )
                .with_label("a case of which enum?")
                .with_note(format!(
                    "write the type in front, like `Status.{}`",
                    name.text
                )),
            );
            return Ty::Error;
        };
        let exp = self.t.shallow(exp);
        let target = match &exp {
            Ty::Optional(inner) => self.t.shallow(inner),
            t => t.clone(),
        };
        // A key path: `cart.sum(.price)` reads `price` of each item.
        if let Ty::Fn(f) = &target
            && f.params.len() == 1
        {
            let item = f.params[0].clone();
            return match self.member(&item, &name.text, false) {
                Some(Member::Field { ty, .. }) => {
                    self.t.unify(&f.ret, &ty);
                    target
                }
                _ => {
                    self.unknown_member(&item, name);
                    Ty::Error
                }
            };
        }
        if self.is_number(&target) && self.theme_number(&name.text).is_some() {
            return target;
        }
        match &target {
            Ty::Error => Ty::Error,
            Ty::Named(d, _) if self.std.open.contains(d) => target,
            Ty::Named(d, args) => {
                let (d, args) = (*d, args.clone());
                let cases: Vec<String> = match &self.item(d).kind {
                    ItemKind::Adt(a) if a.kind == AdtKind::Enum => {
                        a.cases.iter().map(|c| c.name.text.clone()).collect()
                    }
                    _ => {
                        let what = self.describe(&target);
                        self.report(
                            Diagnostic::error(
                                "E0210",
                                format!("`.{}` is a case, but this needs {what}", name.text),
                                span,
                            )
                            .with_label("only an enum has cases"),
                        );
                        return Ty::Error;
                    }
                };
                match cases.iter().position(|c| *c == name.text) {
                    Some(i) => {
                        let fields = self.case_fields(d, i, &args);
                        if !fields.is_empty() {
                            let list: Vec<String> =
                                fields.iter().map(|f| format!("{}: ...", f.name)).collect();
                            self.report(
                                Diagnostic::error(
                                    "E0202",
                                    format!("`.{}` needs {}", name.text, list.join(", ")),
                                    span,
                                )
                                .with_label("this case carries a value"),
                            );
                        }
                        target
                    }
                    None => {
                        self.unknown_case(d, name);
                        Ty::Error
                    }
                }
            }
            _ => {
                let what = self.describe(&target);
                self.report(
                    Diagnostic::error(
                        "E0210",
                        format!("`.{}` is a case, but this needs {what}", name.text),
                        span,
                    )
                    .with_label("only an enum has cases"),
                );
                Ty::Error
            }
        }
    }

    /// A `space` or `radius` token of the theme: `padding: .gutter`.
    pub(crate) fn theme_number(&self, name: &str) -> Option<f64> {
        theme_number(self.p, self.std.file, name)
    }

    fn unknown_case(&mut self, d: Def, name: &Name) {
        let ItemKind::Adt(a) = &self.item(d).kind else {
            return;
        };
        let cases: Vec<&str> = a.cases.iter().map(|c| c.name.text.as_str()).collect();
        let enum_name = self.def_name(d);
        let mut diag = Diagnostic::error(
            "E0210",
            format!("`{enum_name}` has no case `.{}`", name.text),
            name.span,
        );
        if let Some(s) = closest(&name.text, cases.iter().copied()) {
            diag = diag
                .with_label(format!("did you mean `.{s}`?"))
                .with_fix(replace(
                    format!("use `.{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else {
            diag = diag.with_label("not one of its cases");
        }
        let list: Vec<String> = cases.iter().map(|c| format!("`.{c}`")).collect();
        self.report(diag.with_note(format!("the cases are {}", list.join(", "))));
    }

    fn binding(&mut self, place: ExprId) -> Ty {
        let t = self.infer(place);
        // `$todo` where `todo` already is a binding.
        if let Ty::Named(d, _) = self.t.shallow(&t)
            && d == self.std.binding
        {
            return t;
        }
        if let Err(why) = self.writable(place) {
            let span = self.span(place);
            let what = self.snippet(span).to_string();
            self.report(
                Diagnostic::error(
                    "E0402",
                    format!("`${what}` needs something that can change"),
                    span,
                )
                .with_label(why)
                .with_note(
                    "a binding writes back to `state`, a `bind` parameter, or a field of one",
                ),
            );
            return Ty::Error;
        }
        self.binding_of(self.t.resolve(&t))
    }

    // -------------------------------------------------------------- coercion

    /// Does `found` fit `exp`? Reports the mismatch if not.
    fn coerce(&mut self, e: ExprId, found: &Ty, exp: &Ty, why: Option<&str>) -> bool {
        let f = self.t.shallow(found);
        let x = self.t.shallow(exp);
        if f.is_error() || x.is_error() || f == Ty::Never {
            return true;
        }
        if self.t.try_unify(&f, &x) {
            return true;
        }
        if let Ty::Optional(inner) = &x
            && self.t.try_unify(&f, inner)
        {
            return true;
        }
        // Reading a binding gives its value.
        if let Ty::Named(d, args) = &f
            && *d == self.std.binding
            && self.t.try_unify(&args[0], &x)
        {
            return true;
        }
        // A view block may end with any statement.
        if x == Ty::Unit {
            return true;
        }
        self.mismatch(e, &f, &x, why);
        false
    }

    fn mismatch(&mut self, e: ExprId, found: &Ty, exp: &Ty, why: Option<&str>) {
        let span = self.span(e);
        let text = self.snippet(span).to_string();
        // E0206: an optional where a value is needed.
        if let Ty::Optional(inner) = found
            && self.t.try_unify(inner, exp)
        {
            let fallback = if self.is(exp, self.std.string) {
                Some("\"\"")
            } else if self.is(exp, self.std.int) {
                Some("0")
            } else if self.is(exp, self.std.float) {
                Some("0.0")
            } else if self.is(exp, self.std.bool_) {
                Some("false")
            } else {
                None
            };
            let mut d = Diagnostic::error(
                "E0206",
                format!("`{text}` might be `none`, but a value is needed here"),
                span,
            )
            .with_label(format!("this is {}", self.describe(found)))
            .with_note("`??` gives a fallback; `if let` checks it first");
            if let Some(f) = fallback {
                d = d.with_fix(
                    Fix::insert(
                        format!("use `?? {f}` as a fallback"),
                        span.end,
                        format!(" ?? {f}"),
                    )
                    .medium(),
                );
            }
            self.report(d);
            return;
        }
        // E0401: a value where a binding is needed.
        if let Ty::Named(d, args) = exp
            && *d == self.std.binding
            && self.t.try_unify(found, &args[0])
        {
            let mut diag = Diagnostic::error(
                "E0401",
                format!("this needs a binding, so it can change `{text}`"),
                span,
            )
            .with_label(format!("write `${text}` to pass a binding"));
            if self.writable(e).is_ok() {
                diag = diag.with_fix(Fix::insert(format!("use `${text}`"), span.start, "$"));
            } else {
                diag = diag
                    .with_note("a binding needs `state`, a `bind` parameter, or a field of one");
            }
            self.report(diag);
            return;
        }
        let (want, got) = if self.is_number(exp) && self.is_number(found) {
            let (w, g) = (self.show(exp), self.show(found));
            (
                format!("{} `{w}`", article(&w)),
                format!("{} `{g}`", article(&g)),
            )
        } else {
            (self.describe(exp), self.describe(found))
        };
        // Two types of one name, from different files.
        let twins = match (exp, found) {
            (Ty::Named(a, _), Ty::Named(b, _))
                if a != b && self.def_name(*a) == self.def_name(*b) =>
            {
                Some((*a, *b))
            }
            _ => None,
        };
        let message = match why {
            Some(w) => format!("{w} {want}, but this is {got}"),
            None => format!("this should be {want}, but it's {got}"),
        };
        let mut d = Diagnostic::error("E0201", message, span).with_label(format!("this is {got}"));
        // `await save() catch e { toast(e.message) }`.
        if self.catch_end == Some(e) && *found == Ty::Unit {
            d = d.with_note(
                "a `catch` block ends with a value to use instead, or leaves with `return`",
            );
            if self.ctx.body.ret == Ty::Unit {
                let text = &self.p.files[self.ctx.file.index()].text;
                let line = text[..span.start as usize].rfind('\n').map_or(0, |i| i + 1);
                let before = &text[line..span.start as usize];
                if before.trim().is_empty() {
                    d = d.with_fix(
                        Fix::insert("then `return`", span.end, format!("\n{before}return"))
                            .medium(),
                    );
                }
            }
        }
        if let Some((a, b)) = twins {
            let place = |d: Def| {
                if d.file == self.std.file {
                    "Twila's own".to_string()
                } else {
                    format!(
                        "the one in `{}`",
                        self.p.files[d.file.index()].path.display()
                    )
                }
            };
            d = d.with_note(format!(
                "two types are called `{}`: this needs {}, and the value is {}. Rename yours, or `use` the same one in both places",
                self.def_name(a),
                place(a),
                place(b),
            ));
        }
        // `fn show(n: Named)`: an interface isn't what a value is, it's what
        // a type parameter must have.
        if let Ty::Named(i, _) = exp
            && matches!(self.item(*i).kind, ItemKind::Interface(_))
            && i.file != self.std.file
        {
            let name = self.def_name(*i).to_string();
            d = d.with_note(format!(
                "`{name}` is an interface: to take any type that has it, write `fn f<T: {name}>(x: T)`"
            ));
        }
        if self.is(exp, self.std.string) && !matches!(found, Ty::Fn(_) | Ty::Unit) {
            d = d.with_fix(replace(
                "put it in text",
                span,
                format!("\"{{{text}}}\""),
                Confidence::Medium,
            ));
        } else if self.is(exp, self.std.float) && self.is(found, self.std.int) {
            d = d.with_fix(Fix::insert(
                "convert it with `.toFloat()`",
                span.end,
                ".toFloat()",
            ));
        } else if self.is(exp, self.std.int) && self.is(found, self.std.float) {
            d = d.with_fix(Fix::insert("round it with `.round()`", span.end, ".round()").medium());
        } else if self.is_number(exp)
            && self.is(found, self.std.string)
            && let Some(n) = numeric_literal(&text)
        {
            d = d.with_fix(replace(
                format!("remove the quotes to use the number {n}"),
                span,
                n,
                Confidence::High,
            ));
        }
        self.report(d);
    }

    // -------------------------------------------------------------- operators

    /// Both sides of an arithmetic or comparison operator. A number literal
    /// takes the other side's type: `220 + time * 6` is a Float.
    fn operands(&mut self, lhs: ExprId, rhs: ExprId) -> (Ty, Ty) {
        let lit = |this: &Self, e: ExprId| is_number_literal(this.m(this.ctx.file), e);
        // `.calm` takes its enum from the other side: `mode == .calm`; so
        // do `none` (`email == none`) and an empty `[]` or `[:]`.
        let case = |this: &Self, e: ExprId| {
            matches!(
                this.m(this.ctx.file).expr(e),
                Expr::ImplicitMember(_) | Expr::Literal(Literal::None)
            ) || matches!(this.m(this.ctx.file).expr(e), Expr::List(v) if v.is_empty())
                || matches!(this.m(this.ctx.file).expr(e), Expr::Map(v) if v.is_empty())
        };
        if case(self, lhs) && !case(self, rhs) {
            let r = self.infer(rhs);
            let r = self.deref(&r);
            let l = self.expr(lhs, Some(&r));
            return (l, r);
        }
        if case(self, rhs) && !case(self, lhs) {
            let l = self.infer(lhs);
            let l = self.deref(&l);
            let r = self.expr(rhs, Some(&l));
            return (l, self.deref(&r));
        }
        if lit(self, lhs) && !lit(self, rhs) {
            let r = self.infer(rhs);
            let r = self.deref(&r);
            let l = if self.is_number(&r) {
                self.expr(lhs, Some(&r))
            } else {
                self.infer(lhs)
            };
            (l, r)
        } else {
            let l = self.infer(lhs);
            let l = self.deref(&l);
            let r = if self.is_number(&l) {
                self.expr(rhs, Some(&l))
            } else {
                self.infer(rhs)
            };
            (l, self.deref(&r))
        }
    }

    fn binary(&mut self, e: ExprId, op: BinOp, lhs: ExprId, rhs: ExprId) -> Ty {
        match op {
            BinOp::Or => {
                let b = self.bool_();
                let l = self.expr(lhs, Some(&b));
                // `name || "Guest"`: JavaScript's fallback, Twila's `??`.
                if let Ty::Optional(inner) = self.t.shallow(&self.deref(&l)) {
                    let (lspan, rspan) = (self.span(lhs), self.span(rhs));
                    let between = if lspan.end <= rspan.start {
                        self.snippet(Span::new(lspan.end, rspan.start))
                    } else {
                        ""
                    };
                    let shown = self.show(&l);
                    let mut d = Diagnostic::error(
                        "E0204",
                        "`||` needs `true` or `false` on both sides",
                        rspan,
                    )
                    .with_secondary(lspan, format!("this is an optional `{shown}`"))
                    .with_note("`??` gives the value after it when the one before is `none`: `name ?? \"Guest\"`");
                    if let Some(at) = between.find("||") {
                        let op = Span::new(lspan.end + at as u32, lspan.end + at as u32 + 2);
                        d.span = op;
                        d = d
                            .with_label("this gives a fallback in JavaScript")
                            .with_fix(Fix::replace("use `??`", op, "??"));
                    }
                    self.report(d);
                    self.check(rhs, &inner);
                    return *inner;
                }
                self.coerce(lhs, &l, &b, None);
                self.check(rhs, &b);
                b
            }
            BinOp::And => {
                let b = self.bool_();
                self.check(lhs, &b);
                self.check(rhs, &b);
                b
            }
            BinOp::Coalesce => {
                let l = self.infer(lhs);
                let l = self.t.shallow(&self.deref(&l));
                match l {
                    Ty::Optional(inner) => {
                        let r = self.expr(rhs, Some(&inner));
                        if matches!(self.t.shallow(&r), Ty::Optional(_)) {
                            self.coerce(rhs, &r, &Ty::Optional(inner.clone()), None);
                            Ty::Optional(inner)
                        } else {
                            self.coerce(rhs, &r, &inner, Some("the fallback after `??` should be"));
                            *inner
                        }
                    }
                    Ty::Error => {
                        self.infer(rhs);
                        Ty::Error
                    }
                    t => {
                        let text = self.snippet(self.span(lhs)).to_string();
                        let at = Span::new(self.span(lhs).end, self.span(rhs).end);
                        self.report(
                            Diagnostic::error(
                                "E0206",
                                format!("`{text}` can't be `none`, so `??` isn't needed"),
                                self.span(lhs),
                            )
                            .with_label(format!("this is always {}", self.describe(&t)))
                            .with_fix(Fix::remove("remove the fallback", at)),
                        );
                        self.infer(rhs);
                        t
                    }
                }
            }
            BinOp::Eq | BinOp::Ne => {
                let (l, r) = self.operands(lhs, rhs);
                let ok = self.t.try_unify(&l, &r)
                    || matches!(self.t.shallow(&l), Ty::Optional(ref i) if self.t.try_unify(i, &r))
                    || matches!(self.t.shallow(&r), Ty::Optional(ref i) if self.t.try_unify(i, &l));
                if !ok {
                    self.op_error(e, op, lhs, rhs, &l, &r);
                }
                self.bool_()
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let (l, r) = self.operands(lhs, rhs);
                let comparable = self.is_number(&l)
                    || self.is(&l, self.std.string)
                    || self.is(&l, self.std.money)
                    || ["Date", "Duration"]
                        .iter()
                        .any(|n| self.std.types.get(*n).is_some_and(|d| self.is(&l, *d)))
                    || l.is_error();
                if !comparable || !self.t.try_unify(&l, &r) {
                    self.op_error(e, op, lhs, rhs, &l, &r);
                }
                self.bool_()
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                let (l, r) = self.operands(lhs, rhs);
                match self.arith(op, &l, &r) {
                    Some(t) => t,
                    None => {
                        self.op_error(e, op, lhs, rhs, &l, &r);
                        Ty::Error
                    }
                }
            }
        }
    }

    /// The result of `l op r`, if the operator works on those types.
    fn arith(&mut self, op: BinOp, l: &Ty, r: &Ty) -> Option<Ty> {
        let (l, r) = (self.t.shallow(l), self.t.shallow(r));
        if l.is_error() || r.is_error() {
            return Some(Ty::Error);
        }
        let money = self.std.money;
        if self.is_number(&l) && self.t.try_unify(&l, &r) {
            return Some(l);
        }
        if op == BinOp::Add && self.is(&l, self.std.string) && self.is(&r, self.std.string) {
            return Some(l);
        }
        // `stories + page.items`: the two lists, one after the other.
        if op == BinOp::Add
            && self.is(&l, self.std.list)
            && self.is(&r, self.std.list)
            && self.t.try_unify(&l, &r)
        {
            return Some(l);
        }
        if self.is(&l, money) {
            if matches!(op, BinOp::Add | BinOp::Sub) && self.is(&r, money) {
                return Some(l);
            }
            if matches!(op, BinOp::Mul | BinOp::Div) && self.is_number(&r) {
                return Some(l);
            }
        }
        if op == BinOp::Mul && self.is_number(&l) && self.is(&r, money) {
            return Some(r);
        }
        // Dates and durations: `later - start`, `start + time.hours(1)`.
        let std_ty = |name: &str| self.std.types.get(name).copied();
        if let (Some(date), Some(duration)) = (std_ty("Date"), std_ty("Duration")) {
            let (ld, rd) = (self.is(&l, date), self.is(&r, date));
            let (lu, ru) = (self.is(&l, duration), self.is(&r, duration));
            match op {
                BinOp::Sub if ld && rd => return Some(self.named(duration)),
                BinOp::Add | BinOp::Sub if ld && ru => return Some(l),
                BinOp::Add if lu && rd => return Some(r),
                BinOp::Add | BinOp::Sub if lu && ru => return Some(l),
                BinOp::Mul | BinOp::Div if lu && self.is_number(&r) => return Some(l),
                BinOp::Mul if self.is_number(&l) && ru => return Some(r),
                _ => {}
            }
        }
        None
    }

    fn op_error(&mut self, _e: ExprId, op: BinOp, lhs: ExprId, rhs: ExprId, l: &Ty, r: &Ty) {
        let (l, r) = (self.t.shallow(l), self.t.shallow(r));
        if l.is_error() || r.is_error() {
            return;
        }
        let symbol = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::Coalesce => "??",
        };
        let rspan = self.span(rhs);
        let lspan = self.span(lhs);
        let lhs_text = self.snippet(lspan).to_string();
        let rhs_text = self.snippet(rspan).to_string();
        let rdesc = self.describe(&r);
        let ldesc = self.describe(&l);
        let mut d = if op == BinOp::Add && self.is_number(&l) && self.is(&r, self.std.string) {
            let mut d = Diagnostic::error(
                "E0204",
                format!("`{lhs_text}` is a number, but this adds text to it"),
                rspan,
            )
            .with_label("this is a String");
            if let Some(decl) = self.declared_at(lhs) {
                let shown = self.show(&l);
                d = d.with_secondary(
                    decl,
                    format!(
                        "`{lhs_text}` is {} {shown} (declared here)",
                        article(&shown)
                    ),
                );
            }
            d
        } else {
            let msg = match op {
                BinOp::Eq | BinOp::Ne => format!("can't compare {ldesc} with {rdesc}"),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge if self.t.try_unify(&l, &r) => {
                    format!("`{symbol}` doesn't work on {ldesc}")
                }
                _ => format!("`{symbol}` doesn't work with {ldesc} and {rdesc}"),
            };
            Diagnostic::error("E0204", msg, rspan)
                .with_label(format!("this is {rdesc}"))
                .with_secondary(lspan, format!("this is {ldesc}"))
        };
        if self.is(&l, self.std.int) && self.is(&r, self.std.float) {
            d = d.with_fix(Fix::insert(
                "convert the left side with `.toFloat()`",
                lspan.end,
                ".toFloat()",
            ));
        } else if self.is(&l, self.std.float) && self.is(&r, self.std.int) {
            d = d.with_fix(Fix::insert(
                "convert the right side with `.toFloat()`",
                rspan.end,
                ".toFloat()",
            ));
        } else if op == BinOp::Add
            && self.is(&l, self.std.string)
            && !self.is(&r, self.std.string)
            && lhs_text.starts_with('"')
            && !lhs_text.starts_with("\"\"\"")
            && !rhs_text.starts_with("\"\"\"")
        {
            // `"count " + n` is `"count {n}"`: values go in text with `{ }`.
            let inner = |t: &str| {
                if t.starts_with('"') && t.ends_with('"') && t.len() >= 2 {
                    t[1..t.len() - 1].to_string()
                } else {
                    format!("{{{t}}}")
                }
            };
            let joined = format!("\"{}{}\"", inner(&lhs_text), inner(&rhs_text));
            d = d
                .with_note("put the value in the text with `{ }`")
                .with_fix(replace(
                    format!("write `{joined}`"),
                    Span::new(lspan.start, rspan.end),
                    joined.clone(),
                    Confidence::High,
                ));
        } else if self.is_number(&l)
            && let Some(n) = numeric_literal(&rhs_text)
        {
            let verb = if op == BinOp::Add { "add" } else { "use" };
            d = d.with_fix(replace(
                format!("remove the quotes to {verb} the number {n}"),
                rspan,
                n,
                Confidence::High,
            ));
        }
        self.report(d);
    }

    // -------------------------------------------------------------- places

    /// Can `e` be assigned to? `Err` says why not.
    fn writable(&mut self, e: ExprId) -> Result<(), String> {
        let file = self.ctx.file;
        let m = self.m(file);
        match m.expr(e) {
            Expr::Name { name, res } => match res {
                Res::Local(l) => {
                    let local = m.local(*l);
                    let binding = matches!(self.locals.get(&(file, *l)).map(|t| self.t.shallow(t)), Some(Ty::Named(d, _)) if d == self.std.binding);
                    if local.mutable || binding {
                        Ok(())
                    } else {
                        Err(format!("`{}` is a constant (`let`)", name.text))
                    }
                }
                Res::UiMember(f, i, r) => {
                    let d = Def { file: *f, item: *i };
                    let ItemKind::Ui(u) = &self.item(d).kind else {
                        return Err(String::new());
                    };
                    match r {
                        MemberRef::Param(k) if u.params[*k as usize].bind => Ok(()),
                        MemberRef::Param(_) => Err(format!(
                            "`{}` is a parameter, so it can't change",
                            name.text
                        )),
                        MemberRef::Member(k) => match &u.members[*k as usize].kind {
                            MemberKind::State { .. } => Ok(()),
                            MemberKind::Derived { .. } => Err(format!(
                                "`{}` is `derived`: it's worked out from other state",
                                name.text
                            )),
                            MemberKind::Let { .. } => {
                                Err(format!("`{}` is a constant (`let`)", name.text))
                            }
                            _ => Err(format!("`{}` is a function", name.text)),
                        },
                    }
                }
                Res::AdtMember(f, i, n) => {
                    let d = Def { file: *f, item: *i };
                    match &self.item(d).kind {
                        ItemKind::Adt(a) if a.kind == AdtKind::Entity => {
                            match a.fields.iter().find(|x| x.name.text == *n) {
                                Some(x) if x.mutable == Some(true) => Ok(()),
                                Some(_) => Err(format!("`{n}` is a `let` field")),
                                None => Err(format!("`{n}` is a method")),
                            }
                        }
                        _ => Err("a `type`'s methods can't change its fields: return a changed copy with `.with(...)`".into()),
                    }
                }
                Res::Item(..) => Err(format!("`{}` is a constant", name.text)),
                Res::Error => Ok(()),
                _ => Err(format!("`{}` can't change", name.text)),
            },
            Expr::Field { base, name, .. } => {
                if matches!(m.expr(*base), Expr::AppRef) {
                    let Some(app) = self.app() else { return Ok(()) };
                    let ItemKind::Ui(u) = &self.item(app).kind else {
                        return Ok(());
                    };
                    return match u
                        .members
                        .iter()
                        .find(|x| x.kind.name().is_some_and(|n| n.text == name.text))
                    {
                        Some(Member_ {
                            kind: MemberKind::State { .. },
                            ..
                        }) => Ok(()),
                        Some(_) => Err(format!("`app.{}` isn't `state`", name.text)),
                        None => Ok(()),
                    };
                }
                let bt = self
                    .expr_tys
                    .get(&(file, *base))
                    .cloned()
                    .unwrap_or(Ty::Error);
                match self.member(&bt, &name.text, false) {
                    Some(Member::Field { mutable: true, .. }) => Ok(()),
                    Some(Member::Field { .. }) => {
                        if self.is_entity(&bt) {
                            return Err(format!("`{}` is a `let` field", name.text));
                        }
                        // A field of a value: fine if the value itself can change.
                        self.writable(*base)
                    }
                    None if bt.is_error() => Ok(()),
                    _ => Err(format!("`{}` isn't a field", name.text)),
                }
            }
            Expr::Index { base, .. } => self.writable(*base),
            Expr::Binding(_) | Expr::Missing => Ok(()),
            _ => Err("this is a value, not a variable".into()),
        }
    }

    /// Where the variable `e` names was declared, for "declared here" labels.
    fn declared_at(&self, e: ExprId) -> Option<Span> {
        let m = self.m(self.ctx.file);
        let Expr::Name { res, .. } = m.expr(e) else {
            return None;
        };
        match res {
            Res::Local(l) => Some(m.local(*l).name.span),
            Res::UiMember(f, i, MemberRef::Member(k)) => {
                let d = Def { file: *f, item: *i };
                if d.file != self.ctx.file {
                    return None;
                }
                match &self.item(d).kind {
                    ItemKind::Ui(u) => u.members[*k as usize].kind.name().map(|n| n.span),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn is_entity(&self, t: &Ty) -> bool {
        match self.deref(t) {
            Ty::Named(d, _) => {
                self.std.entities.contains(&d)
                    || matches!(&self.item(d).kind, ItemKind::Adt(a) if a.kind == AdtKind::Entity)
            }
            _ => false,
        }
    }

    fn assign(&mut self, e: ExprId, op: AssignOp, target: ExprId, value: ExprId) {
        let span = self.span(e);
        if self.ctx.body.kind == BodyKind::View {
            self.infer(target);
            self.infer(value);
            self.report(
                Diagnostic::error("E0411", "views can't change state while drawing", span)
                    .with_label("this would run every time the screen redraws, and loop forever")
                    .with_note(
                        "change state in an event instead: a button's `{ }`, or `on appear { }`",
                    ),
            );
            return;
        }
        let tt = self.infer(target);
        let tt = self.deref(&tt);
        if let Err(why) = self.writable(target) {
            let tspan = self.span(target);
            let text = self.snippet(tspan).to_string();
            let mut d = Diagnostic::error("E0208", format!("`{text}` can't be changed"), tspan)
                .with_label(why);
            // `let x` → `var x`
            if let Expr::Name {
                res: Res::Local(l), ..
            } = self.m(self.ctx.file).expr(target)
            {
                let decl = self.m(self.ctx.file).local(*l).name.span;
                let src = &self.p.files[self.ctx.file.index()].text;
                let before = &src[..decl.start as usize];
                if before.ends_with("let ") {
                    let at = decl.start - 4;
                    let line = src[..at as usize].matches('\n').count() + 1;
                    d = d
                        .with_secondary(decl, format!("declared with `let` on line {line}"))
                        .with_fix(replace(
                            "make it a `var`",
                            Span::new(at, at + 3),
                            "var",
                            Confidence::High,
                        ));
                }
            }
            // A screen's `let`: it should be `state`.
            if let Some(decl) = self.declared_at(target)
                && let Expr::Name {
                    res: Res::UiMember(..),
                    ..
                } = self.m(self.ctx.file).expr(target)
            {
                let src = &self.p.files[self.ctx.file.index()].text;
                if src[..decl.start as usize].ends_with("let ") {
                    let at = decl.start - 4;
                    let line = src[..at as usize].matches('\n').count() + 1;
                    d = d
                        .with_secondary(decl, format!("declared with `let` on line {line}"))
                        .with_fix(replace(
                            "make it `state`",
                            Span::new(at, at + 3),
                            "state",
                            Confidence::High,
                        ));
                }
            }
            // One error per thing that can't change, however often it's set.
            let key = self.declared_at(target).unwrap_or(tspan);
            if self.unchangeable.insert((self.ctx.file, key.start)) {
                self.report(d);
            }
            self.infer(value);
            return;
        }
        match op {
            AssignOp::Set => {
                self.check(value, &tt);
            }
            _ => {
                let bop = match op {
                    AssignOp::Add => BinOp::Add,
                    AssignOp::Sub => BinOp::Sub,
                    AssignOp::Mul => BinOp::Mul,
                    _ => BinOp::Div,
                };
                let v = if self.is_number(&tt) {
                    self.expr(value, Some(&tt))
                } else {
                    self.infer(value)
                };
                match self.arith(bop, &tt, &v) {
                    Some(r) if r.is_error() || self.t.try_unify(&r, &tt) => {}
                    _ => self.op_error(e, bop, target, value, &tt, &v),
                }
            }
        }
    }

    // -------------------------------------------------------------- blocks

    // -------------------------------------------------------------- threads

    /// `await background { ... }`: runs on a worker thread, so only values
    /// may go in or come out (docs/02 §8, E05xx).
    fn background(&mut self, e: ExprId, body: ExprId, exp: Option<&Ty>) -> Ty {
        let span = self.span(e);
        let awaited = self.pending.await_.take();
        self.pending = Pending::default();
        let outer = self.ctx.body.clone();
        let keyword = Span::new(span.start, span.start + "background".len() as u32);
        match awaited {
            None => self.missing_await(span, "`background { }`", &outer),
            Some(_) if !outer.can_await => self.await_outside(span, &outer),
            Some(_) => {}
        }
        let ret = exp.cloned().unwrap_or_else(|| self.t.fresh());
        let mut ctx = self.ctx.clone();
        ctx.body = Body {
            kind: BodyKind::Closure,
            ret: ret.clone(),
            err: None,
            can_await: false,
            what: "the `background` block".into(),
            fn_span: None,
        };
        let t = self.with_ctx(ctx, |this| {
            let t = this.expr(body, Some(&ret));
            this.missing_result(body, &t, &ret);
            t
        });
        let t = match exp {
            Some(x) => x.clone(),
            None => {
                self.t.unify(&ret, &t);
                self.t.resolve(&ret)
            }
        };
        if !self.sendable(&t) {
            let what = self.describe(&t);
            self.report(
                Diagnostic::error("E0502", format!("`background` must give back a value, not {what}"), keyword)
                    .with_label("its result goes back to the main thread")
                    .with_note("give back plain data (numbers, text, a `type` or an `enum`) and build the rest after `await`"),
            );
        }
        self.captures(e, body);
        t
    }

    /// Can a value of type `t` cross to another thread? Values can; entities,
    /// bindings, views and functions (which might use screen state) can't.
    fn sendable(&self, t: &Ty) -> bool {
        match self.t.shallow(t) {
            Ty::Named(d, args) => {
                d != self.std.view
                    && d != self.std.binding
                    && d != self.std.input
                    && !self.is_entity(&Ty::Named(d, Vec::new()))
                    && args.iter().all(|a| self.sendable(a))
            }
            Ty::Optional(inner) => self.sendable(&inner),
            Ty::Fn(_) => false,
            _ => true,
        }
    }

    /// Report everything from outside `body` that it uses but can't take
    /// to another thread: screen state (E0501) and non-values (E0503).
    fn captures(&mut self, bg: ExprId, body: ExprId) {
        let file = self.ctx.file;
        let m = self.m(file);
        // Every expression inside, and the locals declared inside.
        let mut all = Vec::new();
        let mut stack = vec![body];
        let mut inside: HashSet<LocalId> = HashSet::new();
        while let Some(x) = stack.pop() {
            all.push(x);
            inside.extend(m.expr(x).declares(m));
            stack.extend(m.expr(x).children());
        }
        all.sort_by_key(|x| self.span(*x).start);

        // name -> (first use, every use span, kind)
        let mut seen: Vec<String> = Vec::new();
        for x in &all {
            let (name, uses_span, problem) = match m.expr(*x) {
                Expr::Name { name, res } => {
                    let p = match res {
                        Res::Local(l) if !inside.contains(l) => {
                            let t = self.locals.get(&(file, *l)).cloned().unwrap_or(Ty::Error);
                            if self.is(&t, self.std.binding) {
                                Some(Capture::State("is bound to screen state"))
                            } else if !self.sendable(&t) {
                                Some(Capture::NotValue(t))
                            } else {
                                None
                            }
                        }
                        Res::UiMember(f, i, r) => self.ui_capture(Def { file: *f, item: *i }, r),
                        Res::AdtMember(f, i, _) => {
                            let d = Def { file: *f, item: *i };
                            self.is_entity(&Ty::Named(d, Vec::new()))
                                .then(|| Capture::NotValue(Ty::Named(d, Vec::new())))
                        }
                        _ => None,
                    };
                    (name.text.clone(), name.span, p)
                }
                Expr::SelfRef => {
                    let p = self
                        .ctx
                        .adt
                        .filter(|d| self.is_entity(&Ty::Named(*d, Vec::new())))
                        .map(|d| Capture::NotValue(Ty::Named(d, Vec::new())));
                    ("self".to_string(), self.span(*x), p)
                }
                Expr::Field { base, name, .. } if matches!(m.expr(*base), Expr::AppRef) => (
                    format!("app.{}", name.text),
                    self.span(*x),
                    Some(Capture::State("is app state")),
                ),
                // `Payee.all`: a stored entity's records live on the main
                // thread (ADR-027).
                Expr::Field { base, .. } if self.is_table(*base) => {
                    let table = self.snippet(self.span(*base)).to_string();
                    if !seen.contains(&table) {
                        seen.push(table.clone());
                        self.report(
                            Diagnostic::error(
                                "E0503",
                                format!("`{table}` records can't be used on a background thread"),
                                self.span(*x),
                            )
                            .with_label("they're kept and changed on the main thread")
                            .with_note("read them before `background { }`, and send it the values you need: `let names = Payee.all.map(.name)`"),
                        );
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(problem) = problem else { continue };
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            match problem {
                Capture::State(why) => self.state_capture(bg, &all, &name, uses_span, why),
                Capture::NotValue(t) => self.value_capture(bg, &all, &name, uses_span, &t),
            }
        }
    }

    /// `e` names a stored entity, which as a value is its table.
    fn is_table(&self, e: ExprId) -> bool {
        matches!(
            self.m(self.ctx.file).expr(e),
            Expr::Name { res: Res::Item(f, i), .. }
                if matches!(&self.item(Def { file: *f, item: *i }).kind, ItemKind::Adt(a) if a.stored)
        )
    }

    fn ui_capture(&self, ui: Def, r: &MemberRef) -> Option<Capture> {
        let ItemKind::Ui(u) = &self.item(ui).kind else {
            return None;
        };
        match r {
            MemberRef::Param(k) => {
                let p = u.params.get(*k as usize)?;
                p.bind.then_some(Capture::State("is bound to screen state"))
            }
            MemberRef::Member(k) => match &u.members.get(*k as usize)?.kind {
                MemberKind::State { .. } => Some(Capture::State("is screen state")),
                MemberKind::Derived { .. } => {
                    Some(Capture::State("is worked out from screen state"))
                }
                MemberKind::Fn(_) => Some(Capture::State(
                    "is a function of the screen, so it can use its state",
                )),
                _ => None,
            },
        }
    }

    /// Where a copy made before the `background` statement goes: the start of
    /// its line, after the indentation.
    fn line_start(&self, at: u32) -> (u32, String) {
        let src = &self.p.files[self.ctx.file.index()].text;
        let ls = src[..at as usize].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent: String = src[ls..].chars().take_while(|c| *c == ' ').collect();
        ((ls + indent.len()) as u32, indent)
    }

    /// E0501: screen or app state used on a worker thread.
    fn state_capture(&mut self, bg: ExprId, all: &[ExprId], name: &str, at: Span, why: &str) {
        let m = self.m(self.ctx.file);
        let shown = name.strip_prefix("app.").unwrap_or(name);
        let mut d = Diagnostic::error(
            "E0501",
            format!("`{name}` {why}, so a background thread can't use it"),
            at,
        )
        .with_label("the screen could change it at the same time");
        // Reads only: copy it into a `let` first.
        let mut uses = Vec::new();
        let mut written = false;
        for x in all {
            let this = match m.expr(*x) {
                Expr::Name { name: n, .. } => n.text == name,
                Expr::Field { base, name: n, .. } => {
                    matches!(m.expr(*base), Expr::AppRef) && format!("app.{}", n.text) == name
                }
                _ => false,
            };
            if this {
                uses.push(self.span(*x));
            }
            if let Expr::Assign { target, .. } = m.expr(*x)
                && uses.contains(&self.span(*target))
            {
                written = true;
            }
            if let Expr::Binding(inner) = m.expr(*x)
                && uses.contains(&self.span(*inner))
            {
                written = true;
            }
        }
        if written {
            d = d.with_note("change state after `await background { }` returns, using its result");
        } else {
            let copy = format!("{shown}Now");
            let (at, indent) = self.line_start(self.span(bg).start);
            let mut edits = vec![Edit {
                span: Span::at(at),
                insert: format!("let {copy} = {name}\n{indent}"),
            }];
            edits.extend(uses.iter().map(|u| Edit {
                span: *u,
                insert: copy.clone(),
            }));
            d = d.with_fix(Fix {
                title: format!("copy `{name}` before the background work"),
                confidence: Confidence::High,
                edits,
            });
        }
        self.report(d);
    }

    /// E0503: an entity, binding, view or function used on a worker thread.
    fn value_capture(&mut self, bg: ExprId, all: &[ExprId], name: &str, at: Span, t: &Ty) {
        let m = self.m(self.ctx.file);
        let type_name = self.show(t);
        let (title, label) = match self.t.shallow(t) {
            Ty::Fn(_) => (
                format!(
                    "`{name}` is a function, and functions can't be sent to a background thread"
                ),
                "it might use screen state".to_string(),
            ),
            _ if self.is_entity(t) => (
                format!("`{type_name}` can't be sent to a background thread"),
                format!("`{name}` is an entity; other code could change it at the same time"),
            ),
            _ => (
                format!("`{type_name}` can't be sent to a background thread"),
                format!("`{name}` isn't plain data"),
            ),
        };
        let mut d = Diagnostic::error("E0503", title, at).with_label(label);
        // Every use is `name.field` of the same value field: copy that field.
        let mut fields: Vec<(Span, String)> = Vec::new();
        let mut other = false;
        for x in all {
            match m.expr(*x) {
                Expr::Field { base, name: f, .. } if self.is_use_of(*base, name) => {
                    fields.push((self.span(*x), f.text.clone()));
                }
                Expr::Name { name: n, .. } if n.text == name => {}
                Expr::SelfRef if name == "self" => {}
                _ => continue,
            }
            let span = self.span(*x);
            if !matches!(m.expr(*x), Expr::Field { .. })
                && !fields.iter().any(|(s, _)| s.start == span.start)
            {
                other = true;
            }
        }
        let field_ty = fields.first().and_then(|(s, _)| {
            all.iter()
                .find(|x| self.span(**x) == *s)
                .and_then(|x| self.expr_tys.get(&(self.ctx.file, *x)).cloned())
        });
        let one_field = !other
            && !fields.is_empty()
            && fields.iter().all(|(_, f)| *f == fields[0].1)
            && field_ty.is_some_and(|t| self.sendable(&t));
        if one_field {
            let f = fields[0].1.clone();
            let (at, indent) = self.line_start(self.span(bg).start);
            let mut edits = vec![Edit {
                span: Span::at(at),
                insert: format!("let {f} = {name}.{f}\n{indent}"),
            }];
            edits.extend(fields.iter().map(|(s, _)| Edit {
                span: *s,
                insert: f.clone(),
            }));
            d = d.with_fix(Fix {
                title: "copy the values you need first".into(),
                confidence: Confidence::Medium,
                edits,
            });
        } else {
            d = d.with_note("copy the values you need into `let`s first, and use those inside");
        }
        self.report(d);
    }

    fn is_use_of(&self, e: ExprId, name: &str) -> bool {
        match self.m(self.ctx.file).expr(e) {
            Expr::Name { name: n, .. } => n.text == name,
            Expr::SelfRef => name == "self",
            _ => false,
        }
    }

    fn is_statement(&self, e: ExprId) -> bool {
        matches!(
            self.m(self.ctx.file).expr(e),
            Expr::Let { .. }
                | Expr::Assign { .. }
                | Expr::For { .. }
                | Expr::While { .. }
                | Expr::Break
                | Expr::Continue
                | Expr::Return(_)
                | Expr::Throw(_)
                | Expr::Go(..)
                | Expr::Replace(_)
                | Expr::Back(_)
                | Expr::BackWith(_)
                | Expr::Draw(_)
        )
    }

    fn block(&mut self, _e: ExprId, stmts: &[ExprId], exp: Option<&Ty>) -> Ty {
        let builder = self.builds(exp);
        let view = self.view();
        let mut diverges = false;
        let want_value = exp
            .map(|t| self.t.shallow(t))
            .filter(|t| *t != Ty::Unit && !builder);
        for (i, s) in stmts.iter().enumerate() {
            let last = i + 1 == stmts.len();
            let t = if builder {
                if self.is_statement(*s) {
                    self.expr(*s, None)
                } else {
                    self.check(*s, &view)
                }
            } else if last && !self.is_statement(*s) && (want_value.is_some() || exp.is_none()) {
                match &want_value {
                    Some(w) => self.check(*s, w),
                    None => self.infer(*s),
                }
            } else {
                self.expr(*s, None)
            };
            if self.t.shallow(&t) == Ty::Never {
                diverges = true;
            }
            if last && !builder && !self.is_statement(*s) && (want_value.is_some() || exp.is_none())
            {
                return if diverges { Ty::Never } else { t };
            }
        }
        if diverges {
            Ty::Never
        } else if builder {
            view
        } else {
            Ty::Unit
        }
    }

    fn if_(
        &mut self,
        cond: &Cond,
        then: ExprId,
        else_: Option<ExprId>,
        exp: Option<&Ty>,
        span: Span,
    ) -> Ty {
        let file = self.ctx.file;
        match cond {
            Cond::Expr(c) => {
                let b = self.bool_();
                self.check(*c, &b);
            }
            Cond::Let { local, value } => {
                let t = self.infer(*value);
                let t = self.deref(&t);
                let inner = match self.t.shallow(&t) {
                    Ty::Optional(inner) => *inner,
                    Ty::Error => Ty::Error,
                    other => {
                        let text = self.snippet(self.span(*value)).to_string();
                        self.report(
                            Diagnostic::error(
                                "E0206",
                                format!("`if let` checks for `none`, but `{text}` can't be `none`"),
                                self.span(*value),
                            )
                            .with_label(format!("this is always {}", self.describe(&other)))
                            .with_note("use `let` before the `if`, or a plain `if`"),
                        );
                        other
                    }
                };
                self.locals.insert((file, *local), inner);
            }
        }
        let builder = self.builds(exp);
        let t1 = self.expr(then, exp);
        match else_ {
            Some(e) => {
                let t2 = self.expr(e, exp);
                if let Some(x) = exp {
                    return x.clone();
                }
                match (self.t.shallow(&t1), self.t.shallow(&t2)) {
                    (Ty::Never, t) | (t, Ty::Never) => t,
                    (a, b) => {
                        if !self.t.try_unify(&a, &b) && a != Ty::Unit && b != Ty::Unit {
                            let (da, db) = (self.describe(&a), self.describe(&b));
                            self.report(
                                Diagnostic::error(
                                    "E0201",
                                    format!("the two branches give different types: {da} and {db}"),
                                    self.span(e),
                                )
                                .with_label(format!("this gives {db}"))
                                .with_secondary(self.span(then), format!("this gives {da}")),
                            );
                            return Ty::Error;
                        }
                        a
                    }
                }
            }
            None => {
                if let Some(x) = exp
                    && *x != Ty::Unit
                    && !builder
                    && !x.is_error()
                {
                    let want = self.describe(x);
                    self.report(
                        Diagnostic::error(
                            "E0212",
                            format!("this `if` has no `else`, so it might not give {want}"),
                            span,
                        )
                        .with_label("what should it give when the condition is false?")
                        .with_note("add `else { ... }` with a value"),
                    );
                }
                if builder { self.view() } else { Ty::Unit }
            }
        }
    }

    fn closure(&mut self, e: ExprId, params: &[LocalId], body: ExprId, exp: Option<&Ty>) -> Ty {
        let file = self.ctx.file;
        let span = self.span(e);
        let expected = exp.map(|t| self.t.shallow(t)).and_then(|t| match t {
            Ty::Fn(f) => Some(*f),
            Ty::Optional(inner) => match self.t.shallow(&inner) {
                Ty::Fn(f) => Some(*f),
                _ => None,
            },
            _ => None,
        });
        let inferred = expected.is_none();
        let f = match expected {
            Some(f) => f,
            None => FnTy {
                params: params.iter().map(|_| self.t.fresh()).collect(),
                ret: self.t.fresh(),
                err: None,
                is_async: false,
            },
        };
        if !params.is_empty() && params.len() != f.params.len() {
            let n = f.params.len();
            let values = if n == 1 {
                "1 value".to_string()
            } else {
                format!("{n} values")
            };
            self.report(
                Diagnostic::error(
                    "E0202",
                    format!(
                        "this block takes {} values, but it's given {values}",
                        params.len()
                    ),
                    span,
                )
                .with_label(format!("name {values} before `in`")),
            );
        }
        for (i, p) in params.iter().enumerate() {
            let mut t = f.params.get(i).cloned().unwrap_or(Ty::Error);
            if self.m(file).local(*p).binding {
                let inner = self.deref(&t);
                t = self.binding_of(inner);
            }
            self.locals.insert((file, *p), t);
        }
        let ret = f.ret.clone();
        let kind = if self.is(&ret, self.std.view) {
            BodyKind::View
        } else if f.is_async && ret == Ty::Unit {
            BodyKind::Handler
        } else {
            BodyKind::Closure
        };
        let mut ctx = self.ctx.clone();
        ctx.body = Body {
            kind,
            ret: ret.clone(),
            err: f.err.clone(),
            can_await: f.is_async,
            what: "this block".into(),
            fn_span: None,
        };
        let got = self.with_ctx(ctx, |this| {
            if inferred {
                // No expected type: the body's own type is the result.
                return this.expr(body, None);
            }
            let t = this.expr(body, Some(&ret));
            this.missing_result(body, &t, &ret);
            t
        });
        if exp.is_none() {
            self.t.unify(&f.ret, &got);
        }
        Ty::Fn(Box::new(f))
    }

    fn match_(&mut self, e: ExprId, scrutinee: ExprId, arms: &[Arm], exp: Option<&Ty>) -> Ty {
        let file = self.ctx.file;
        let st = self.infer(scrutinee);
        let st = self.t.shallow(&self.deref(&st));
        let en = self.enum_of(&st).filter(|_| !matches!(st, Ty::Optional(_)));
        let args = match &st {
            Ty::Named(_, a) => a.clone(),
            _ => Vec::new(),
        };
        let mut covered: HashSet<usize> = HashSet::new();
        let mut wildcard = false;
        let mut bools = (false, false);
        let builder = self.builds(exp);
        let mut result: Option<Ty> = None;
        for arm in arms {
            for p in &arm.pats {
                match self.m(file).pat(*p) {
                    Pat::Wildcard => wildcard = true,
                    Pat::Missing => wildcard = true,
                    Pat::Case { name, subs } => {
                        let Some((d, a)) = en else {
                            if !st.is_error() {
                                let what = self.describe(&st);
                                self.report(
                                    Diagnostic::error(
                                        "E0210",
                                        format!(
                                            "`.{}` is a case, but this matches {what}",
                                            name.text
                                        ),
                                        name.span,
                                    )
                                    .with_label("only an enum has cases"),
                                );
                            }
                            wildcard = true;
                            continue;
                        };
                        let Some(i) = a.cases.iter().position(|c| c.name.text == name.text) else {
                            self.unknown_case(d, name);
                            wildcard = true;
                            continue;
                        };
                        covered.insert(i);
                        let fields = self.case_fields(d, i, &args);
                        if subs.len() > fields.len() {
                            let n = fields.len();
                            self.report(
                                Diagnostic::error(
                                    "E0210",
                                    format!(
                                        "`.{}` carries {n} value{}, but this names {}",
                                        name.text,
                                        if n == 1 { "" } else { "s" },
                                        subs.len()
                                    ),
                                    name.span,
                                )
                                .with_label(format!(
                                    "`.{}` has {}",
                                    name.text,
                                    if fields.is_empty() {
                                        "no values".to_string()
                                    } else {
                                        fields
                                            .iter()
                                            .map(|f| format!("`{}`", f.name))
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    }
                                )),
                            );
                        }
                        for (k, s) in subs.iter().enumerate() {
                            let field = match &s.label {
                                Some(l) => match fields.iter().find(|f| f.name == l.text) {
                                    Some(f) => Some(f.clone()),
                                    None => {
                                        let names: Vec<&str> =
                                            fields.iter().map(|f| f.name.as_str()).collect();
                                        let mut d = Diagnostic::error(
                                            "E0210",
                                            format!(
                                                "`.{}` has no value called `{}`",
                                                name.text, l.text
                                            ),
                                            l.span,
                                        );
                                        if let Some(sug) = closest(&l.text, names.iter().copied()) {
                                            d = d
                                                .with_label(format!("did you mean `{sug}`?"))
                                                .with_fix(replace(
                                                    format!("use `{sug}`"),
                                                    l.span,
                                                    sug,
                                                    Confidence::Medium,
                                                ));
                                        } else {
                                            d = d.with_label("not one of its values");
                                        }
                                        self.report(d);
                                        None
                                    }
                                },
                                None => fields.get(k).cloned(),
                            };
                            if let Some(local) = s.local {
                                self.locals.insert(
                                    (file, local),
                                    field.map(|f| f.ty).unwrap_or(Ty::Error),
                                );
                            }
                        }
                    }
                    Pat::Literal(l) => {
                        let t = match l {
                            Literal::Bool(b) => {
                                if *b {
                                    bools.0 = true
                                } else {
                                    bools.1 = true
                                }
                                self.bool_()
                            }
                            Literal::Int(_) if self.is(&st, self.std.float) => self.float(),
                            Literal::Int(n) => {
                                // Patterns keep no place of their own: it's
                                // the first such number after what's matched.
                                let after = self.span(scrutinee).end;
                                let text = &self.p.files[self.ctx.file.index()].text;
                                let at = text[after as usize..]
                                    .find(n.as_str())
                                    .map_or(after, |i| after + i as u32);
                                self.fits_int(n, Span::new(at, at + n.len() as u32));
                                self.int()
                            }
                            Literal::Float(_) => self.float(),
                            Literal::None => Ty::Optional(Box::new(self.t.fresh())),
                            Literal::Color(_) => self.named(self.std.color),
                        };
                        if !self.t.try_unify(&t, &st)
                            && !matches!(st, Ty::Optional(_))
                            && !st.is_error()
                        {
                            let what = self.describe(&st);
                            let got = self.describe(&t);
                            let span = self.span(scrutinee);
                            self.report(
                                Diagnostic::error(
                                    "E0201",
                                    format!("this `match` is on {what}, but a pattern is {got}"),
                                    span,
                                )
                                .with_label(format!("this is {what}")),
                            );
                        }
                    }
                    Pat::Str(_) | Pat::Text(_) => {
                        if let Pat::Text(parts) = self.m(file).pat(*p) {
                            for part in parts {
                                if let twila_hir::hir::TextPat::Bind(l) = part {
                                    let s = self.string();
                                    self.locals.insert((file, *l), s);
                                }
                            }
                        }
                        let s = self.string();
                        if !self.t.try_unify(&s, &st) && !st.is_error() {
                            let what = self.describe(&st);
                            let span = self.span(scrutinee);
                            self.report(
                                Diagnostic::error(
                                    "E0201",
                                    format!("this `match` is on {what}, but a pattern is text"),
                                    span,
                                )
                                .with_label(format!("this is {what}")),
                            );
                        }
                    }
                }
            }
            let t = if exp.is_none() && !self.is_statement(arm.body) {
                self.infer(arm.body)
            } else if let Some(x) = exp.filter(|x| **x != Ty::Unit || builder) {
                if self.is_statement(arm.body) {
                    self.expr(arm.body, None)
                } else {
                    self.check(arm.body, x)
                }
            } else {
                self.expr(arm.body, None)
            };
            match &result {
                None if self.t.shallow(&t) != Ty::Never => result = Some(t),
                Some(r) if exp.is_none() => {
                    let r = r.clone();
                    if !self.t.try_unify(&r, &t) && self.t.shallow(&t) != Ty::Never {
                        result = Some(Ty::Unit);
                    }
                }
                _ => {}
            }
        }
        // Exhaustiveness (docs/02 §5).
        if !wildcard && !st.is_error() {
            let span = self.span(e);
            let missing: Vec<String> = if let Some((d, a)) = en {
                (0..a.cases.len())
                    .filter(|i| !covered.contains(i))
                    .map(|i| {
                        let fields = self.case_fields(d, i, &args);
                        let c = &a.cases[i].name.text;
                        if fields.is_empty() {
                            format!(".{c}")
                        } else {
                            format!(".{c}({})", vec!["_"; fields.len()].join(", "))
                        }
                    })
                    .collect()
            } else if self.is(&st, self.std.bool_) {
                [
                    (!bools.0).then(|| "true".to_string()),
                    (!bools.1).then(|| "false".to_string()),
                ]
                .into_iter()
                .flatten()
                .collect()
            } else {
                vec!["_".to_string()]
            };
            if !missing.is_empty() {
                let shown: Vec<String> = missing
                    .iter()
                    .map(|m| format!("`{}`", m.split('(').next().unwrap()))
                    .collect();
                let message = if missing == ["_"] {
                    format!(
                        "a `match` on {} needs a `_` case for everything else",
                        self.describe(&st)
                    )
                } else {
                    format!("this `match` doesn't handle {}", join_and(&shown))
                };
                let src = &self.p.files[file.index()].text;
                let close = if src[..span.end as usize].ends_with('}') {
                    span.end - 1
                } else {
                    span.end
                };
                let line_start = src[..close as usize]
                    .rfind('\n')
                    .map(|i| i as u32 + 1)
                    .unwrap_or(close);
                let indent = arms
                    .first()
                    .and_then(|a| a.pats.first())
                    .map(|_| {
                        let first_arm = self.span(arms[0].body).start as usize;
                        let ls = src[..first_arm].rfind('\n').map(|i| i + 1).unwrap_or(0);
                        src[ls..]
                            .chars()
                            .take_while(|c| *c == ' ')
                            .collect::<String>()
                    })
                    .unwrap_or_else(|| "  ".into());
                let on_own_line = src[line_start as usize..close as usize].trim().is_empty();
                let mut d =
                    Diagnostic::error("E0209", message, self.span(scrutinee)).with_label(format!(
                        "{} not handled",
                        if missing.len() == 1 {
                            "1 case"
                        } else {
                            "some cases"
                        }
                    ));
                if on_own_line {
                    let insert: String = missing
                        .iter()
                        .map(|m| format!("{indent}{m} => fail(\"not handled yet\")\n"))
                        .collect();
                    d = d.with_fix(
                        Fix::insert("add the missing cases", line_start, insert).medium(),
                    );
                }
                self.report(d);
            }
        }
        if builder {
            return self.view();
        }
        match exp {
            Some(x) => x.clone(),
            None => result.unwrap_or(Ty::Never),
        }
    }

    // -------------------------------------------------------------- calls

    /// What a screen hands back to `await go`: its `returns T`.
    fn screen_returns(&mut self, r: &ScreenRef) -> Option<Ty> {
        let Res::Item(f, i) = r.res else { return None };
        let d = Def { file: f, item: i };
        let t = match &self.item(d).kind {
            ItemKind::Ui(u) => u.returns?,
            _ => return None,
        };
        Some(self.lower(d.file, t))
    }

    fn screen_ref(&mut self, r: &ScreenRef) {
        let Res::Item(f, i) = r.res else {
            for a in &r.args {
                self.infer(a.value);
            }
            return;
        };
        let d = Def { file: f, item: i };
        let Some(sig) = self.ctor(d) else { return };
        let span = r.name.span;
        self.call_args(sig, &r.args, None, span, None);
    }

    /// The constructor of a type, entity, component, screen or game.
    fn ctor(&mut self, d: Def) -> Option<Sig> {
        let name = self.def_name(d);
        match &self.item(d).kind {
            ItemKind::Adt(a) if a.kind != AdtKind::Enum => {
                let args: Vec<Ty> = a.generics.iter().map(|_| self.t.fresh()).collect();
                let env: HashMap<String, Ty> = a
                    .generics
                    .iter()
                    .map(|g| g.name.text.clone())
                    .zip(args.clone())
                    .collect();
                let params = a
                    .fields
                    .iter()
                    .map(|f| PSig {
                        name: f.name.text.clone(),
                        ty: f
                            .ty
                            .map(|t| self.lower_in(d.file, t, &env))
                            .unwrap_or(Ty::Error),
                        has_default: f.default.is_some(),
                    })
                    .collect();
                Some(Sig {
                    what: format!("`{name}`"),
                    params,
                    ret: Ty::Named(d, args.clone()),
                    err: None,
                    is_async: false,
                    view: false,
                    generics: args,
                    bounds: Vec::new(),
                })
            }
            ItemKind::Ui(u) => {
                let params = u
                    .params
                    .iter()
                    .map(|p| {
                        let ty = p.ty.map(|t| self.lower(d.file, t)).unwrap_or(Ty::Error);
                        PSig {
                            name: self.m(d.file).local(p.local).name.text.clone(),
                            ty: if p.bind { self.binding_of(ty) } else { ty },
                            has_default: p.default.is_some(),
                        }
                    })
                    .collect();
                let component = u.kind == UiKind::Component;
                Some(Sig {
                    what: format!("`{name}`"),
                    params,
                    ret: if component {
                        self.view()
                    } else {
                        Ty::Named(d, Vec::new())
                    },
                    err: None,
                    is_async: false,
                    view: component,
                    generics: Vec::new(),
                    bounds: Vec::new(),
                })
            }
            _ => None,
        }
    }

    fn call(
        &mut self,
        e: ExprId,
        callee: ExprId,
        generic_args: &[TypeId],
        args: &[Arg],
        trailing: Option<ExprId>,
        exp: Option<&Ty>,
    ) -> Ty {
        let pending = std::mem::take(&mut self.pending);
        let file = self.ctx.file;
        let span = self.span(e);
        let callee_span = self.span(callee);
        let m = self.m(file);
        let sig: Option<Sig> = match m.expr(callee) {
            Expr::Name { name, res } => {
                self.expr_tys.insert((file, callee), Ty::Error);
                match res {
                    Res::Item(f, i) => {
                        let d = Def { file: *f, item: *i };
                        match &self.item(d).kind {
                            ItemKind::Fn(func) => Some(self.sig(
                                d.file,
                                func,
                                format!("`{}`", name.text),
                                &HashMap::new(),
                            )),
                            ItemKind::Adt(a) if a.kind == AdtKind::Enum => {
                                self.report(
                                    Diagnostic::error(
                                        "E0207",
                                        format!(
                                            "`{}` is an enum: make one of its cases instead",
                                            name.text
                                        ),
                                        name.span,
                                    )
                                    .with_label(format!(
                                        "like `{}.{}`",
                                        name.text,
                                        a.cases
                                            .first()
                                            .map(|c| c.name.text.as_str())
                                            .unwrap_or("case")
                                    )),
                                );
                                None
                            }
                            ItemKind::Adt(_) | ItemKind::Ui(_) => self.ctor(d),
                            _ => self.value_sig(callee, name),
                        }
                    }
                    Res::UiMember(f, i, MemberRef::Member(k)) => {
                        let d = Def { file: *f, item: *i };
                        match &self.item(d).kind {
                            ItemKind::Ui(u) => match &u.members[*k as usize].kind {
                                MemberKind::Fn(method) => Some(self.sig(
                                    d.file,
                                    &method.func,
                                    format!("`{}`", name.text),
                                    &HashMap::new(),
                                )),
                                _ => self.value_sig(callee, name),
                            },
                            _ => None,
                        }
                    }
                    Res::AdtMember(f, i, n) => {
                        let d = Def { file: *f, item: *i };
                        let a: Vec<Ty> = self
                            .generics_of(d)
                            .into_iter()
                            .map(|g| Ty::Param(d, g))
                            .collect();
                        match self.member_of(d, &a, n, true) {
                            Some(Member::Method(s)) => Some(s),
                            _ => self.value_sig(callee, name),
                        }
                    }
                    Res::Builtin(b) => {
                        let s = self.builtin_fn(b.name).or_else(|| self.std_init(b.name));
                        if s.is_none() {
                            self.report(
                                Diagnostic::error(
                                    "E0207",
                                    format!("`{}` can't be called like a function", b.name),
                                    name.span,
                                )
                                .with_label("this is a type with no `(...)` constructor")
                                .with_note(match b.name {
                                    "Int" => "`Int.parse(text) catch { 0 }` reads a whole number from text",
                                    "Float" => "`Float.parse(text) catch { 0 }` reads a number from text; `n.toFloat()` turns a whole number into one",
                                    "String" => "`\"{value}\"` makes text of any value",
                                    "Bool" => "compare to make a `Bool`: `count > 0`",
                                    _ => "make one with a literal or a function that gives one",
                                }),
                            );
                        }
                        s
                    }
                    Res::Error | Res::Module(_) | Res::Generic(_) => None,
                    _ => self.value_sig(callee, name),
                }
            }
            // `app.follow(path)`: one of the app's own `fn`s.
            Expr::Field { base, name, .. }
                if matches!(m.expr(*base), Expr::AppRef) && self.app_fn(&name.text).is_some() =>
            {
                self.expr_tys.insert((file, *base), Ty::Error);
                self.expr_tys.insert((file, callee), Ty::Error);
                let (d, k) = self.app_fn(&name.text).expect("checked above");
                let ItemKind::Ui(u) = &self.item(d).kind else {
                    unreachable!("app_fn finds a ui")
                };
                let MemberKind::Fn(method) = &u.members[k].kind else {
                    unreachable!("app_fn finds a fn")
                };
                Some(self.sig(
                    d.file,
                    &method.func,
                    format!("`app.{}`", name.text),
                    &HashMap::new(),
                ))
            }
            Expr::Field {
                base,
                name,
                optional,
            } => {
                let bt = self.infer_base(*base);
                self.expr_tys.insert((file, callee), Ty::Error);
                if self.names_provider(&bt, &name.text) {
                    self.auth_provider(args);
                }
                // `x?.m()`: `m` of what's inside, and the call gives `none`
                // when `x` is.
                let inner = match (self.t.shallow(&self.deref(&bt)), *optional) {
                    (Ty::Optional(t), true) => Some(*t),
                    _ => None,
                };
                let opt = inner.is_some();
                let bt = inner.unwrap_or(bt);
                let found = self.member(&bt, &name.text, true).map(|m| match m {
                    Member::Method(mut s) if opt && !matches!(s.ret, Ty::Optional(_)) => {
                        s.ret = Ty::Optional(Box::new(s.ret));
                        Member::Method(s)
                    }
                    m => m,
                });
                match found {
                    // `items.contains { it.done }`: testing each item is `any`.
                    Some(Member::Method(_))
                        if name.text == "contains" && args.is_empty() && trailing.is_some() =>
                    {
                        self.report(
                            Diagnostic::error(
                                "E0202",
                                "`contains` takes an item, not a `{ }` block",
                                name.span,
                            )
                            .with_label("to test each item, Twila says `any`")
                            .with_note("`items.any { it.done }` says whether one fits; `items.contains(x)` whether `x` is there")
                            .with_fix(replace("use `any`", name.span, "any", Confidence::Medium)),
                        );
                        None
                    }
                    Some(Member::Method(s)) => {
                        let lt = self.deref(&bt);
                        if MUTATING.contains(&name.text.as_str())
                            && let Ty::Named(d, _) = self.t.shallow(&lt)
                            && (d == self.std.list || d == self.std.map || d == self.std.set)
                            && self.ctx.body.kind != BodyKind::View
                            && let Err(why) = self.writable(*base)
                        {
                            let bspan = self.span(*base);
                            let text = self.snippet(bspan).to_string();
                            self.report(
                                Diagnostic::error(
                                    "E0208",
                                    format!(
                                        "`{text}` can't be changed, so `.{}` can't be used on it",
                                        name.text
                                    ),
                                    bspan,
                                )
                                .with_label(why),
                            );
                        }
                        // `txns.max()`: records have no order of their own.
                        if matches!(name.text.as_str(), "min" | "max")
                            && args.is_empty()
                            && trailing.is_none()
                            && let Ty::Named(d, items) = self.t.shallow(&lt)
                            && d == self.std.list
                            && let Some(item) = items.first()
                            && !self.orderable(item)
                        {
                            let what = self.describe(item);
                            let n = name.text.clone();
                            // A field to compare by: the first number
                            // (`amount`), else the first with an order.
                            let item = self.t.shallow(item);
                            let mut fields = Vec::new();
                            if let Ty::Named(t, _) = &item
                                && let ItemKind::Adt(a) = &self.item(*t).kind
                            {
                                for f in &a.fields {
                                    let f = strip(&f.name.text).to_string();
                                    if let Some(Member::Field { ty, .. }) =
                                        self.member(&item, &f, false)
                                        && !ty.is_error()
                                        && self.orderable(&ty)
                                    {
                                        fields.push((self.is_number(&ty), f));
                                    }
                                }
                            }
                            let by = fields
                                .iter()
                                .find(|f| f.0)
                                .or(fields.first())
                                .map(|f| f.1.clone());
                            let mut d = Diagnostic::error(
                                "E0204",
                                format!("`{n}()` can't put {what} in order"),
                                name.span,
                            )
                            .with_label("say what to compare them by")
                            .with_note(format!(
                                "`items.{n}(by: .amount)` compares one of their fields; `{n}()` alone works on numbers, text, dates, durations and money"
                            ));
                            if let Some(f) = by {
                                d = d.with_fix(replace(
                                    format!("compare them by `{f}`"),
                                    Span::new(name.span.start, span.end),
                                    format!("{n}(by: .{f})"),
                                    Confidence::Medium,
                                ));
                            }
                            self.report(d);
                        }
                        Some(s)
                    }
                    Some(Member::Case(d, i)) => {
                        let args_t: Vec<Ty> =
                            self.generics_of(d).iter().map(|_| self.t.fresh()).collect();
                        Some(self.case_sig(d, i, &args_t))
                    }
                    Some(Member::Field { ty, .. }) => self.fn_value_sig(callee, &ty, &name.text),
                    // `user.email.lowercase()` where `email` is a `String?`:
                    // the value inside has it, so say it might be `none`.
                    None if let Ty::Optional(inner) = self.t.shallow(&self.deref(&bt))
                        && !*optional
                        && self.member(&inner, &name.text, true).is_some() =>
                    {
                        let bspan = self.span(*base);
                        let what = self.snippet(bspan).to_string();
                        let dot = Span::new(name.span.start - 1, name.span.start);
                        self.report(
                            Diagnostic::error("E0206", format!("`{what}` might be `none`"), bspan)
                                .with_label(format!("check it before calling `.{}()`", name.text))
                                .with_note("`?.` gives `none` if it's `none`; `if let` checks it first; `?? fallback` gives a value for `none`")
                                .with_fix(replace("use `?.`", dot, "?.", Confidence::Medium)),
                        );
                        for a in args {
                            self.infer(a.value);
                        }
                        return Ty::Error;
                    }
                    // `Text("Hi").font(.title)`: SwiftUI's and Compose's
                    // modifiers are arguments in Twila.
                    None if matches!(self.t.shallow(&bt), Ty::Named(d, _) if d == self.std.view) => {
                        self.view_modifier(*base, name, args);
                        return Ty::Error;
                    }
                    None => {
                        self.unknown_member(&bt, name);
                        None
                    }
                }
            }
            Expr::ImplicitMember(name) => {
                let target = exp.map(|t| match self.t.shallow(t) {
                    Ty::Optional(inner) => self.t.shallow(&inner),
                    t => t,
                });
                match target
                    .as_ref()
                    .and_then(|t| self.enum_of(t).map(|(d, _)| (d, t.clone())))
                {
                    Some((d, t)) => {
                        let ItemKind::Adt(a) = &self.item(d).kind else {
                            unreachable!()
                        };
                        match a.cases.iter().position(|c| c.name.text == name.text) {
                            Some(i) => {
                                let args_t = match &t {
                                    Ty::Named(_, a) => a.clone(),
                                    _ => Vec::new(),
                                };
                                Some(self.case_sig(d, i, &args_t))
                            }
                            None => {
                                self.unknown_case(d, name);
                                None
                            }
                        }
                    }
                    None => {
                        self.implicit_member(name, callee_span, exp);
                        None
                    }
                }
            }
            _ => {
                let t = self.infer(callee);
                self.fn_value_sig(callee, &t, "this")
            }
        };
        let Some(sig) = sig else {
            // The call was reported: its closures' `it` has no type to find.
            self.quiet += 1;
            for a in args {
                self.infer(a.value);
            }
            if let Some(t) = trailing {
                self.infer(t);
            }
            self.quiet -= 1;
            return Ty::Error;
        };
        // `res.json<Receipt>()`
        if !generic_args.is_empty() {
            let given: Vec<Ty> = generic_args.iter().map(|t| self.lower(file, *t)).collect();
            if given.len() == sig.generics.len() {
                for (v, g) in sig.generics.iter().zip(&given) {
                    self.t.unify(v, g);
                }
            } else {
                let n = sig.generics.len();
                let what = sig.what.clone();
                self.report(
                    Diagnostic::error(
                        "E0202",
                        format!(
                            "{what} takes {n} type argument{}, but this gives {}",
                            if n == 1 { "" } else { "s" },
                            given.len()
                        ),
                        callee_span,
                    )
                    .with_label("check the `< >`"),
                );
            }
        }
        // Let the expected result guide inference: `random(20..340)` as a Float.
        if let Some(x) = exp
            && sig.ret.has_vars()
        {
            let x = x.clone();
            if !self.t.try_unify(&sig.ret, &x)
                && let Ty::Optional(inner) = self.t.shallow(&x)
            {
                self.t.try_unify(&sig.ret, &inner);
            }
        }
        let ret = self.call_args(
            sig.clone(),
            args,
            trailing,
            callee_span,
            trailing.is_none().then_some(span.end),
        );
        if let Some(a) = self.last_args.take() {
            self.call_args.insert((file, e), a);
        }
        self.effects(&sig, pending, span);
        // Generic bounds: `total<T: Priced>(items)` needs a `Priced` T.
        for (v, bounds) in &sig.bounds {
            let v = self.t.resolve(v);
            if matches!(v, Ty::Named(..)) {
                for b in bounds {
                    if let Some(missing) = self.missing_members(&v, b) {
                        let (tn, bn) = (self.show(&v), self.show(b));
                        self.report(
                            Diagnostic::error(
                                "E0211",
                                format!("{} needs a `{bn}`, but `{tn}` isn't one", sig.what),
                                callee_span,
                            )
                            .with_label(format!("`{tn}` has no `{}`", missing[0].1)),
                        );
                    }
                }
            }
        }
        self.t.resolve(&ret)
    }

    fn case_sig(&mut self, d: Def, case: usize, args: &[Ty]) -> Sig {
        let params = self.case_fields(d, case, args);
        let ItemKind::Adt(a) = &self.item(d).kind else {
            unreachable!()
        };
        Sig {
            what: format!("`.{}`", a.cases[case].name.text),
            params,
            ret: Ty::Named(d, args.to_vec()),
            err: None,
            is_async: false,
            view: false,
            generics: Vec::new(),
            bounds: Vec::new(),
        }
    }

    fn value_sig(&mut self, callee: ExprId, name: &Name) -> Option<Sig> {
        let t = self.infer(callee);
        self.fn_value_sig(callee, &t, &name.text)
    }

    /// Calling a value of function type: its parameters have no names.
    fn fn_value_sig(&mut self, callee: ExprId, t: &Ty, name: &str) -> Option<Sig> {
        match self.t.shallow(&self.deref(t)) {
            Ty::Fn(f) => Some(Sig {
                what: format!("`{name}`"),
                params: f
                    .params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| PSig {
                        name: format!("#{i}"),
                        ty: p.clone(),
                        has_default: false,
                    })
                    .collect(),
                ret: f.ret.clone(),
                err: f.err.clone(),
                is_async: f.is_async,
                view: false,
                generics: Vec::new(),
                bounds: Vec::new(),
            }),
            Ty::TypeValue(d) => {
                let name = self.def_name(d);
                if d.file == self.std.file
                    && let Some(s) = self.std_init(&name)
                {
                    return Some(s);
                }
                self.ctor(d)
            }
            Ty::Error => None,
            // `extern component Stars { fn init(...) }`: `Stars(...)` is a
            // view made by native code (ADR-017).
            Ty::Module(d) if matches!(&self.item(d).kind, ItemKind::Extern(e) if e.component) => {
                let ItemKind::Extern(e) = &self.item(d).kind else {
                    unreachable!("matched above")
                };
                let Some(init) = e.fns.iter().find(|f| f.name.text == "init") else {
                    let span = self.span(callee);
                    self.report(
                        Diagnostic::error(
                            "E0207",
                            format!("`{name}` has no `fn init(...)`, so it can't be shown"),
                            span,
                        )
                        .with_label("an extern component is made by its `init`"),
                    );
                    return None;
                };
                let mut s = self.sig(d.file, &init.func, format!("`{name}`"), &HashMap::new());
                s.ret = self.view();
                s.view = true;
                Some(s)
            }
            other => {
                let what = self.describe(&other);
                let span = self.span(callee);
                let mut d =
                    Diagnostic::error("E0207", format!("`{name}` is {what}, not a function"), span)
                        .with_label("this can't be called with `( )`");
                // `items.first { it.done }`: Swift's `first(where:)`.
                if matches!(name, "first" | "last")
                    && let Expr::Field { name: n, .. } = self.m(self.ctx.file).expr(callee)
                {
                    d = d.with_note(format!(
                        "`.{name}` is the {name} item; `items.find {{ it.done }}` is the first that fits"
                    ));
                    if name == "first" {
                        d = d.with_fix(replace("use `find`", n.span, "find", Confidence::Medium));
                    }
                }
                self.report(d);
                None
            }
        }
    }

    /// Match arguments to parameters and check each. Returns the result type.
    fn call_args(
        &mut self,
        sig: Sig,
        args: &[Arg],
        trailing: Option<ExprId>,
        callee_span: Span,
        call_end: Option<u32>,
    ) -> Ty {
        let positional_only =
            sig.params.iter().all(|p| p.name.starts_with('#')) && !sig.params.is_empty();
        let mut given: Vec<Option<ExprId>> = vec![None; sig.params.len()];
        let mut extras: Vec<(ExprId, Ty)> = Vec::new();
        let what = sig.what.clone();
        for (i, a) in args.iter().enumerate() {
            let slot = match &a.name {
                None if positional_only => (i < sig.params.len()).then_some(i),
                None if i == 0 && !sig.params.is_empty() => Some(0),
                None => {
                    let vs = self.span(a.value);
                    let guess = (0..sig.params.len()).find(|k| {
                        given[*k].is_none()
                            && *k != 0
                            && !matches!(self.t.shallow(&sig.params[*k].ty), Ty::Fn(_))
                    });
                    let mut d = Diagnostic::error(
                        "E0202",
                        "only the first argument can go without a name",
                        vs,
                    )
                    .with_label("name this one");
                    if let Some(k) = guess {
                        let n = sig.params[k].name.clone();
                        d = d.with_fix(
                            Fix::insert(format!("name it `{n}:`"), vs.start, format!("{n}: "))
                                .medium(),
                        );
                        given[k] = Some(a.value);
                    } else {
                        self.infer(a.value);
                    }
                    self.report(d);
                    continue;
                }
                Some(n) if positional_only => {
                    self.report(
                        Diagnostic::error(
                            "E0202",
                            format!("{what} is a function value, so its arguments have no names"),
                            n.span,
                        )
                        .with_label("remove the name")
                        .with_fix(Fix::remove(
                            "remove the name",
                            Span::new(n.span.start, self.span(a.value).start),
                        )),
                    );
                    (i < sig.params.len()).then_some(i)
                }
                Some(n) => match sig.params.iter().position(|p| p.name == n.text) {
                    Some(k) => Some(k),
                    None if self.idiom_arg(
                        &sig,
                        args,
                        i,
                        trailing,
                        call_end,
                        &mut given,
                        &mut extras,
                    ) =>
                    {
                        continue;
                    }
                    None => {
                        if sig.view
                            && let Some(Member::Field { ty, .. }) =
                                self.member_of(self.std.view_args, &[], &n.text, false)
                        {
                            extras.push((a.value, ty));
                            continue;
                        }
                        let mut names: Vec<String> =
                            sig.params.iter().map(|p| p.name.clone()).collect();
                        if sig.view {
                            names.extend(self.member_names(&self.named(self.std.view_args)));
                        }
                        let mut d = Diagnostic::error(
                            "E0202",
                            format!("{what} has no argument called `{}`", n.text),
                            n.span,
                        );
                        if let Some(s) = closest(&n.text, names.iter().map(String::as_str)) {
                            d = d
                                .with_label(format!("did you mean `{s}`?"))
                                .with_fix(replace(
                                    format!("use `{s}:`"),
                                    n.span,
                                    s,
                                    Confidence::Medium,
                                ));
                        } else {
                            d = d.with_label("not one of its arguments");
                            let own: Vec<String> = sig
                                .params
                                .iter()
                                .map(|p| format!("`{}:`", p.name))
                                .collect();
                            if !own.is_empty() {
                                d = d.with_note(format!("{what} takes {}", own.join(", ")));
                            }
                        }
                        self.report(d);
                        self.infer(a.value);
                        continue;
                    }
                },
            };
            let Some(k) = slot else {
                let vs = self.span(a.value);
                let n = sig.params.len();
                self.report(
                    Diagnostic::error(
                        "E0202",
                        format!(
                            "{what} takes {n} argument{}, but this gives more",
                            if n == 1 { "" } else { "s" }
                        ),
                        vs,
                    )
                    .with_label("one too many"),
                );
                self.infer(a.value);
                continue;
            };
            if given[k].is_some() {
                let n = a
                    .name
                    .as_ref()
                    .map(|n| n.span)
                    .unwrap_or(self.span(a.value));
                self.report(
                    Diagnostic::error(
                        "E0202",
                        format!("`{}:` is given twice", sig.params[k].name),
                        n,
                    )
                    .with_label("given again here"),
                );
                self.infer(a.value);
                continue;
            }
            given[k] = Some(a.value);
        }
        if let Some(t) = trailing {
            let slot = (0..sig.params.len()).rev().find(|k| {
                given[*k].is_none()
                    && match self.t.shallow(&sig.params[*k].ty) {
                        Ty::Fn(_) => true,
                        Ty::Optional(inner) => matches!(self.t.shallow(&inner), Ty::Fn(_)),
                        _ => false,
                    }
            });
            match slot {
                Some(k) => given[k] = Some(t),
                None => {
                    let ts = self.span(t);
                    let src = &self.p.files[self.ctx.file.index()].text;
                    let start = if src[..ts.start as usize].ends_with(' ') {
                        ts.start - 1
                    } else {
                        ts.start
                    };
                    self.report(
                        Diagnostic::error(
                            "E0202",
                            format!("{what} doesn't take a `{{ }}` block"),
                            ts,
                        )
                        .with_label("this block has nowhere to go")
                        .with_fix(
                            Fix::remove("remove the block", Span::new(start, ts.end)).medium(),
                        ),
                    );
                    self.infer(t);
                }
            }
        }
        // Values first, closures and `.keyPaths` last, so generics are known.
        let m = self.m(self.ctx.file);
        let late = |e: ExprId| matches!(m.expr(e), Expr::Closure { .. } | Expr::ImplicitMember(_));
        for pass in [false, true] {
            for (k, g) in given.iter().enumerate() {
                if let Some(v) = g
                    && late(*v) == pass
                {
                    let want = sig.params[k].ty.clone();
                    let t = self.expr(*v, Some(&want));
                    let why = if sig.params[k].name.starts_with('#') {
                        None
                    } else if k == 0
                        && args
                            .first()
                            .is_some_and(|a| a.name.is_none() && a.value == *v)
                    {
                        Some(format!("{what} needs"))
                    } else {
                        Some(format!("`{}:` takes", sig.params[k].name))
                    };
                    self.coerce(*v, &t, &want, why.as_deref());
                }
            }
        }
        let mut extra_names = Vec::new();
        for (v, ty) in extras {
            let t = self.expr(v, Some(&ty));
            self.coerce(v, &t, &ty, None);
            if let Some(a) = args.iter().find(|a| a.value == v)
                && let Some(n) = &a.name
            {
                extra_names.push((n.text.clone(), v));
            }
        }
        self.last_args = Some(crate::CallArgs {
            params: sig
                .params
                .iter()
                .map(|p| strip(&p.name).to_string())
                .collect(),
            given: given.clone(),
            extras: extra_names,
        });
        let missing: Vec<String> = sig
            .params
            .iter()
            .zip(&given)
            .filter(|(p, g)| g.is_none() && !p.has_default)
            .map(|(p, _)| p.name.clone())
            .collect();
        if !missing.is_empty() {
            let shown: Vec<String> = missing
                .iter()
                .map(|n| {
                    if n.starts_with('#') {
                        "a value".to_string()
                    } else {
                        format!("`{n}:`")
                    }
                })
                .collect();
            // A missing action, like `Button("Save")`: add an empty block.
            let block_fix = match (missing.as_slice(), call_end) {
                ([only], Some(end)) => sig
                    .params
                    .iter()
                    .find(|p| p.name == *only)
                    .and_then(|p| match self.t.shallow(&p.ty) {
                        Ty::Fn(f) if f.params.is_empty() => Some(f.ret),
                        _ => None,
                    })
                    .filter(|ret| *ret == Ty::Unit || self.is(ret, self.std.view))
                    .map(|_| end),
                _ => None,
            };
            let mut d = Diagnostic::error(
                "E0202",
                format!("{what} is missing {}", join_and(&shown)),
                callee_span,
            )
            .with_label(format!("needs {} too", join_and(&shown)));
            if let Some(end) = block_fix {
                d = d
                    .with_note("a `{ }` block after the `( )` gives it")
                    .with_fix(Fix::insert("add an empty `{ }` block", end, " { }").medium());
            }
            self.report(d);
        }
        sig.ret.clone()
    }

    /// E0202 for an argument named the way another framework names it
    /// (`onClick:`, `spacing:`, `url:`): one error that says Twila's way,
    /// with the value put where it belongs so nothing else is reported.
    #[allow(clippy::too_many_arguments)]
    fn idiom_arg(
        &mut self,
        sig: &Sig,
        args: &[Arg],
        i: usize,
        trailing: Option<ExprId>,
        call_end: Option<u32>,
        given: &mut [Option<ExprId>],
        extras: &mut Vec<(ExprId, Ty)>,
    ) -> bool {
        let a = &args[i];
        let Some(n) = &a.name else {
            return false;
        };
        let what = sig.what.clone();
        let Some((target, note)) = idioms::argument(what.trim_matches('`'), &n.text) else {
            return false;
        };
        let vs = self.span(a.value);
        let mut d = Diagnostic::error(
            "E0202",
            format!("{what} has no argument called `{}`", n.text),
            n.span,
        )
        .with_note(note);
        let free = |k: usize, given: &[Option<ExprId>]| given[k].is_none();
        let mut placed = false;
        match target {
            ArgTo::Named(k) => {
                if let Some(slot) = sig.params.iter().position(|p| strip(&p.name) == k)
                    && free(slot, given)
                {
                    given[slot] = Some(a.value);
                    placed = true;
                } else if sig.view
                    && let Some(Member::Field { ty, .. }) =
                        self.member_of(self.std.view_args, &[], k, false)
                {
                    extras.push((a.value, ty));
                    placed = true;
                }
                if placed {
                    d = d
                        .with_label(format!("Twila calls it `{k}:`"))
                        .with_fix(replace(
                            format!("use `{k}:`"),
                            n.span,
                            k,
                            Confidence::Medium,
                        ));
                }
            }
            ArgTo::First => {
                if !sig.params.is_empty() && free(0, given) {
                    given[0] = Some(a.value);
                    placed = true;
                    d = d
                        .with_label("this goes first, without a name")
                        .with_fix(Fix::remove(
                            "remove the name",
                            Span::new(n.span.start, vs.start),
                        ));
                }
            }
            ArgTo::Block => {
                let slot = (0..sig.params.len()).rev().find(|k| {
                    given[*k].is_none() && matches!(self.t.shallow(&sig.params[*k].ty), Ty::Fn(_))
                });
                if let (Some(slot), None) = (slot, trailing) {
                    given[slot] = Some(a.value);
                    placed = true;
                    d = d.with_label("this goes in a `{ }` block after the `( )`");
                    let m = self.m(self.ctx.file);
                    if let (Some(end), Expr::Closure { .. }) = (call_end, m.expr(a.value)) {
                        let cut = if i > 0 {
                            Span::new(self.span(args[i - 1].value).end, vs.end)
                        } else if let Some(next) = args.get(1) {
                            let ns = next.name.as_ref().map_or(self.span(next.value), |x| x.span);
                            Span::new(n.span.start, ns.start)
                        } else {
                            Span::new(n.span.start, vs.end)
                        };
                        let block = self.snippet(vs).to_string();
                        d = d.with_fix(Fix {
                            title: "move it into a block after the call".into(),
                            confidence: Confidence::Medium,
                            edits: vec![
                                Edit {
                                    span: cut,
                                    insert: String::new(),
                                },
                                Edit {
                                    span: Span::at(end),
                                    insert: format!(" {block}"),
                                },
                            ],
                        });
                    }
                }
            }
            ArgTo::NotEnabled => {
                if let Some(slot) = sig.params.iter().position(|p| p.name == "enabled")
                    && free(slot, given)
                {
                    let text = self.snippet(vs).trim().to_string();
                    let flipped = match text.as_str() {
                        "true" => "false".to_string(),
                        "false" => "true".to_string(),
                        t if t
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '.' || c == '_') =>
                        {
                            format!("!{t}")
                        }
                        t => format!("!({t})"),
                    };
                    // The value is checked as a `Bool`; `enabled:` takes one.
                    given[slot] = Some(a.value);
                    placed = true;
                    d = d.with_label("Twila says `enabled:`").with_fix(replace(
                        format!("use `enabled: {flipped}`"),
                        Span::new(n.span.start, vs.end),
                        format!("enabled: {flipped}"),
                        Confidence::Medium,
                    ));
                }
            }
            ArgTo::Nothing => {}
        }
        if !placed {
            d = d.with_label("not one of its arguments");
            self.infer(a.value);
        }
        self.report(d);
        true
    }

    /// `try`/`catch` for calls that can fail, `await` for async ones (E03xx).
    fn effects(&mut self, sig: &Sig, pending: Pending, span: Span) {
        let body = self.ctx.body.clone();
        let mut need_await = false;
        if sig.is_async {
            if pending.await_.is_none() {
                need_await = true;
            } else if !body.can_await {
                self.await_outside(span, &body);
            }
        } else if let Some(at) = pending.await_ {
            // Not ours: leave it for `Expr::Await` to report.
            self.pending.await_ = Some(at);
        }
        let mut need_handle = false;
        if let Some(err) = &sig.err {
            if pending.catch {
                self.caught = Some(err.clone());
            } else if pending.try_.is_some() {
                match &body.err {
                    None => self.try_cant_fail(span, err, &body),
                    Some(f) if !self.t.try_unify(f, err) => {
                        let (a, b) = (self.show(err), self.show(f));
                        let what = body.what.clone();
                        self.report(
                            Diagnostic::error(
                                "E0305",
                                format!("`try` passes up a `{a}`, but {what} fails with `{b}`"),
                                span,
                            )
                            .with_label(format!("this can fail with `{a}`"))
                            .with_note(format!(
                                "handle it here with `catch`, or mark {what} with `! {a}`"
                            )),
                        );
                    }
                    _ => {}
                }
            } else {
                need_handle = true;
            }
        } else {
            if pending.try_.is_some() {
                self.pending.try_ = pending.try_;
            }
            if pending.catch {
                self.pending.catch = true;
            }
        }
        if need_handle {
            self.unhandled(sig, span, need_await, &body);
        } else if need_await {
            let text = format!("`{}`", self.snippet(span));
            self.missing_await(span, &text, &body);
        }
    }

    /// E0301: `what` takes time but isn't awaited.
    fn missing_await(&mut self, span: Span, what: &str, body: &Body) {
        let message = format!("{what} takes time, so it needs `await`");
        let mut fix = Fix::insert("add `await`", span.start, "await ");
        if !body.can_await {
            match self.sig_edit(body, true, None) {
                Some(edit) => fix.edits.push(edit),
                None => {
                    self.report(
                        Diagnostic::error("E0301", message, span)
                            .with_label("this is `async`")
                            .with_note(format!(
                                "{} can't wait; call it from a handler like `on appear` or a button",
                                body.what
                            )),
                    );
                    return;
                }
            }
        }
        self.report(
            Diagnostic::error("E0301", message, span)
                .with_label("this is `async`")
                .with_fix(fix),
        );
    }

    /// An edit to the current `fn`'s signature adding `async` and/or `! err`.
    fn sig_edit(&self, body: &Body, add_async: bool, err: Option<&str>) -> Option<Edit> {
        let fn_span = body.fn_span?;
        let file = &self.p.files[self.ctx.file.index()];
        let root = file.parse.syntax();
        let node = root.descendants().find(|n| {
            n.kind() == SyntaxKind::FN_DECL && u32::from(n.text_range().end()) == fn_span.end
        })?;
        let params = node
            .children()
            .find(|c| c.kind() == SyntaxKind::PARAM_LIST)?;
        let sig = node.children().find(|c| c.kind() == SyntaxKind::FN_SIG);
        let mut insert = String::new();
        if add_async {
            insert.push_str(" async");
        }
        let at = match (&sig, err) {
            (Some(s), Some(e)) if !add_async => {
                insert.push_str(&format!(" ! {e}"));
                let end: u32 = s.text_range().end().into();
                let text = &file.text[..end as usize];
                end - (text.len() - text.trim_end().len()) as u32
            }
            // `async` goes after the parameters and `! E` at the end of the
            // signature: two edits, so only the simple cases get a fix.
            (Some(_), Some(_)) => return None,
            (Some(_), None) => params.text_range().end().into(),
            (None, e) => {
                if let Some(e) = e {
                    insert.push_str(&format!(" ! {e}"));
                }
                params.text_range().end().into()
            }
        };
        Some(Edit {
            span: Span::at(at),
            insert,
        })
    }

    fn await_outside(&mut self, span: Span, body: &Body) {
        let at = Span::new(span.start.saturating_sub(6), span.start);
        let mut d = Diagnostic::error(
            "E0304",
            format!(
                "`await` only works in an `async` fn or a handler, and {} isn't one",
                body.what
            ),
            at,
        )
        .with_label("this waits");
        match self.sig_edit(body, true, None) {
            Some(edit) => {
                d = d.with_fix(Fix {
                    title: "make it `async`".into(),
                    confidence: Confidence::Medium,
                    edits: vec![edit],
                })
            }
            None => {
                d = d.with_note(
                    "start the work from a handler, like `on appear { }` or a button's `{ }`",
                )
            }
        }
        self.report(d);
    }

    /// E0303 for `throw`: the function it's in says it can't fail.
    fn throw_cant_fail(&mut self, span: Span, err: &Ty, body: &Body) {
        let named = matches!(self.t.resolve(err), Ty::Named(..));
        let e = self.show(err);
        let what = body.what.clone();
        let mut d = Diagnostic::error(
            "E0303",
            format!("`throw` fails {what}, but {what} can't fail"),
            Span::new(span.start, span.start + 5),
        )
        .with_label(if named {
            format!("this fails with `{e}`")
        } else {
            "this fails".to_string()
        });
        match self.sig_edit(body, false, Some(&e)).filter(|_| named) {
            Some(edit) => {
                d = d.with_fix(Fix {
                    title: format!("mark {what} as failing with `{e}`"),
                    confidence: Confidence::Medium,
                    edits: vec![edit],
                })
            }
            None => d = d.with_note("`throw` goes in a function that says how it fails: `fn load() -> Feed ! LoadError`"),
        }
        self.report(d);
    }

    fn try_cant_fail(&mut self, span: Span, err: &Ty, body: &Body) {
        let e = self.show(err);
        let what = body.what.clone();
        let mut d = Diagnostic::error(
            "E0303",
            format!("`try` passes the failure up, but {what} can't fail"),
            span,
        )
        .with_label(format!("this can fail with `{e}`"));
        match self.sig_edit(body, false, Some(&e)) {
            Some(edit) => {
                d = d.with_fix(Fix {
                    title: format!("mark {what} as failing with `{e}`"),
                    confidence: Confidence::Medium,
                    edits: vec![edit],
                })
            }
            None => d = d.with_note("nothing called this, so there's no one to pass it to: use `catch` to handle it here"),
        }
        self.report(d);
    }

    /// E0302 (docs/04 §1).
    fn unhandled(&mut self, sig: &Sig, span: Span, need_await: bool, body: &Body) {
        let e = sig.err.as_ref().map(|t| self.show(t)).unwrap_or_default();
        let text = self.snippet(span).to_string();
        let mut d = Diagnostic::error(
            "E0302",
            format!("`{text}` can fail with `{e}`, but nothing handles that"),
            span,
        )
        .with_label(format!("can fail with {e}"));
        let prefix = if need_await { "try await " } else { "try " };
        let fails_same = body.err.as_ref().is_some_and(|f| {
            let f = f.clone();
            let err = sig.err.clone().unwrap();
            self.t.try_unify(&f, &err)
        });
        if need_await && !body.can_await && body.fn_span.is_none() {
            d = d.with_note(format!(
                "{} can't wait; call it from a handler like `on appear` or a button",
                body.what
            ));
            self.report(d);
            return;
        }
        if fails_same {
            d = d.with_fix(Fix::insert(
                "pass it to the caller with `try`",
                span.start,
                prefix,
            ));
        } else if body.err.is_none()
            && body.ret == Ty::Unit
            && matches!(body.kind, BodyKind::Handler | BodyKind::Fn | BodyKind::Test)
        {
            // `catch { return }` compiles anywhere with no result.
            let mut fix = Fix::insert("handle it here and stop", span.end, " catch { return }");
            if need_await {
                fix.edits.push(Edit {
                    span: Span::at(span.start),
                    insert: "await ".into(),
                });
                if !body.can_await
                    && let Some(edit) = self.sig_edit(body, true, None)
                {
                    fix.edits.push(edit);
                }
            }
            fix.confidence = Confidence::Medium;
            d = d.with_fix(fix);
            if body.fn_span.is_some() {
                let what = body.what.clone();
                d = d.with_note(format!(
                    "or pass it to the caller: mark {what} with `! {e}` and write `{prefix}{text}`"
                ));
            }
        } else if body.fn_span.is_some() {
            let what = body.what.clone();
            d = d.with_note(format!("handle it here with `catch`, or mark {what} with `! {e}` and write `{prefix}{text}`"));
        } else {
            d = d.with_note("handle it here with `catch e { ... }`");
        }
        self.report(d);
    }
}

// The HIR names its member struct `Member`; this alias avoids the clash.
use twila_hir::hir::Member as Member_;

impl Std {
    fn index(p: &Program, file: FileId) -> Std {
        let mut types = HashMap::new();
        let mut modules = HashMap::new();
        for (i, item) in p.files[file.index()].module.items.iter().enumerate() {
            let Some(name) = &item.name else { continue };
            let d = Def {
                file,
                item: ItemId(i as u32),
            };
            match &item.kind {
                ItemKind::Interface(_) | ItemKind::Adt(_) => {
                    types.insert(name.text.clone(), d);
                }
                ItemKind::Extern(_) => {
                    modules.insert(name.text.clone(), d);
                }
                _ => {}
            }
        }
        let t = |n: &str| {
            *types
                .get(n)
                .unwrap_or_else(|| panic!("std/core.twl has no `{n}`"))
        };
        Std {
            file,
            int: t("Int"),
            float: t("Float"),
            bool_: t("Bool"),
            string: t("String"),
            list: t("List"),
            map: t("Map"),
            set: t("Set"),
            range: t("Range"),
            point: t("Point"),
            view: t("View"),
            binding: t("Binding"),
            money: t("Money"),
            color: t("Color"),
            input: t("Input"),
            view_args: t("ViewArgs"),
            open: vec![t("TextStyle"), t("ButtonStyle"), t("Color")],
            entities: vec![t("Sprite"), t("Shape"), t("Particles"), t("Timer")],
            types,
            modules,
        }
    }
}

fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn is_number_literal(m: &Module, e: ExprId) -> bool {
    match m.expr(e) {
        Expr::Literal(Literal::Int(_) | Literal::Float(_)) => true,
        Expr::Unary {
            op: UnOp::Neg,
            expr,
        } => is_number_literal(m, *expr),
        Expr::Binary { lhs, rhs, .. } => is_number_literal(m, *lhs) && is_number_literal(m, *rhs),
        _ => false,
    }
}

/// `"1"` → `1`, for "remove the quotes" fixes.
fn numeric_literal(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.is_empty() && inner.parse::<f64>().is_ok() && !inner.contains(char::is_whitespace))
        .then(|| inner.to_string())
}

/// The value of the theme's `space` or `radius` token `name`, in any user
/// file of `p`.
pub fn theme_number(p: &Program, std: FileId, name: &str) -> Option<f64> {
    p.files
        .iter()
        .enumerate()
        .filter(|(i, _)| FileId(*i as u32) != std)
        .flat_map(|(_, f)| f.module.items.iter())
        .filter_map(|it| match &it.kind {
            ItemKind::Theme(tokens) => Some(tokens),
            _ => None,
        })
        .flatten()
        .find(|t| t.name.text == name && matches!(t.kind.text.as_str(), "space" | "radius"))
        .and_then(|t| t.values.first()?.parse().ok())
}
