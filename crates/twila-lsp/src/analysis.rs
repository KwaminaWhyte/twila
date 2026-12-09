//! What each name in a checked file refers to, and the questions an editor
//! asks about it: hover, definition, references, rename and completion.
//!
//! Everything works from the checker's output ([`Checked`]): the HIR with
//! every name resolved, and the type of every expression. A declaration is
//! known by where its name is written ([`Target`]), so the same declaration
//! seen from two programs (a model file two apps share) is one target.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use twila_diagnostics::Span;
use twila_hir::hir::*;
use twila_hir::prelude::{self, BuiltinKind, Only};
use twila_types::{Checked, Ty};

/// A declaration, by where its name is written.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub path: PathBuf,
    pub span: Span,
}

impl Target {
    /// In `std/core.twl`: the built-ins can't be renamed or opened.
    pub fn is_std(&self) -> bool {
        self.path == Path::new(twila_types::STD_PATH)
    }
}

/// One name in a file and what it refers to.
#[derive(Clone, Debug)]
pub struct Occ {
    pub span: Span,
    pub target: Target,
    /// The value's type there, when it has one.
    pub ty: Option<Ty>,
    /// The quoted path of a `use "./file"`: goes to the file, renames
    /// nothing.
    pub import: bool,
}

/// A declaration found by name.
#[derive(Clone, Copy)]
pub enum Decl<'a> {
    Item(FileId, ItemId),
    Field(FileId, &'a Field),
    Case(FileId, &'a Case),
    Method(FileId, &'a Method),
    Local(FileId, LocalId),
    UiMember(FileId, &'a Member),
}

/// The completion kinds of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Method = 2,
    Function = 3,
    Field = 5,
    Variable = 6,
    Class = 7,
    Interface = 8,
    Module = 9,
    Property = 10,
    Enum = 13,
    Keyword = 14,
    EnumMember = 20,
    Constant = 21,
    Struct = 22,
}

/// A completion: what to show and how.
#[derive(Clone, Debug)]
pub struct Completion {
    pub label: String,
    pub kind: Kind,
    pub detail: String,
    /// Text to insert, when not the label.
    pub insert: Option<String>,
}

/// Keywords offered where a name can go.
pub const KEYWORDS: &[&str] = &[
    "let",
    "var",
    "fn",
    "if",
    "else",
    "match",
    "for",
    "in",
    "while",
    "return",
    "try",
    "catch",
    "await",
    "async",
    "background",
    "go",
    "replace",
    "back",
    "fail",
    "true",
    "false",
    "none",
    "it",
    "self",
    "app",
    "state",
    "stored",
    "derived",
    "view",
    "on",
    "use",
    "pub",
    "type",
    "enum",
    "entity",
    "interface",
    "screen",
    "component",
    "game",
    "test",
    "theme",
];

/// A file of a checked program, and questions about its names.
pub struct Analysis<'a> {
    pub c: &'a Checked,
    pub file: FileId,
}

/// `on_` is the `on:` argument (std/core.twl's convention).
fn bare(name: &str) -> &str {
    name.strip_suffix('_').unwrap_or(name)
}

impl<'a> Analysis<'a> {
    /// The file at `path` in `c`, if `c` loaded it.
    pub fn of(c: &'a Checked, path: &Path) -> Option<Analysis<'a>> {
        let i = c.program.files.iter().position(|f| f.path == path)?;
        Some(Analysis {
            c,
            file: FileId(i as u32),
        })
    }

    fn m(&self, f: FileId) -> &'a Module {
        &self.c.program.files[f.index()].module
    }

    fn path(&self, f: FileId) -> &'a PathBuf {
        &self.c.program.files[f.index()].path
    }

    pub fn text(&self) -> &'a str {
        &self.c.program.files[self.file.index()].text
    }

    fn ty(&self, e: ExprId) -> Option<Ty> {
        self.c
            .expr_tys
            .get(&(self.file, e))
            .filter(|t| known(t))
            .cloned()
    }

    // ---------------------------------------------------------- declarations

    pub fn target(&self, d: Decl<'_>) -> Option<Target> {
        let (file, span) = match d {
            Decl::Item(f, i) => (f, self.m(f).item(i).name.as_ref()?.span),
            Decl::Field(f, x) => (f, x.name.span),
            Decl::Case(f, x) => (f, x.name.span),
            Decl::Method(f, x) => (f, x.name.span),
            Decl::Local(f, l) => (f, self.m(f).local(l).name.span),
            Decl::UiMember(f, x) => (f, x.kind.name()?.span),
        };
        Some(Target {
            path: self.path(file).clone(),
            span,
        })
    }

    fn name_of(&self, d: Decl<'_>) -> String {
        match d {
            Decl::Item(f, i) => self
                .m(f)
                .item(i)
                .name
                .as_ref()
                .map(|n| n.text.clone())
                .unwrap_or_default(),
            Decl::Field(_, x) => bare(&x.name.text).to_string(),
            Decl::Case(_, x) => x.name.text.clone(),
            Decl::Method(_, x) => x.name.text.clone(),
            Decl::Local(f, l) => bare(&self.m(f).local(l).name.text).to_string(),
            Decl::UiMember(_, x) => x.kind.name().map(|n| n.text.clone()).unwrap_or_default(),
        }
    }

    fn kind_of(&self, d: Decl<'_>) -> Kind {
        match d {
            Decl::Item(f, i) => match &self.m(f).item(i).kind {
                ItemKind::Fn(_) => Kind::Function,
                ItemKind::Const { .. } => Kind::Constant,
                ItemKind::Adt(a) if a.kind == AdtKind::Enum => Kind::Enum,
                ItemKind::Adt(_) => Kind::Struct,
                ItemKind::Interface(_) => Kind::Interface,
                ItemKind::Extern(_) | ItemKind::Use(_) => Kind::Module,
                ItemKind::Ui(_) => Kind::Class,
                ItemKind::Theme(_) | ItemKind::Test(..) => Kind::Constant,
            },
            Decl::Field(..) => Kind::Field,
            Decl::Case(..) => Kind::EnumMember,
            Decl::Method(..) => Kind::Method,
            Decl::Local(..) => Kind::Variable,
            Decl::UiMember(_, m) => match m.kind {
                MemberKind::Fn(_) => Kind::Method,
                _ => Kind::Field,
            },
        }
    }

    fn completion(&self, d: Decl<'_>) -> Option<Completion> {
        let label = self.name_of(d);
        if label.is_empty() {
            return None;
        }
        let detail = self
            .target(d)
            .map(|t| self.def_line(&t))
            .unwrap_or_default();
        Some(Completion {
            label,
            kind: self.kind_of(d),
            detail,
            insert: None,
        })
    }

    /// The file a target sits in, in this program.
    fn file_of(&self, t: &Target) -> Option<FileId> {
        self.c
            .program
            .files
            .iter()
            .position(|f| f.path == t.path)
            .map(|i| FileId(i as u32))
    }

    /// The line that declares `t`, as written (a `{` and a trailing
    /// comment left off).
    pub fn def_line(&self, t: &Target) -> String {
        let Some(f) = self.file_of(t) else {
            return String::new();
        };
        let text = &self.c.program.files[f.index()].text;
        let at = t.span.start as usize;
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let line = &text[start..end];
        let line = match comment_start(line) {
            Some(i) => &line[..i],
            None => line,
        };
        line.trim().trim_end_matches('{').trim_end().to_string()
    }

    /// The comment written above `t`'s line (and after it on the line).
    pub fn doc(&self, t: &Target) -> String {
        let Some(f) = self.file_of(t) else {
            return String::new();
        };
        let text = &self.c.program.files[f.index()].text;
        let at = t.span.start as usize;
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let mut lines: Vec<&str> = Vec::new();
        let mut end = start;
        while end > 0 {
            let prev_start = text[..end - 1].rfind('\n').map_or(0, |i| i + 1);
            let line = text[prev_start..end - 1].trim();
            let Some(c) = line.strip_prefix("//") else {
                break;
            };
            lines.push(c.trim_start_matches('/').trim());
            end = prev_start;
        }
        lines.reverse();
        let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let own = &text[start..line_end];
        if let Some(i) = comment_start(own) {
            lines.push(own[i..].trim_start_matches('/').trim());
        }
        lines.join("\n")
    }

    // ---------------------------------------------------------- the std file

    /// A top-level item of `std/core.twl` by name.
    fn std_item(&self, name: &str) -> Option<ItemId> {
        self.m(self.c.std)
            .items
            .iter()
            .position(|i| {
                i.name.as_ref().is_some_and(|n| n.text == name)
                    && !matches!(i.kind, ItemKind::Use(_))
            })
            .map(|i| ItemId(i as u32))
    }

    /// The functions of `extern module name` in `std/core.twl`.
    fn std_module(&self, name: &str) -> &'a [Method] {
        let std = self.c.std;
        match self.std_item(name).map(|i| &self.m(std).item(i).kind) {
            Some(ItemKind::Extern(e)) => &e.fns,
            _ => &[],
        }
    }

    fn builtin(&self, b: &prelude::Builtin) -> Option<Decl<'a>> {
        let std = self.c.std;
        let in_module = |module: &str| {
            self.std_module(module)
                .iter()
                .find(|m| m.name.text == b.name)
                .map(|m| Decl::Method(std, m))
        };
        match b.kind {
            BuiltinKind::View => in_module("views"),
            BuiltinKind::Function | BuiltinKind::Value => in_module("global"),
            BuiltinKind::Type | BuiltinKind::TypeAndView => self
                .std_item(b.name)
                .or_else(|| self.std_item(&b.name.to_lowercase()))
                .map(|i| Decl::Item(std, i)),
        }
    }

    // ---------------------------------------------------------- resolution

    pub fn res(&self, res: &Res) -> Option<Decl<'a>> {
        match res {
            Res::Local(l) => Some(Decl::Local(self.file, *l)),
            Res::Item(f, i) => Some(Decl::Item(*f, *i)),
            Res::UiMember(f, i, r) => {
                let ItemKind::Ui(ui) = &self.m(*f).item(*i).kind else {
                    return None;
                };
                match r {
                    MemberRef::Param(n) => {
                        ui.params.get(*n as usize).map(|p| Decl::Local(*f, p.local))
                    }
                    MemberRef::Member(n) => {
                        ui.members.get(*n as usize).map(|m| Decl::UiMember(*f, m))
                    }
                }
            }
            Res::AdtMember(f, i, name) => self
                .members_of_item(*f, *i)
                .into_iter()
                .find(|(n, _)| n == name)
                .map(|(_, d)| d),
            Res::Module(name) => self.std_item(name).map(|i| Decl::Item(self.c.std, i)),
            Res::Builtin(b) => self.builtin(b),
            Res::Generic(_) | Res::Error => None,
        }
    }

    /// The fields, cases, methods and members a value of item `i` has.
    fn members_of_item(&self, f: FileId, i: ItemId) -> Vec<(String, Decl<'a>)> {
        let mut out = Vec::new();
        match &self.m(f).item(i).kind {
            ItemKind::Adt(a) => {
                out.extend(a.fields.iter().map(|x| Decl::Field(f, x)));
                out.extend(a.cases.iter().map(|x| Decl::Case(f, x)));
                out.extend(a.methods.iter().map(|x| Decl::Method(f, x)));
            }
            ItemKind::Interface(x) => {
                out.extend(x.fields.iter().map(|x| Decl::Field(f, x)));
                out.extend(x.fns.iter().map(|x| Decl::Method(f, x)));
            }
            ItemKind::Extern(x) => out.extend(x.fns.iter().map(|x| Decl::Method(f, x))),
            ItemKind::Ui(ui) => {
                out.extend(ui.params.iter().map(|p| Decl::Local(f, p.local)));
                out.extend(
                    ui.members
                        .iter()
                        .filter(|m| m.kind.name().is_some())
                        .map(|m| Decl::UiMember(f, m)),
                );
            }
            _ => {}
        }
        out.into_iter().map(|d| (self.name_of(d), d)).collect()
    }

    /// What follows a `.` after a value of type `t`.
    pub fn members(&self, t: &Ty) -> Vec<(String, Decl<'a>)> {
        match t {
            Ty::Optional(t) => self.members(t),
            Ty::Named(d, _) => self
                .members_of_item(d.file, d.item)
                .into_iter()
                .filter(|(_, x)| !matches!(x, Decl::Case(..)))
                .collect(),
            Ty::TypeValue(d) => {
                let item = self.m(d.file).item(d.item);
                match &item.kind {
                    ItemKind::Adt(a) if a.stored => match self.std_item("Table") {
                        Some(t) => self.members_of_item(self.c.std, t),
                        None => Vec::new(),
                    },
                    ItemKind::Adt(a) => a
                        .cases
                        .iter()
                        .map(|c| (c.name.text.clone(), Decl::Case(d.file, c)))
                        .collect(),
                    _ if d.file == self.c.std => {
                        let module = item
                            .name
                            .as_ref()
                            .map(|n| n.text.to_lowercase())
                            .unwrap_or_default();
                        self.std_module(&module)
                            .iter()
                            .filter(|m| m.name.text != "init")
                            .map(|m| (m.name.text.clone(), Decl::Method(self.c.std, m)))
                            .collect()
                    }
                    _ => Vec::new(),
                }
            }
            Ty::Module(d) => self
                .members_of_item(d.file, d.item)
                .into_iter()
                .filter(|(n, _)| n != "init")
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The cases a `.case` of type `t` can be.
    fn cases(&self, t: &Ty) -> Vec<(String, Decl<'a>)> {
        match t {
            Ty::Optional(t) => self.cases(t),
            Ty::Named(d, _) => match &self.m(d.file).item(d.item).kind {
                ItemKind::Adt(a) if a.kind == AdtKind::Enum => a
                    .cases
                    .iter()
                    .map(|c| (c.name.text.clone(), Decl::Case(d.file, c)))
                    .collect(),
                _ => Vec::new(),
            },
            // A key path: `sum(.price)` names a field of each item.
            Ty::Fn(f) if f.params.len() == 1 => self.members(&f.params[0]),
            _ => Vec::new(),
        }
    }

    /// The app `app.x` reads: the one in this file, or the program's only one.
    fn app(&self) -> Option<(FileId, ItemId)> {
        let apps = |f: usize| {
            self.c.program.files[f]
                .module
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| matches!(&i.kind, ItemKind::Ui(u) if u.kind == UiKind::App))
                .map(move |(i, _)| (FileId(f as u32), ItemId(i as u32)))
        };
        if let Some(a) = apps(self.file.index()).next() {
            return Some(a);
        }
        let mut all = (0..self.c.program.files.len()).flat_map(apps);
        let first = all.next()?;
        all.next().is_none().then_some(first)
    }

    /// The members of what's before a `.`.
    fn members_of_expr(&self, base: ExprId) -> Vec<(String, Decl<'a>)> {
        if matches!(self.m(self.file).expr(base), Expr::AppRef) {
            return match self.app() {
                Some((f, i)) => self.members_of_item(f, i),
                None => Vec::new(),
            };
        }
        self.c
            .expr_tys
            .get(&(self.file, base))
            .map(|t| self.members(t))
            .unwrap_or_default()
    }

    /// The type a `.case` has, or was expected to have.
    fn implicit_ty(&self, e: ExprId) -> Option<Ty> {
        self.ty(e).or_else(|| {
            self.c
                .implicit_tys
                .get(&(self.file, e))
                .filter(|t| known(t))
                .cloned()
        })
    }

    /// The parameters of what a call calls, by name, and whether it's a view
    /// (so it takes `ViewArgs` too).
    fn params_of_callee(&self, callee: ExprId) -> Option<(Vec<(String, Decl<'a>)>, bool)> {
        let m = self.m(self.file);
        let decl = match m.expr(callee) {
            Expr::Name { res, .. } => self.res(res)?,
            Expr::Field { base, name, .. } => {
                self.members_of_expr(*base)
                    .into_iter()
                    .find(|(n, _)| *n == name.text)?
                    .1
            }
            _ => return None,
        };
        let from_fn = |f: FileId, func: &'a Function| {
            func.params
                .iter()
                .map(|p| Decl::Local(f, p.local))
                .map(|d| (self.name_of(d), d))
                .collect::<Vec<_>>()
        };
        Some(match decl {
            Decl::Method(f, x) => {
                let view =
                    f == self.c.std && self.std_module("views").iter().any(|v| std::ptr::eq(v, x));
                (from_fn(f, &x.func), view)
            }
            Decl::UiMember(
                f,
                Member {
                    kind: MemberKind::Fn(x),
                    ..
                },
            ) => (from_fn(f, &x.func), false),
            Decl::Item(f, i) => match &self.m(f).item(i).kind {
                ItemKind::Fn(func) => (from_fn(f, func), false),
                ItemKind::Ui(ui) => (
                    ui.params
                        .iter()
                        .map(|p| Decl::Local(f, p.local))
                        .map(|d| (self.name_of(d), d))
                        .collect(),
                    ui.kind == UiKind::Component,
                ),
                ItemKind::Adt(a) if a.kind != AdtKind::Enum => (
                    a.fields
                        .iter()
                        .map(|x| (bare(&x.name.text).to_string(), Decl::Field(f, x)))
                        .collect(),
                    false,
                ),
                _ => return None,
            },
            _ => return None,
        })
    }

    // ---------------------------------------------------------- occurrences

    /// Every name in the file and what it refers to.
    pub fn occurrences(&self) -> Vec<Occ> {
        let mut out = Vec::new();
        let file = self.file;
        let m = self.m(file);
        let mut push = |this: &Self, span: Span, d: Option<Decl<'a>>, ty: Option<Ty>| {
            if let Some(target) = d.and_then(|d| this.target(d))
                && span.end > span.start
            {
                out.push(Occ {
                    span,
                    target,
                    ty,
                    import: false,
                });
            }
        };
        for (i, item) in m.items.iter().enumerate() {
            let id = ItemId(i as u32);
            if let Some(n) = &item.name {
                push(self, n.span, Some(Decl::Item(file, id)), None);
            }
            match &item.kind {
                ItemKind::Use(Use {
                    target:
                        UseTarget::File {
                            names,
                            file: Some(f),
                            ..
                        },
                }) => {
                    for n in names {
                        let found = self.m(*f).items.iter().position(|it| {
                            it.name.as_ref().is_some_and(|x| x.text == n.text)
                                && !matches!(it.kind, ItemKind::Use(_))
                        });
                        let d = found.map(|i| Decl::Item(*f, ItemId(i as u32)));
                        push(self, n.span, d, None);
                    }
                }
                ItemKind::Adt(a) => {
                    for x in &a.fields {
                        push(self, x.name.span, Some(Decl::Field(file, x)), None);
                    }
                    for x in &a.cases {
                        push(self, x.name.span, Some(Decl::Case(file, x)), None);
                    }
                    for x in &a.methods {
                        push(self, x.name.span, Some(Decl::Method(file, x)), None);
                    }
                }
                ItemKind::Interface(x) => {
                    for f in &x.fields {
                        push(self, f.name.span, Some(Decl::Field(file, f)), None);
                    }
                    for f in &x.fns {
                        push(self, f.name.span, Some(Decl::Method(file, f)), None);
                    }
                }
                ItemKind::Extern(x) => {
                    for f in &x.fns {
                        push(self, f.name.span, Some(Decl::Method(file, f)), None);
                    }
                }
                ItemKind::Ui(ui) => {
                    for mem in &ui.members {
                        if let Some(n) = mem.kind.name() {
                            push(self, n.span, Some(Decl::UiMember(file, mem)), None);
                        }
                        if let MemberKind::Start(r) = &mem.kind {
                            self.screen_ref(r, &mut push);
                        }
                    }
                }
                _ => {}
            }
        }
        for (l, local) in m.locals.iter().enumerate() {
            let id = LocalId(l as u32);
            if local.name.text != "it" {
                let ty = self
                    .c
                    .local_tys
                    .get(&(file, id))
                    .filter(|t| known(t))
                    .cloned();
                push(self, local.name.span, Some(Decl::Local(file, id)), ty);
            }
        }
        for t in &m.types {
            if let TypeRef::Path { path, res, .. } = t
                && let Some(last) = path.last()
            {
                push(self, last.span, self.res(res), None);
            }
        }
        for (e, expr) in m.exprs.iter().enumerate() {
            let e = ExprId(e as u32);
            match expr {
                Expr::Name { name, res } if name.text != "it" => {
                    push(self, name.span, self.res(res), self.ty(e));
                }
                Expr::Field { base, name, .. } => {
                    let d = self
                        .members_of_expr(*base)
                        .into_iter()
                        .find(|(n, _)| *n == name.text)
                        .map(|(_, d)| d);
                    push(self, name.span, d, self.ty(e));
                }
                Expr::ImplicitMember(name) => {
                    let d = self.implicit_ty(e).and_then(|t| {
                        self.cases(&t)
                            .into_iter()
                            .find(|(n, _)| *n == name.text)
                            .map(|(_, d)| d)
                    });
                    push(self, name.span, d, None);
                }
                Expr::Call { callee, args, .. } => {
                    if args.iter().any(|a| a.name.is_some())
                        && let Some((params, _)) = self.params_of_callee(*callee)
                    {
                        for a in args {
                            if let Some(n) = &a.name {
                                let d = params.iter().find(|(p, _)| *p == n.text).map(|(_, d)| *d);
                                push(self, n.span, d, None);
                            }
                        }
                    }
                }
                Expr::Go(r, _) | Expr::Replace(r) | Expr::Back(Some(r)) => {
                    self.screen_ref(r, &mut push);
                }
                Expr::Match { scrutinee, arms } => {
                    let cases = self
                        .c
                        .expr_tys
                        .get(&(file, *scrutinee))
                        .map(|t| self.cases(t))
                        .unwrap_or_default();
                    for p in arms.iter().flat_map(|a| &a.pats) {
                        if let Pat::Case { name, .. } = m.pat(*p) {
                            let d = cases.iter().find(|(n, _)| *n == name.text).map(|(_, d)| *d);
                            push(self, name.span, d, None);
                        }
                    }
                }
                _ => {}
            }
        }
        // `use "./models"`: the quoted path goes to the file.
        for item in &m.items {
            if let ItemKind::Use(Use {
                target:
                    UseTarget::File {
                        path_span,
                        file: Some(f),
                        ..
                    },
            }) = &item.kind
            {
                out.push(Occ {
                    span: *path_span,
                    target: Target {
                        path: self.path(*f).clone(),
                        span: Span::at(0),
                    },
                    ty: None,
                    import: true,
                });
            }
        }
        out
    }

    fn screen_ref(
        &self,
        r: &'a ScreenRef,
        push: &mut impl FnMut(&Self, Span, Option<Decl<'a>>, Option<Ty>),
    ) {
        let d = self.res(&r.res);
        push(self, r.name.span, d, None);
        if let Some(Decl::Item(f, i)) = d
            && let ItemKind::Ui(ui) = &self.m(f).item(i).kind
        {
            for a in &r.args {
                if let Some(n) = &a.name {
                    let p = ui
                        .params
                        .iter()
                        .map(|p| Decl::Local(f, p.local))
                        .find(|d| self.name_of(*d) == n.text);
                    push(self, n.span, p, None);
                }
            }
        }
    }

    /// The name at `offset`, the innermost if names nest.
    pub fn at(&self, offset: usize) -> Option<Occ> {
        let offset = offset as u32;
        self.occurrences()
            .into_iter()
            .filter(|o| o.span.start <= offset && offset <= o.span.end)
            .min_by_key(|o| (o.span.end - o.span.start, o.import))
    }

    /// Every place in this file that names `target`.
    pub fn references(&self, target: &Target) -> Vec<Span> {
        let mut spans: Vec<Span> = self
            .occurrences()
            .into_iter()
            .filter(|o| !o.import && o.target == *target)
            .map(|o| o.span)
            .collect();
        spans.sort_by_key(|s| (s.start, s.end));
        spans.dedup();
        spans
    }

    /// Hover text (Markdown) for the name at `offset`.
    pub fn hover(&self, offset: usize) -> Option<(Span, String)> {
        let o = self.at(offset)?;
        if o.import {
            return Some((o.span, format!("`{}`", o.target.path.display())));
        }
        let mut out = format!("```twila\n{}\n```", self.def_line(&o.target));
        // A declaration has no type where it's named (`state count = 0`):
        // take the one a use of it has.
        let ty = o.ty.clone().or_else(|| {
            self.occurrences()
                .into_iter()
                .find(|x| x.target == o.target && x.ty.is_some())
                .and_then(|x| x.ty)
        });
        if let Some(t) = ty.as_ref().filter(|t| {
            !matches!(
                t,
                Ty::Fn(_) | Ty::TypeValue(_) | Ty::Module(_) | Ty::Unit | Ty::Never
            )
        }) {
            out.push_str(&format!("\n\n`{}`", self.c.show(t)));
        }
        let doc = self.doc(&o.target);
        if !doc.is_empty() {
            out.push_str("\n\n");
            out.push_str(&doc);
        }
        Some((o.span, out))
    }

    // ---------------------------------------------------------- completion

    /// Completions where the name `placeholder` was put in at `at` (see
    /// the server: it tries a name where the cursor is).
    pub fn complete(&self, at: usize, placeholder: &str) -> Vec<Completion> {
        let at = at as u32;
        let m = self.m(self.file);
        let mut out: Vec<Completion> = Vec::new();
        let mut name_expr = None;
        for (e, expr) in m.exprs.iter().enumerate() {
            let e = ExprId(e as u32);
            match expr {
                Expr::Field { base, name, .. } if name.span.start == at => {
                    out.extend(
                        self.members_of_expr(*base)
                            .into_iter()
                            .filter_map(|(_, d)| self.completion(d)),
                    );
                    return dedup(out);
                }
                Expr::ImplicitMember(name) if name.span.start == at => {
                    if let Some(t) = self.implicit_ty(e) {
                        out.extend(
                            self.cases(&t)
                                .into_iter()
                                .filter_map(|(_, d)| self.completion(d)),
                        );
                    }
                    return dedup(out);
                }
                Expr::Name { name, .. } if name.span.start == at && name.text == placeholder => {
                    name_expr = Some(e);
                }
                _ => {}
            }
        }
        let Some(e) = name_expr else {
            // Where an item goes.
            out.extend(KEYWORDS.iter().map(|k| keyword(k)));
            return dedup(out);
        };
        out.extend(self.named_args(e));
        out.extend(self.scope(at));
        out.extend(KEYWORDS.iter().map(|k| keyword(k)));
        dedup(out)
    }

    /// `name:` for each parameter of the call `e` is an argument of.
    fn named_args(&self, e: ExprId) -> Vec<Completion> {
        let m = self.m(self.file);
        let Some((callee, args)) = m.exprs.iter().find_map(|x| match x {
            Expr::Call { callee, args, .. }
                if args.iter().any(|a| a.value == e && a.name.is_none()) =>
            {
                Some((*callee, args))
            }
            _ => None,
        }) else {
            return Vec::new();
        };
        let Some((mut params, view)) = self.params_of_callee(callee) else {
            return Vec::new();
        };
        if view && let Some(i) = self.std_item("ViewArgs") {
            params.extend(self.members_of_item(self.c.std, i));
        }
        let given: Vec<&str> = args
            .iter()
            .filter_map(|a| a.name.as_ref().map(|n| n.text.as_str()))
            .collect();
        params
            .into_iter()
            .filter(|(n, _)| !given.contains(&n.as_str()) && !n.starts_with('#'))
            .filter_map(|(n, d)| {
                let mut c = self.completion(d)?;
                c.label = format!("{n}:");
                c.kind = Kind::Property;
                c.insert = Some(format!("{n}: "));
                Some(c)
            })
            .collect()
    }

    /// The names that can be used at `at`.
    fn scope(&self, at: u32) -> Vec<Completion> {
        let file = self.file;
        let m = self.m(file);
        let inside = |s: Span| s.start <= at && at <= s.end;
        let mut decls: Vec<Decl<'a>> = Vec::new();

        // Locals of the blocks, loops, closures and arms around `at`.
        let mut parent: HashMap<ExprId, ExprId> = HashMap::new();
        for (e, expr) in m.exprs.iter().enumerate() {
            for c in expr.children() {
                parent.insert(c, ExprId(e as u32));
            }
        }
        let span = |e: ExprId| m.expr_spans[e.index()];
        for (e, expr) in m.exprs.iter().enumerate() {
            let e = ExprId(e as u32);
            let locals: Vec<LocalId> = match expr {
                Expr::Let { local, .. } => {
                    let before = span(e).end <= at;
                    let in_block = parent.get(&e).is_some_and(|p| inside(span(*p)));
                    if before && in_block {
                        vec![*local]
                    } else {
                        Vec::new()
                    }
                }
                Expr::For {
                    local,
                    second,
                    body,
                    ..
                } if inside(span(*body)) => std::iter::once(*local).chain(*second).collect(),
                Expr::Closure { params, body, .. } if inside(span(*body)) => params.clone(),
                Expr::Catch {
                    binding: Some(b),
                    handler,
                    ..
                } if inside(span(*handler)) => vec![*b],
                Expr::If {
                    cond: Cond::Let { local, .. },
                    then,
                    ..
                } if inside(span(*then)) => vec![*local],
                Expr::Match { arms, .. } => arms
                    .iter()
                    .filter(|a| inside(span(a.body)))
                    .flat_map(|a| &a.pats)
                    .flat_map(|p| match m.pat(*p) {
                        Pat::Case { subs, .. } => subs.iter().filter_map(|s| s.local).collect(),
                        _ => Vec::new(),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            decls.extend(locals.into_iter().map(|l| Decl::Local(file, l)));
        }

        // The item around `at`: its parameters, members, fields.
        let fn_params = |func: &'a Function| {
            let body = func.body.map(span);
            body.filter(|b| inside(*b))
                .map(|_| {
                    func.params
                        .iter()
                        .map(|p| Decl::Local(file, p.local))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        let mut in_test = false;
        let mut in_game = false;
        for (i, item) in m.items.iter().enumerate() {
            if !inside(item.span) {
                continue;
            }
            match &item.kind {
                ItemKind::Fn(func) => decls.extend(fn_params(func)),
                ItemKind::Adt(a) => {
                    decls.extend(
                        self.members_of_item(file, ItemId(i as u32))
                            .into_iter()
                            .map(|x| x.1),
                    );
                    for meth in &a.methods {
                        decls.extend(fn_params(&meth.func));
                    }
                }
                ItemKind::Ui(ui) => {
                    in_game = ui.kind == UiKind::Game;
                    decls.extend(
                        self.members_of_item(file, ItemId(i as u32))
                            .into_iter()
                            .map(|x| x.1),
                    );
                    for mem in &ui.members {
                        match &mem.kind {
                            MemberKind::Fn(meth) => decls.extend(fn_params(&meth.func)),
                            MemberKind::On { params, body, .. } if inside(span(*body)) => {
                                decls.extend(params.iter().map(|l| Decl::Local(file, *l)));
                            }
                            _ => {}
                        }
                    }
                }
                ItemKind::Test(..) => in_test = true,
                _ => {}
            }
        }

        // The file's items, and what it imports.
        let mut modules: Vec<String> = Vec::new();
        for (i, item) in m.items.iter().enumerate() {
            match &item.kind {
                ItemKind::Use(Use {
                    target: UseTarget::File { names, file: f, .. },
                }) => {
                    let Some(f) = f else { continue };
                    for n in names {
                        if let Some(j) = self.m(*f).items.iter().position(|it| {
                            it.name.as_ref().is_some_and(|x| x.text == n.text)
                                && !matches!(it.kind, ItemKind::Use(_))
                        }) {
                            decls.push(Decl::Item(*f, ItemId(j as u32)));
                        }
                    }
                }
                ItemKind::Use(Use {
                    target: UseTarget::Module(path),
                }) => {
                    if let Some(first) = path.first() {
                        modules.push(first.text.clone());
                        // `use http` brings in its types by name.
                        if let Some(sm) = prelude::std_module(&first.text) {
                            for t in sm.types {
                                if let Some(d) = self.builtin(t) {
                                    decls.push(d);
                                }
                            }
                        }
                    }
                }
                ItemKind::Test(..) | ItemKind::Theme(_) => {}
                _ if item.name.is_some() => decls.push(Decl::Item(file, ItemId(i as u32))),
                _ => {}
            }
        }

        let mut out: Vec<Completion> = decls
            .into_iter()
            .filter_map(|d| self.completion(d))
            .collect();
        for m in modules {
            out.push(Completion {
                label: m.clone(),
                kind: Kind::Module,
                detail: format!("use {m}"),
                insert: None,
            });
        }
        // Built-in types, views and functions.
        for (b, only) in prelude::PRELUDE {
            let ok = match only {
                Only::Everywhere => true,
                Only::Tests => in_test,
                Only::Games => in_game,
            };
            if !ok {
                continue;
            }
            let kind = match b.kind {
                BuiltinKind::View | BuiltinKind::TypeAndView => Kind::Class,
                BuiltinKind::Type => Kind::Interface,
                BuiltinKind::Function => Kind::Function,
                BuiltinKind::Value => Kind::Variable,
            };
            let detail = self
                .builtin(b)
                .and_then(|d| self.target(d))
                .map(|t| self.def_line(&t))
                .unwrap_or_default();
            out.push(Completion {
                label: b.name.to_string(),
                kind,
                detail,
                insert: None,
            });
        }
        out
    }

    /// The standard-library modules, for `use |`.
    pub fn std_modules() -> Vec<Completion> {
        prelude::STD
            .iter()
            .map(|m| Completion {
                label: m.name.to_string(),
                kind: Kind::Module,
                detail: format!("use {}", m.name),
                insert: None,
            })
            .collect()
    }
}

fn keyword(k: &str) -> Completion {
    Completion {
        label: k.to_string(),
        kind: Kind::Keyword,
        detail: String::new(),
        insert: None,
    }
}

fn dedup(mut v: Vec<Completion>) -> Vec<Completion> {
    let mut seen = std::collections::HashSet::new();
    v.retain(|c| seen.insert(c.label.clone()));
    v
}

/// A type worth showing: inferred, not an error.
fn known(t: &Ty) -> bool {
    !matches!(t, Ty::Error | Ty::Var(_)) && !t.has_vars()
}

/// Where a `//` comment starts on a line, outside strings.
fn comment_start(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'\\' if in_str => i += 1,
            b'/' if !in_str && b.get(i + 1) == Some(&b'/') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}
