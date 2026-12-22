//! CST → HIR, resolving every name on the way (one walk per body).
//!
//! Lookup order for a name in an expression: locals (innermost first), then
//! the fields and methods of the type whose method we're in, then the
//! parameters and members of the app/screen/component/game we're in, then
//! the file's items, then imports, then the prelude. Items, members and
//! fields can be used before the line that declares them; locals can't.

use std::collections::HashMap;

use twila_diagnostics::idioms;
use twila_diagnostics::{Confidence, Diagnostic, Edit, Fix, Span};
use twila_syntax::{SyntaxKind, SyntaxKind::*, SyntaxNode, SyntaxToken};

use crate::hir::*;
use crate::prelude::{self, Builtin, Only, PRELUDE};
use crate::{Index, ItemTag, Summary};
use twila_diagnostics::closest;

// ------------------------------------------------------------------ CST helpers

pub(crate) fn span_of(n: &SyntaxNode) -> Span {
    // Walk in from both ends, skipping trivia, instead of visiting every token.
    let range = n.text_range();
    let real = |t: &SyntaxToken| !t.kind().is_trivia() && t.kind() != NEWLINE;
    let inside = |t: &SyntaxToken| range.contains_range(t.text_range());
    let mut first = n.first_token();
    while let Some(t) = &first {
        if !inside(t) || real(t) {
            break;
        }
        first = t.next_token();
    }
    let mut last = n.last_token();
    while let Some(t) = &last {
        if !inside(t) || real(t) {
            break;
        }
        last = t.prev_token();
    }
    match (first, last) {
        (Some(f), Some(l)) if inside(&f) && inside(&l) && real(&f) && real(&l) => {
            Span::new(f.text_range().start().into(), l.text_range().end().into())
        }
        _ => Span::at(range.start().into()),
    }
}

fn tok_span(t: &SyntaxToken) -> Span {
    let r = t.text_range();
    Span::new(r.start().into(), r.end().into())
}

fn child(n: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxNode> {
    n.children().find(|c| c.kind() == kind)
}

fn token(n: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxToken> {
    n.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == kind)
}

fn word_token(n: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    n.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == IDENT && t.text() == word)
}

/// The first real token of a `NAME` or `NAME_REF` node.
fn name_token(n: &SyntaxNode) -> Option<SyntaxToken> {
    n.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia() && t.kind() != NEWLINE && t.kind() != DOLLAR)
}

/// `none`, `[]`, `[:]` and `.case`: a value whose type comes from where it goes.
fn needs_context(n: &SyntaxNode) -> bool {
    let t = n.text().to_string();
    let t = t.trim();
    t == "none" || t == "[]" || t == "[:]" || t.starts_with('.')
}

fn to_name(n: &SyntaxNode) -> Option<Name> {
    name_token(n).map(|t| Name {
        text: t.text().to_string(),
        span: tok_span(&t),
    })
}

/// A field's name as the program knows it: a trailing `_` only lets a
/// keyword be a name (`type_` is the field `type`, ADR-014), so a field,
/// a `.field` and a named argument drop it. JSON keys and the runtime see
/// `type`, and `.type_` reads the same field.
pub fn member_name(mut n: Name) -> Name {
    if n.text.len() > 1 && n.text.ends_with('_') {
        n.text.pop();
    }
    n
}

pub(crate) fn name_of(n: &SyntaxNode) -> Option<Name> {
    child(n, NAME).and_then(|c| to_name(&c))
}

fn is_type_node(kind: SyntaxKind) -> bool {
    matches!(kind, PATH_TYPE | OPTIONAL_TYPE | FN_TYPE | PAREN_TYPE)
}

fn is_expr_node(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        LITERAL
            | STRING
            | NAME_REF
            | IMPLICIT_MEMBER
            | BINDING
            | PAREN_EXPR
            | POINT_LIT
            | LIST_LIT
            | MAP_LIT
            | IF_EXPR
            | MATCH_EXPR
            | BACKGROUND_EXPR
            | FAIL_EXPR
            | CLOSURE
            | FIELD_EXPR
            | CALL_EXPR
            | INDEX_EXPR
            | BIN_EXPR
            | RANGE_EXPR
            | PREFIX_EXPR
            | CATCH_EXPR
    )
}

pub(crate) fn is_item_node(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        USE_DECL
            | LET_DECL
            | VAR_DECL
            | FN_DECL
            | TYPE_DECL
            | ENTITY_DECL
            | ENUM_DECL
            | INTERFACE_DECL
            | EXTERN_DECL
            | THEME_DECL
            | TEST_DECL
            | APP_DECL
            | SCREEN_DECL
            | COMPONENT_DECL
            | GAME_DECL
            | WIDGET_DECL
    )
}

fn first_type(n: &SyntaxNode) -> Option<SyntaxNode> {
    n.children().find(|c| is_type_node(c.kind()))
}

fn first_expr(n: &SyntaxNode) -> Option<SyntaxNode> {
    n.children().find(|c| is_expr_node(c.kind()))
}

fn replace_fix(title: String, span: Span, with: &str, confidence: Confidence) -> Fix {
    Fix {
        title,
        confidence,
        edits: vec![Edit {
            span,
            insert: with.to_string(),
        }],
    }
}

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

// ------------------------------------------------------------------ the lowerer

struct ClosureFrame {
    /// The first explicit parameter, if any were written.
    explicit: Option<String>,
    it: Option<LocalId>,
    span: Span,
}

#[derive(Default, Clone)]
struct UiCtx {
    item: Option<ItemId>,
    kind: Option<UiKind>,
    names: HashMap<String, MemberRef>,
}

#[derive(Default, Clone)]
struct AdtCtx {
    item: Option<ItemId>,
    names: Vec<String>,
    /// A `type`: its methods can make a changed copy with `with(...)`, as
    /// they call its other methods, without `self.`.
    is_type: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Value,
    Callee,
}

pub(crate) struct Lowerer<'a> {
    file: FileId,
    text: &'a str,
    index: &'a Index,
    pub m: Module,
    pub diags: Vec<Diagnostic>,
    imports: HashMap<String, (Res, Span)>,
    scopes: Vec<Vec<(String, LocalId)>>,
    closures: Vec<ClosureFrame>,
    /// A `let app = ...` the parser rejected (E0126): later `app.x` meant
    /// that name, so they aren't errors of their own.
    app_named: bool,
    ui: UiCtx,
    adt: AdtCtx,
    generics: Vec<String>,
    in_view: bool,
    in_test: bool,
    in_method: bool,
}

impl<'a> Lowerer<'a> {
    pub(crate) fn new(file: FileId, text: &'a str, index: &'a Index) -> Self {
        Lowerer {
            file,
            text,
            index,
            m: Module::default(),
            diags: Vec::new(),
            imports: HashMap::new(),
            scopes: Vec::new(),
            closures: Vec::new(),
            app_named: false,
            ui: UiCtx::default(),
            adt: AdtCtx::default(),
            generics: Vec::new(),
            in_view: false,
            in_test: false,
            in_method: false,
        }
    }

    fn summary(&self) -> &Summary {
        &self.index.files[self.file.index()]
    }

    fn alloc_expr(&mut self, e: Expr, span: Span) -> ExprId {
        self.m.exprs.push(e);
        self.m.expr_spans.push(span);
        ExprId(self.m.exprs.len() as u32 - 1)
    }

    fn alloc_type(&mut self, t: TypeRef, span: Span) -> TypeId {
        self.m.types.push(t);
        self.m.type_spans.push(span);
        TypeId(self.m.types.len() as u32 - 1)
    }

    fn alloc_pat(&mut self, p: Pat) -> PatId {
        self.m.pats.push(p);
        PatId(self.m.pats.len() as u32 - 1)
    }

    fn alloc_local(&mut self, name: Name, mutable: bool, binding: bool) -> LocalId {
        self.m.locals.push(Local {
            name,
            mutable,
            binding,
        });
        LocalId(self.m.locals.len() as u32 - 1)
    }

    /// Declare a local in the innermost scope.
    fn declare(&mut self, name: Name, mutable: bool, binding: bool) -> LocalId {
        let text = name.text.clone();
        let id = self.alloc_local(name, mutable, binding);
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((text, id));
        }
        id
    }

    fn with_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scopes.push(Vec::new());
        let out = f(self);
        self.scopes.pop();
        out
    }

    fn report(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }

    // -------------------------------------------------------------- file

    pub(crate) fn lower_file(&mut self, root: &SyntaxNode) {
        let items: Vec<SyntaxNode> = root.children().filter(|c| is_item_node(c.kind())).collect();
        // Imports first: items anywhere in the file can use them.
        for (i, node) in items.iter().enumerate() {
            if node.kind() == USE_DECL {
                self.collect_import(ItemId(i as u32), node);
            }
        }
        self.check_duplicate_items();
        for node in &items {
            let item = self.lower_item(node);
            self.m.items.push(item);
        }
    }

    fn collect_import(&mut self, _id: ItemId, node: &SyntaxNode) {
        if let Some(s) = child(node, STRING) {
            let Some((path, path_span)) = self.index.string_value(&s) else {
                return;
            };
            let target = self.index.resolve_file(self.file, &path);
            let names: Vec<Name> = child(node, IMPORT_LIST)
                .map(|l| {
                    l.children()
                        .filter(|c| c.kind() == NAME_REF)
                        .filter_map(|c| to_name(&c))
                        .collect()
                })
                .unwrap_or_default();
            let Some(target) = target else {
                if let Some(name) = self.index.packages.named(&path) {
                    self.missing_package(name, &path, path_span);
                    for n in names {
                        self.imports.insert(n.text.clone(), (Res::Error, n.span));
                    }
                    return;
                }
                let shown = format!("{path}.twl");
                let near = self.index.modules_near(self.file, &path);
                // `use "./about.twl"`: Twila adds the `.twl` itself.
                if let Some(bare) = path.strip_suffix(".twl") {
                    let fix = replace_fix(
                        "leave off `.twl`".to_string(),
                        Span::new(path_span.start + 1, path_span.end - 1),
                        bare,
                        if near.iter().any(|n| n == bare) {
                            Confidence::High
                        } else {
                            Confidence::Medium
                        },
                    );
                    self.report(
                        Diagnostic::error(
                            "E0602",
                            "an import names its file without `.twl`",
                            path_span,
                        )
                        .with_label(format!(
                            "Twila adds `.twl` itself, so this looks for `{shown}`"
                        ))
                        .with_fix(fix),
                    );
                    for n in names {
                        self.imports.insert(n.text.clone(), (Res::Error, n.span));
                    }
                    return;
                }
                let mut d = Diagnostic::error(
                    "E0602",
                    format!("there's no file called `{shown}`"),
                    path_span,
                )
                .with_label(format!("Twila looked for `{shown}` in this file's folder"));
                if !path.starts_with('.') && !path.contains('/') {
                    d = d.with_note(format!(
                        "a file beside this one is `\"./{path}\"`; for a package, run `twila add {path}`"
                    ));
                }
                if let Some(s) = closest(&path, near.iter().map(String::as_str)) {
                    d = d.with_fix(replace_fix(
                        format!("use `{s}`"),
                        Span::new(path_span.start + 1, path_span.end - 1),
                        s,
                        Confidence::Medium,
                    ));
                }
                self.report(d);
                for n in names {
                    self.imports.insert(n.text.clone(), (Res::Error, n.span));
                }
                return;
            };
            let other = &self.index.files[target.index()];
            for n in names {
                let res = match other.find(&n.text) {
                    Some((id, s)) if s.public => Res::Item(target, id),
                    Some((_, s)) => {
                        let line = line_of(&self.index.texts[target.index()], s.span.start);
                        self.report(
                            Diagnostic::error(
                                "E0603",
                                format!("`{}` isn't `pub` in `{path}.twl`", n.text),
                                n.span,
                            )
                            .with_label("other files can only use what's marked `pub`")
                            .with_note(format!(
                                "add `pub` before it in `{path}.twl` line {line}: `pub {} {}`",
                                s.tag.keyword(),
                                n.text
                            )),
                        );
                        Res::Error
                    }
                    None => {
                        let mut d = Diagnostic::error(
                            "E0603",
                            format!("`{path}.twl` has nothing called `{}`", n.text),
                            n.span,
                        );
                        let public: Vec<&str> = other
                            .items
                            .iter()
                            .filter(|s| s.public)
                            .filter_map(|s| s.name.as_deref())
                            .collect();
                        if let Some(s) = closest(&n.text, public.iter().copied()) {
                            d = d
                                .with_label(format!("did you mean `{s}`?"))
                                .with_fix(replace_fix(
                                    format!("use `{s}`"),
                                    n.span,
                                    s,
                                    Confidence::Medium,
                                ));
                        } else {
                            d = d.with_label("not declared in that file");
                        }
                        self.report(d);
                        Res::Error
                    }
                };
                self.imports.insert(n.text.clone(), (res, n.span));
            }
        } else {
            let path: Vec<Name> = node
                .children()
                .filter(|c| c.kind() == NAME_REF)
                .filter_map(|c| to_name(&c))
                .collect();
            let Some(first) = path.first() else {
                return;
            };
            if prelude::std_module(&first.text).is_none()
                && self.index.packages.named(&first.text).is_some()
            {
                let span = Span::new(first.span.start, path.last().unwrap().span.end);
                self.package_without_quotes(&first.text, span);
                self.imports
                    .insert(first.text.clone(), (Res::Error, first.span));
                return;
            }
            match prelude::std_module(&first.text) {
                Some(module) => {
                    self.imports
                        .insert(first.text.clone(), (Res::Module(module.name), first.span));
                    // A name imported by name, or declared in this file,
                    // wins over a type the module brings in: `use http`
                    // with your own `type Message` is fine.
                    for t in module.types {
                        self.imports
                            .entry(t.name.to_string())
                            .or_insert((Res::Builtin(t), first.span));
                    }
                }
                None => {
                    let span = Span::new(first.span.start, path.last().unwrap().span.end);
                    let mut d = Diagnostic::error(
                        "E0601",
                        format!("there's no module called `{}`", first.text),
                        span,
                    );
                    // `use float`: a type that's there without a `use`.
                    let built_in = prelude::PRELUDE
                        .iter()
                        .map(|(b, _)| b)
                        .find(|b| b.is_type() && b.name.eq_ignore_ascii_case(&first.text));
                    if let Some(b) = built_in {
                        let t = b.name;
                        // The whole line goes, the `use ` and its end too.
                        let text = &self.index.texts[self.file.index()];
                        let start = text[..span.start as usize].rfind('\n').map_or(0, |i| i + 1);
                        let end = text[start..]
                            .find('\n')
                            .map_or(text.len(), |i| start + i + 1);
                        let line = Span::new(start as u32, end as u32);
                        d = d
                            .with_label(format!("`{t}` is built in, so it needs no `use`"))
                            .with_fix(Fix::remove("remove the line", line));
                        self.report(d);
                        self.imports
                            .insert(first.text.clone(), (Res::Error, first.span));
                        return;
                    }
                    if let Some(s) = closest(&first.text, prelude::STD.iter().map(|m| m.name)) {
                        d = d
                            .with_label(format!("did you mean `{s}`?"))
                            .with_fix(replace_fix(
                                format!("use `{s}`"),
                                first.span,
                                s,
                                Confidence::Medium,
                            ));
                    } else {
                        d = d.with_label("not in the standard library or `twila.toml`");
                    }
                    let std: Vec<&str> = prelude::STD.iter().map(|m| m.name).collect();
                    d = d.with_note(format!(
                        "the standard library has {}; for a package, run `twila add {}`",
                        std.join(", "),
                        first.text
                    ));
                    self.report(d);
                    self.imports
                        .insert(first.text.clone(), (Res::Error, first.span));
                }
            }
        }
    }

    /// E0232: `use "charts" { ... }` for a package twila.toml asks for
    /// that isn't installed, or one whose file isn't there.
    fn missing_package(&mut self, name: &str, path: &str, span: Span) {
        let d = match self.index.packages.missing.get(name) {
            Some(why) => Diagnostic::error(
                "E0232",
                format!("the package `{name}` isn't installed"),
                span,
            )
            .with_label(why.clone())
            .with_note(format!(
                "`twila install` fetches every package twila.toml asks for and writes twila.lock; `twila add {name}` adds one"
            )),
            None => {
                let file = path[name.len()..].trim_start_matches('/');
                let file = if file.is_empty() { "lib" } else { file };
                Diagnostic::error(
                    "E0232",
                    format!("the package `{name}` has no file `{file}.twl`"),
                    span,
                )
                .with_label(format!("`\"{name}\"` reads the package's `lib.twl`, and `\"{name}/name\"` its `name.twl`"))
            }
        };
        self.report(d);
    }

    /// E0231: `use charts` for a package. Packages are imported like files,
    /// naming what's used: `use "charts" { BarChart }`.
    fn package_without_quotes(&mut self, name: &str, span: Span) {
        // What the package offers: named in the fix, and imported anyway
        // so the rest of the file doesn't report them too.
        let mut offered: Vec<String> = Vec::new();
        if let Some(f) = self.index.resolve_file(self.file, name) {
            let found: Vec<(String, ItemId)> = self.index.files[f.index()]
                .items
                .iter()
                .enumerate()
                .filter(|(_, s)| s.public && s.tag != ItemTag::Use)
                .filter_map(|(i, s)| Some((s.name.clone()?, ItemId(i as u32))))
                .collect();
            for (n, id) in found {
                self.imports
                    .entry(n.clone())
                    .or_insert((Res::Item(f, id), span));
                offered.push(n);
            }
        }
        let mut d = Diagnostic::error(
            "E0231",
            format!("`{name}` is a package: import it in quotes, naming what you use"),
            span,
        )
        .with_label("`use name` is for the standard library");
        if offered.is_empty() {
            d = d.with_note(format!(
                "write `use \"{name}\" {{ Name }}` with the names you use"
            ));
        } else {
            let with = format!("\"{name}\" {{ {} }}", offered.join(", "));
            d = d.with_fix(replace_fix(
                format!("use `{with}`"),
                span,
                &with,
                Confidence::High,
            ));
        }
        self.report(d);
    }

    fn check_duplicate_items(&mut self) {
        let mut seen: HashMap<String, Span> = HashMap::new();
        let items: Vec<(String, Span, bool)> = self
            .summary()
            .items
            .iter()
            .filter_map(|s| {
                Some((
                    s.name.clone()?,
                    s.span,
                    matches!(s.tag, ItemTag::Ui(UiKind::App)),
                ))
            })
            .collect();
        for (name, span, is_app) in items {
            if let Some((res, at)) = self.imports.get(&name)
                && !matches!(res, Res::Builtin(_))
            {
                let line = line_of(self.text, at.start);
                let mut d = Diagnostic::error("E0104", format!("`{name}` is declared twice"), span)
                    .with_label("declared here")
                    .with_secondary(*at, format!("and imported on line {line}"));
                // `app Onboarding` with a screen `Onboarding`: the app's
                // name is used nowhere else, so it's the one to change.
                if is_app {
                    d = d.with_fix(replace_fix(
                        format!("call the app `{name}App`"),
                        span,
                        &format!("{name}App"),
                        Confidence::High,
                    ));
                }
                self.report(d);
            } else if let Some(first) = seen.get(&name) {
                self.duplicate(&name, span, *first);
            } else {
                seen.insert(name, span);
            }
        }
    }

    fn duplicate(&mut self, name: &str, span: Span, first: Span) {
        let line = line_of(self.text, first.start);
        self.report(
            Diagnostic::error("E0104", format!("`{name}` is declared twice"), span)
                .with_label("declared again here")
                .with_secondary(first, format!("first declared on line {line}"))
                .with_note("rename one of them"),
        );
    }

    /// Report names that appear twice in one list (parameters, members, ...).
    fn check_unique<'n>(&mut self, names: impl IntoIterator<Item = &'n Name>) {
        let mut seen: HashMap<&str, Span> = HashMap::new();
        let mut dups = Vec::new();
        for n in names {
            if let Some(first) = seen.get(n.text.as_str()) {
                dups.push((n.text.clone(), n.span, *first));
            } else {
                seen.insert(&n.text, n.span);
            }
        }
        for (name, span, first) in dups {
            self.duplicate(&name, span, first);
        }
    }

    // -------------------------------------------------------------- items

    fn lower_item(&mut self, node: &SyntaxNode) -> Item {
        let public = token(node, PUB_KW).is_some();
        let name = name_of(node);
        let span = span_of(node);
        let kind = match node.kind() {
            USE_DECL => ItemKind::Use(self.lower_use(node)),
            LET_DECL | VAR_DECL => {
                self.scopes = vec![Vec::new()];
                let ty = first_type(node).map(|t| self.lower_type(&t));
                let value = first_expr(node).map(|e| self.lower_expr(&e));
                self.scopes.clear();
                ItemKind::Const { ty, value }
            }
            FN_DECL => ItemKind::Fn(self.lower_fn(node)),
            TYPE_DECL | ENTITY_DECL | ENUM_DECL => {
                let id = ItemId(self.m.items.len() as u32);
                ItemKind::Adt(self.lower_adt(node, id))
            }
            INTERFACE_DECL => {
                let generics = self.lower_generics(node);
                let gnames: Vec<String> = generics.iter().map(|g| g.name.text.clone()).collect();
                let saved = std::mem::replace(&mut self.generics, gnames);
                let mut fields = Vec::new();
                let mut fns = Vec::new();
                if let Some(body) = child(node, BODY) {
                    for member in body.children() {
                        match member.kind() {
                            FIELD => fields.extend(self.lower_field(&member, None, false)),
                            FN_DECL => fns.extend(self.lower_method(&member)),
                            _ => {}
                        }
                    }
                }
                self.check_unique(
                    fields
                        .iter()
                        .map(|f| &f.name)
                        .chain(fns.iter().map(|f| &f.name)),
                );
                self.generics = saved;
                ItemKind::Interface(Interface {
                    generics,
                    fields,
                    fns,
                })
            }
            EXTERN_DECL => {
                let mut fns = Vec::new();
                if let Some(body) = child(node, BODY) {
                    for member in body.children().filter(|c| c.kind() == FN_DECL) {
                        fns.extend(self.lower_method(&member));
                    }
                }
                self.check_unique(fns.iter().map(|f| &f.name));
                ItemKind::Extern(Extern {
                    component: token(node, COMPONENT_KW).is_some(),
                    fns,
                })
            }
            THEME_DECL => ItemKind::Theme(self.lower_theme(node)),
            TEST_DECL => {
                self.in_test = true;
                self.scopes = vec![Vec::new()];
                let body = match child(node, BLOCK) {
                    Some(b) => self.lower_block(&b),
                    None => self.alloc_expr(Expr::Missing, span),
                };
                self.scopes.clear();
                self.in_test = false;
                let title = child(node, STRING)
                    .map(|s| {
                        s.children_with_tokens()
                            .filter_map(|t| t.into_token())
                            .filter(|t| t.kind() == STRING_TEXT)
                            .map(|t| t.text().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                ItemKind::Test(body, title)
            }
            APP_DECL | SCREEN_DECL | COMPONENT_DECL | GAME_DECL | WIDGET_DECL => {
                let id = ItemId(self.m.items.len() as u32);
                ItemKind::Ui(self.lower_ui(node, id))
            }
            _ => unreachable!("not an item: {:?}", node.kind()),
        };
        Item {
            name,
            public,
            span,
            kind,
        }
    }

    fn lower_use(&mut self, node: &SyntaxNode) -> Use {
        let span = span_of(node);
        let target = if let Some(s) = child(node, STRING) {
            let (path, path_span) = self.index.string_value(&s).unwrap_or((String::new(), span));
            UseTarget::File {
                file: self.index.resolve_file(self.file, &path),
                path,
                path_span,
                names: child(node, IMPORT_LIST)
                    .map(|l| l.children().filter_map(|c| to_name(&c)).collect())
                    .unwrap_or_default(),
            }
        } else {
            UseTarget::Module(
                node.children()
                    .filter(|c| c.kind() == NAME_REF)
                    .filter_map(|c| to_name(&c))
                    .collect(),
            )
        };
        Use { target }
    }

    fn lower_generics(&mut self, node: &SyntaxNode) -> Vec<GenericParam> {
        let Some(list) = child(node, GENERIC_PARAMS) else {
            return Vec::new();
        };
        let names: Vec<Name> = list
            .children()
            .filter(|c| c.kind() == GENERIC_PARAM)
            .filter_map(|g| name_of(&g))
            .collect();
        self.check_unique(&names);
        // Bounds can mention any of the parameters.
        let saved = std::mem::replace(
            &mut self.generics,
            names.iter().map(|n| n.text.clone()).collect(),
        );
        let mut out = Vec::new();
        for g in list.children().filter(|c| c.kind() == GENERIC_PARAM) {
            let Some(name) = name_of(&g) else { continue };
            let bounds = g
                .children()
                .filter(|c| c.kind() == PATH_TYPE)
                .map(|t| self.lower_type(&t))
                .collect();
            out.push(GenericParam { name, bounds });
        }
        self.generics = saved;
        out
    }

    /// A `fn` with a body; its parameters are locals of that body.
    fn lower_fn(&mut self, node: &SyntaxNode) -> Function {
        let generics = self.lower_generics(node);
        let mut all = self.generics.clone();
        all.extend(generics.iter().map(|g| g.name.text.clone()));
        let saved = std::mem::replace(&mut self.generics, all);
        let saved_scopes = std::mem::replace(&mut self.scopes, vec![Vec::new()]);
        let saved_closures = std::mem::take(&mut self.closures);
        let saved_view = std::mem::replace(&mut self.in_view, false);

        let params = match child(node, PARAM_LIST) {
            Some(list) => self.lower_params(&list, false),
            None => Vec::new(),
        };
        let (is_async, ret, err) = self.lower_sig(node);
        let body = child(node, BLOCK).map(|b| self.lower_block(&b));

        self.in_view = saved_view;
        self.closures = saved_closures;
        self.scopes = saved_scopes;
        self.generics = saved;
        Function {
            generics,
            params,
            is_async,
            ret,
            err,
            body,
        }
    }

    fn lower_method(&mut self, node: &SyntaxNode) -> Option<Method> {
        let name = name_of(node)?;
        Some(Method {
            name,
            public: token(node, PUB_KW).is_some(),
            span: span_of(node),
            func: self.lower_fn(node),
        })
    }

    fn lower_sig(&mut self, node: &SyntaxNode) -> (bool, Option<TypeId>, Option<TypeId>) {
        let Some(sig) = child(node, FN_SIG) else {
            return (false, None, None);
        };
        let is_async = token(&sig, ASYNC_KW).is_some();
        let ret = child(&sig, RET_TYPE)
            .and_then(|r| first_type(&r))
            .map(|t| self.lower_type(&t));
        let err = child(&sig, ERR_TYPE)
            .and_then(|r| first_type(&r))
            .map(|t| self.lower_type(&t));
        (is_async, ret, err)
    }

    /// Parameters, declared as locals in the current scope.
    fn lower_params(&mut self, list: &SyntaxNode, component: bool) -> Vec<Param> {
        let nodes: Vec<SyntaxNode> = list.children().filter(|c| c.kind() == PARAM).collect();
        let names: Vec<Name> = nodes.iter().filter_map(name_of).collect();
        self.check_unique(&names);
        let mut out = Vec::new();
        for p in nodes {
            let Some(name) = name_of(&p) else { continue };
            let bind = word_token(&p, "bind");
            if let Some(b) = &bind
                && !component
            {
                let span = tok_span(b);
                self.report(
                    Diagnostic::error(
                        "E0108",
                        "only a `component` can take a `bind` parameter",
                        span,
                    )
                    .with_label("`bind` passes a two-way binding into a component")
                    .with_fix(Fix::remove(
                        "remove `bind`",
                        Span::new(span.start, name.span.start),
                    )),
                );
            }
            let ty = first_type(&p).map(|t| self.lower_type(&t));
            let default = first_expr(&p).map(|e| self.lower_expr(&e));
            let local = self.declare(name, bind.is_some(), bind.is_some());
            out.push(Param {
                local,
                ty,
                default,
                bind: bind.is_some(),
            });
        }
        out
    }

    fn lower_field(
        &mut self,
        node: &SyntaxNode,
        adt: Option<AdtKind>,
        stored: bool,
    ) -> Option<Field> {
        let name = member_name(name_of(node)?);
        let indexed = word_token(node, "indexed")
            .filter(|t| tok_span(t).start < name.span.start)
            .map(|t| tok_span(&t));
        let was = node
            .children()
            .filter(|c| c.kind() == NAME)
            .nth(1)
            .and_then(|c| to_name(&c));
        if let Some(span) = indexed
            && !stored
        {
            self.report(
                Diagnostic::error("E0216", "only a `stored entity` has `indexed` fields", span)
                    .with_label("this isn't kept on the phone, so there's nothing to index")
                    .with_note("`indexed` makes queries on a stored entity's field fast: `stored entity Payee { indexed name: String }`")
                    .with_fix(Fix::remove(
                        "remove `indexed`",
                        Span::new(span.start, name.span.start.min(span.end + 1)),
                    )),
            );
        }
        if let Some(w) = &was
            && !stored
        {
            self.report(
                Diagnostic::error(
                    "E0216",
                    "only a `stored entity` field can say what it `was`",
                    w.span,
                )
                .with_label("`was` names a field's old name in records already kept on the phone")
                .with_fix(Fix::remove(
                    "remove `was`",
                    Span::new(
                        word_token(node, "was")
                            .map(|t| tok_span(&t).start.saturating_sub(1))
                            .unwrap_or(w.span.start),
                        w.span.end,
                    ),
                )),
            );
        }
        let keyword = token(node, VAR_KW).or_else(|| token(node, LET_KW));
        let mutable = keyword.as_ref().map(|k| k.kind() == VAR_KW);
        if let (Some(k), Some(kind)) = (&keyword, adt)
            && kind != AdtKind::Entity
        {
            let span = tok_span(k);
            let what = if kind == AdtKind::Enum {
                "an `enum`"
            } else {
                "a `type`"
            };
            let note = if k.kind() == VAR_KW {
                "a `type` is a value: change a copy, or make it an `entity` if it must change in place"
            } else {
                "fields of a `type` never change, so `let` isn't needed"
            };
            self.report(
                Diagnostic::error(
                    "E0108",
                    format!("fields of {what} can't be `{}`", k.text()),
                    span,
                )
                .with_label("`var` and `let` fields are for an `entity`")
                .with_note(note)
                .with_fix(Fix::remove(
                    format!("remove `{}`", k.text()),
                    Span::new(span.start, name.span.start),
                )),
            );
        }
        let ty = first_type(node).map(|t| self.lower_type(&t));
        let default = first_expr(node).map(|e| {
            self.scopes = vec![Vec::new()];
            let e = self.lower_expr(&e);
            self.scopes.clear();
            e
        });
        Some(Field {
            name,
            public: token(node, PUB_KW).is_some(),
            ty,
            default,
            mutable,
            indexed,
            was,
        })
    }

    fn lower_adt(&mut self, node: &SyntaxNode, id: ItemId) -> Adt {
        let kind = match node.kind() {
            TYPE_DECL => AdtKind::Type,
            ENTITY_DECL => AdtKind::Entity,
            _ => AdtKind::Enum,
        };
        let stored = token(node, STORED_KW).is_some();
        let generics = self.lower_generics(node);
        let saved = std::mem::replace(
            &mut self.generics,
            generics.iter().map(|g| g.name.text.clone()).collect(),
        );
        let conforms = child(node, CONFORMANCE)
            .map(|c| {
                c.children()
                    .filter(|t| t.kind() == PATH_TYPE)
                    .map(|t| self.lower_type(&t))
                    .collect()
            })
            .unwrap_or_default();

        let members: Vec<SyntaxNode> = child(node, BODY)
            .map(|b| b.children().collect())
            .unwrap_or_default();
        let member_names: Vec<Name> = members.iter().filter_map(name_of).collect();
        self.check_unique(&member_names);
        let saved_adt = std::mem::replace(
            &mut self.adt,
            AdtCtx {
                item: Some(id),
                names: members
                    .iter()
                    .filter_map(|m| {
                        let n = name_of(m)?;
                        Some(match m.kind() {
                            FIELD | ENTITY_FIELD => member_name(n).text,
                            _ => n.text,
                        })
                    })
                    .collect(),
                is_type: kind == AdtKind::Type,
            },
        );

        let mut fields = Vec::new();
        let mut cases = Vec::new();
        let mut methods = Vec::new();
        for m in &members {
            match m.kind() {
                FIELD | ENTITY_FIELD => fields.extend(self.lower_field(m, Some(kind), stored)),
                ENUM_CASE => {
                    let Some(name) = name_of(m) else { continue };
                    let case_fields = m
                        .children()
                        .filter(|c| c.kind() == CASE_FIELD)
                        .filter_map(|c| {
                            let n = member_name(name_of(&c)?);
                            let t = first_type(&c).map(|t| self.lower_type(&t));
                            Some((n, t))
                        })
                        .collect();
                    cases.push(Case {
                        name,
                        fields: case_fields,
                    });
                }
                FN_DECL => {
                    self.in_method = true;
                    methods.extend(self.lower_method(m));
                    self.in_method = false;
                }
                _ => {}
            }
        }
        if kind == AdtKind::Enum
            && let Some(f) = fields.first()
        {
            self.report(
                Diagnostic::error("E0108", "an `enum` has cases, not fields", f.name.span)
                    .with_label("this is written like a field")
                    .with_note(
                        "write a case as `loaded(items: List<Item>)`, or use a `type` for fields",
                    ),
            );
        }
        if kind != AdtKind::Enum
            && let Some(c) = cases.first()
        {
            let what = if kind == AdtKind::Type {
                "type"
            } else {
                "entity"
            };
            self.report(
                Diagnostic::error(
                    "E0108",
                    format!("a `{what}` has fields, and `{}` has no type", c.name.text),
                    c.name.span,
                )
                .with_label("expected `name: Type` here")
                .with_note("for a set of cases like `idle` and `loading`, use an `enum`"),
            );
        }
        self.adt = saved_adt;
        self.generics = saved;
        Adt {
            kind,
            stored,
            generics,
            conforms,
            fields,
            cases,
            methods,
        }
    }

    fn lower_theme(&mut self, node: &SyntaxNode) -> Vec<ThemeToken> {
        let mut out = Vec::new();
        let Some(body) = child(node, BODY) else {
            return out;
        };
        for e in body.children().filter(|c| c.kind() == THEME_ENTRY) {
            let Some(kind_tok) = e
                .children_with_tokens()
                .filter_map(|t| t.into_token())
                .find(|t| t.kind() == IDENT)
            else {
                continue;
            };
            let Some(name) = name_of(&e) else { continue };
            let kind = Name {
                text: kind_tok.text().to_string(),
                span: tok_span(&kind_tok),
            };
            const KINDS: [&str; 4] = ["color", "text", "radius", "space"];
            if !KINDS.contains(&kind.text.as_str()) {
                let mut d = Diagnostic::error(
                    "E0108",
                    format!("`{}` isn't a kind of theme token", kind.text),
                    kind.span,
                );
                if let Some(s) = closest(&kind.text, KINDS) {
                    d = d
                        .with_label(format!("did you mean `{s}`?"))
                        .with_fix(replace_fix(
                            format!("use `{s}`"),
                            kind.span,
                            s,
                            Confidence::Medium,
                        ));
                } else {
                    d = d.with_label("not a token kind");
                }
                self.report(d.with_note("theme tokens are `color`, `text`, `radius` and `space`"));
            }
            let values = e
                .children_with_tokens()
                .filter_map(|t| t.into_token())
                .skip_while(|t| t.kind() != EQ)
                .skip(1)
                .filter(|t| !t.kind().is_trivia())
                .map(|t| t.text().to_string())
                .collect();
            out.push(ThemeToken { kind, name, values });
        }
        out
    }

    // -------------------------------------------------------------- UI

    fn lower_ui(&mut self, node: &SyntaxNode, id: ItemId) -> Ui {
        let kind = match node.kind() {
            APP_DECL => UiKind::App,
            SCREEN_DECL => UiKind::Screen,
            COMPONENT_DECL | WIDGET_DECL => UiKind::Component,
            _ => UiKind::Game,
        };
        let widget = node.kind() == WIDGET_DECL;
        let members: Vec<SyntaxNode> = child(node, MEMBER_BLOCK)
            .map(|b| b.children().collect())
            .unwrap_or_default();
        let param_nodes: Vec<SyntaxNode> = child(node, PARAM_LIST)
            .map(|l| l.children().filter(|c| c.kind() == PARAM).collect())
            .unwrap_or_default();

        // Members and parameters can be used anywhere in the declaration.
        let mut names = HashMap::new();
        let mut all_names: Vec<Name> = Vec::new();
        // `lower_params` skips parameters with no name, so count named ones.
        for (i, n) in param_nodes.iter().filter_map(name_of).enumerate() {
            names.insert(n.text.clone(), MemberRef::Param(i as u32));
            all_names.push(n);
        }
        for (i, m) in members.iter().enumerate() {
            if matches!(m.kind(), STATE_DECL | DERIVED_DECL | LET_DECL | FN_DECL)
                && let Some(n) = name_of(m)
            {
                names
                    .entry(n.text.clone())
                    .or_insert(MemberRef::Member(i as u32));
                all_names.push(n);
            }
        }
        self.check_unique(&all_names);
        let saved_ui = std::mem::replace(
            &mut self.ui,
            UiCtx {
                item: Some(id),
                kind: Some(kind),
                names,
            },
        );

        // Parameters are lowered in their own scope; uses resolve as members.
        self.scopes = vec![Vec::new()];
        let params = match child(node, PARAM_LIST) {
            Some(l) => self.lower_params(&l, kind == UiKind::Component),
            None => Vec::new(),
        };
        self.scopes.clear();

        let mut out = Vec::new();
        let mut view: Option<Span> = None;
        let mut start: Option<Span> = None;
        let mut events: HashMap<String, Span> = HashMap::new();
        for m in &members {
            let span = span_of(m);
            // A broken member stays as `Missing`, so `MemberRef::Member(i)`
            // still indexes the right one.
            let lowered = 'member: {
                match m.kind() {
                    STATE_DECL => {
                        let Some(name) = name_of(m) else {
                            break 'member MemberKind::Missing;
                        };
                        let (ty, value) = self.typed_value(m);
                        MemberKind::State {
                            stored: token(m, STORED_KW).is_some(),
                            secure: word_token(m, "secure").is_some(),
                            name,
                            ty,
                            value,
                        }
                    }
                    DERIVED_DECL => {
                        let Some(name) = name_of(m) else {
                            break 'member MemberKind::Missing;
                        };
                        let (ty, value) = self.typed_value(m);
                        MemberKind::Derived { name, ty, value }
                    }
                    LET_DECL => {
                        let Some(name) = name_of(m) else {
                            break 'member MemberKind::Missing;
                        };
                        let (ty, value) = self.typed_value(m);
                        MemberKind::Let { name, ty, value }
                    }
                    VIEW_DECL => {
                        let keyword = token(m, VIEW_KW).map(|t| tok_span(&t)).unwrap_or(span);
                        if let Some(first) = view {
                            self.duplicate("view", keyword, first);
                        }
                        view.get_or_insert(keyword);
                        self.scopes = vec![Vec::new()];
                        self.in_view = true;
                        let body = match child(m, BLOCK) {
                            Some(b) => self.lower_block(&b),
                            None => self.alloc_expr(Expr::Missing, span),
                        };
                        self.in_view = false;
                        self.scopes.clear();
                        MemberKind::View(body)
                    }
                    ON_DECL => {
                        let Some(event) = name_of(m) else {
                            break 'member MemberKind::Missing;
                        };
                        // Several may watch different values.
                        if event.text == "change" {
                            self.scopes = vec![Vec::new()];
                            let values = self.lower_watched(m, &event);
                            let body = match child(m, BLOCK) {
                                Some(b) => self.lower_block(&b),
                                None => self.alloc_expr(Expr::Missing, span),
                            };
                            self.scopes.clear();
                            break 'member MemberKind::Change {
                                event,
                                values,
                                body,
                            };
                        }
                        let param_names: Vec<Name> = child(m, EVENT_PARAMS)
                            .map(|e| e.children().filter_map(|c| to_name(&c)).collect())
                            .unwrap_or_default();
                        self.check_event(kind, &event, &param_names, m);
                        if let Some(first) = events.get(&event.text) {
                            let first = *first;
                            self.duplicate(&format!("on {}", event.text), event.span, first);
                        }
                        events.entry(event.text.clone()).or_insert(event.span);
                        self.scopes = vec![Vec::new()];
                        let params = param_names
                            .into_iter()
                            .map(|n| self.declare(n, false, false))
                            .collect();
                        let body = match child(m, BLOCK) {
                            Some(b) => self.lower_block(&b),
                            None => self.alloc_expr(Expr::Missing, span),
                        };
                        self.scopes.clear();
                        MemberKind::On {
                            event,
                            params,
                            body,
                        }
                    }
                    FN_DECL => match self.lower_method(m) {
                        Some(method) => MemberKind::Fn(method),
                        None => break 'member MemberKind::Missing,
                    },
                    START_DECL => {
                        let keyword = word_token(m, "start").map(|t| tok_span(&t)).unwrap_or(span);
                        if kind != UiKind::App {
                            self.report(
                            Diagnostic::error(
                                "E0108",
                                format!("only the `app` has a `start` screen, not a `{}`", kind.keyword()),
                                keyword,
                            )
                            .with_label("`start` picks the first screen when the app opens")
                            .with_note("to move to another screen from here, use `go` or `replace` in a handler"),
                        );
                        }
                        start.get_or_insert(keyword);
                        let Some(target) = child(m, SCREEN_TARGET) else {
                            break 'member MemberKind::Missing;
                        };
                        self.scopes = vec![Vec::new()];
                        let r = self.lower_screen_target(&target);
                        self.scopes.clear();
                        match r {
                            Some(r) => MemberKind::Start(r),
                            None => break 'member MemberKind::Missing,
                        }
                    }
                    CANVAS_DECL => {
                        let keyword = word_token(m, "canvas")
                            .map(|t| tok_span(&t))
                            .unwrap_or(span);
                        if kind != UiKind::Game {
                            self.report(
                            Diagnostic::error(
                                "E0108",
                                format!("only a `game` has a `canvas`, not a `{}`", kind.keyword()),
                                keyword,
                            )
                            .with_label("`canvas(...)` sets the size of a game's drawing area")
                            .with_note("to show a game inside other UI, write `Canvas(MyGame())` in a `view`"),
                        );
                        }
                        self.scopes = vec![Vec::new()];
                        let args = child(m, ARG_LIST)
                            .map(|a| self.lower_args(&a))
                            .unwrap_or_default();
                        self.scopes.clear();
                        MemberKind::Canvas(args)
                    }
                    _ => break 'member MemberKind::Missing,
                }
            };
            out.push(Member {
                span,
                kind: lowered,
            });
        }
        if kind == UiKind::App
            && let (Some(v), Some(s)) = (view, start)
        {
            self.report(
                Diagnostic::error(
                    "E0108",
                    "an `app` has a `view` or a `start` screen, not both",
                    s,
                )
                .with_label("the app opens this screen...")
                .with_secondary(v, "...so this view would never show")
                .with_note("move the view into a `screen`, or remove `start`"),
            );
        }
        self.ui = saved_ui;
        let returns = child(node, RET_TYPE)
            .and_then(|r| first_type(&r))
            .map(|t| self.lower_type(&t));
        Ui {
            kind,
            widget,
            params,
            returns,
            members: out,
        }
    }

    /// `name (: T)? = value` for state, derived and member lets.
    fn typed_value(&mut self, m: &SyntaxNode) -> (Option<TypeId>, Option<ExprId>) {
        self.scopes = vec![Vec::new()];
        let ty = first_type(m).map(|t| self.lower_type(&t));
        let value = first_expr(m).map(|e| self.lower_expr(&e));
        self.scopes.clear();
        (ty, value)
    }

    /// What `on change(...)` watches: values, each read after every event.
    fn lower_watched(&mut self, node: &SyntaxNode, event: &Name) -> Vec<ExprId> {
        let args: Vec<SyntaxNode> = child(node, ARG_LIST)
            .map(|l| l.children().filter(|c| c.kind() == ARG).collect())
            .unwrap_or_default();
        if args.is_empty() {
            let at = child(node, ARG_LIST)
                .map(|l| span_of(&l))
                .unwrap_or(event.span);
            self.report(
                Diagnostic::error("E0107", "`on change` needs the values it watches", at)
                    .with_label("say what to watch, like `on change(query)`")
                    .with_note(
                        "it runs when one of them is different after an event: \
                         state, a parameter, `app.x`, or anything made of them",
                    ),
            );
            return Vec::new();
        }
        let mut out = Vec::new();
        for a in &args {
            let value = first_expr(a);
            if let Some(n) = name_of(a) {
                let end = value
                    .as_ref()
                    .map(|v| span_of(v).start)
                    .unwrap_or(n.span.end);
                self.report(
                    Diagnostic::error(
                        "E0107",
                        "`on change` watches values; they don't take names",
                        n.span,
                    )
                    .with_label("remove this name")
                    .with_fix(Fix::remove(
                        format!("remove `{}:`", n.text),
                        Span::new(n.span.start, end),
                    )),
                );
            }
            if let Some(v) = &value
                && v.kind() == BINDING
            {
                let at = span_of(v);
                self.report(
                    Diagnostic::error("E0107", "`on change` watches a value, not a binding", at)
                        .with_label("this `$` makes a binding, for a control to change")
                        .with_fix(Fix::remove(
                            "remove the `$`",
                            Span::new(at.start, at.start + 1),
                        )),
                );
                out.push(self.lower_opt(first_expr(v), at));
                continue;
            }
            out.push(self.lower_opt(value, span_of(a)));
        }
        out
    }

    fn check_event(&mut self, kind: UiKind, event: &Name, params: &[Name], node: &SyntaxNode) {
        let allowed = prelude::events(kind);
        let Some(&(_, arity)) = allowed.iter().find(|(e, _)| *e == event.text) else {
            let elsewhere = [UiKind::App, UiKind::Screen, UiKind::Component, UiKind::Game]
                .into_iter()
                .filter(|k| prelude::events(*k).iter().any(|(e, _)| *e == event.text))
                .map(|k| format!("`{}`", k.keyword()))
                .collect::<Vec<_>>();
            let list = allowed
                .iter()
                .map(|(e, _)| format!("`{e}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let mut d = if elsewhere.is_empty() {
                Diagnostic::error(
                    "E0107",
                    format!("there's no event called `{}`", event.text),
                    event.span,
                )
            } else {
                Diagnostic::error(
                    "E0107",
                    format!(
                        "`on {}` only works in a {}",
                        event.text,
                        elsewhere.join(" or ")
                    ),
                    event.span,
                )
            };
            match closest(&event.text, allowed.iter().map(|(e, _)| *e)) {
                Some(s) if elsewhere.is_empty() => {
                    d = d
                        .with_label(format!("did you mean `{s}`?"))
                        .with_fix(replace_fix(
                            format!("use `on {s}`"),
                            event.span,
                            s,
                            Confidence::Medium,
                        ));
                }
                _ => d = d.with_label(format!("not an event of a `{}`", kind.keyword())),
            }
            let article = if kind == UiKind::App { "an" } else { "a" };
            self.report(d.with_note(format!("{article} `{}` can handle {list}", kind.keyword())));
            return;
        };
        if arity == params.len() {
            return;
        }
        if arity == 0 {
            let list = child(node, EVENT_PARAMS)
                .map(|e| span_of(&e))
                .unwrap_or(event.span);
            self.report(
                Diagnostic::error(
                    "E0107",
                    format!("`on {}` doesn't pass a value", event.text),
                    list,
                )
                .with_label("there's nothing to name here")
                .with_fix(Fix::remove("remove the `( )`", list)),
            );
        } else if params.is_empty() {
            let at = event.span.end;
            self.report(
                Diagnostic::error(
                    "E0107",
                    format!("`on {}` passes the time since the last tick", event.text),
                    event.span,
                )
                .with_label("give it a name, like `dt`")
                .with_note("`dt` is in seconds, a `Float`")
                .with_fix(Fix::insert("name it `dt`", at, "(dt)").medium()),
            );
        } else {
            self.report(
                Diagnostic::error(
                    "E0107",
                    format!("`on {}` passes one value, not {}", event.text, params.len()),
                    Span::new(params[1].span.start, params.last().unwrap().span.end),
                )
                .with_label("remove these"),
            );
        }
    }

    fn lower_screen_target(&mut self, node: &SyntaxNode) -> Option<ScreenRef> {
        let path = child(node, PATH_TYPE)?;
        let name = path
            .children()
            .find(|c| c.kind() == NAME_REF)
            .and_then(|n| to_name(&n))?;
        let res = self.resolve_screen(&name);
        let args = child(node, ARG_LIST)
            .map(|a| self.lower_args(&a))
            .unwrap_or_default();
        Some(ScreenRef { name, res, args })
    }

    fn resolve_screen(&mut self, name: &Name) -> Res {
        let found = self.lookup_item(&name.text);
        let screens = self.index.screens(self.file, &self.imports);
        match found {
            Some((file, id)) => {
                let s = &self.index.files[file.index()].items[id.index()];
                match s.tag {
                    ItemTag::Ui(UiKind::Screen) | ItemTag::Ui(UiKind::Game) => Res::Item(file, id),
                    // The app has an imported screen's name: E0104 says so,
                    // and `start` means the screen.
                    ItemTag::Ui(UiKind::App)
                        if matches!(self.imports.get(&name.text), Some((Res::Item(..), _))) =>
                    {
                        self.imports[&name.text].0.clone()
                    }
                    tag => {
                        self.report(
                            Diagnostic::error(
                                "E0106",
                                format!("`{}` is {}, not a screen", name.text, tag.describe()),
                                name.span,
                            )
                            .with_label("`go`, `replace`, `back to` and `start` need a `screen` or a `game`"),
                        );
                        Res::Error
                    }
                }
            }
            None => {
                let mut d = Diagnostic::error(
                    "E0106",
                    format!("there's no screen called `{}`", name.text),
                    name.span,
                );
                if let Some(s) = closest(&name.text, screens.iter().map(String::as_str)) {
                    d = d
                        .with_label(format!("did you mean `{s}`?"))
                        .with_fix(replace_fix(
                            format!("use `{s}`"),
                            name.span,
                            s,
                            Confidence::Medium,
                        ));
                } else {
                    d = d.with_label("not declared anywhere");
                }
                if !screens.is_empty() {
                    let list = screens.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>();
                    d = d.with_note(format!("the screens are {}", list.join(", ")));
                }
                self.report(d);
                Res::Error
            }
        }
    }

    // -------------------------------------------------------------- types

    fn lower_type(&mut self, node: &SyntaxNode) -> TypeId {
        let span = span_of(node);
        let t = match node.kind() {
            PATH_TYPE => {
                let path: Vec<Name> = node
                    .children()
                    .filter(|c| c.kind() == NAME_REF)
                    .filter_map(|c| to_name(&c))
                    .collect();
                let args = child(node, GENERIC_ARGS)
                    .map(|g| {
                        g.children()
                            .filter(|c| is_type_node(c.kind()))
                            .map(|c| self.lower_type(&c))
                            .collect()
                    })
                    .unwrap_or_default();
                let res = match path.first() {
                    Some(first) if path.len() == 1 => self.resolve_type(first),
                    // `charts.Bar`: check the module; members come with the type checker.
                    Some(first) => self.resolve_value(first, Role::Value),
                    None => Res::Error,
                };
                TypeRef::Path { path, res, args }
            }
            OPTIONAL_TYPE => match first_type(node) {
                Some(inner) => TypeRef::Optional(self.lower_type(&inner)),
                None => TypeRef::Missing,
            },
            PAREN_TYPE => match first_type(node) {
                Some(inner) => return self.lower_type(&inner),
                None => TypeRef::Missing,
            },
            FN_TYPE => {
                let params = node
                    .children()
                    .filter(|c| is_type_node(c.kind()))
                    .map(|c| self.lower_type(&c))
                    .collect();
                let (is_async, ret, err) = self.lower_sig(node);
                TypeRef::Fn {
                    params,
                    is_async,
                    ret,
                    err,
                }
            }
            _ => TypeRef::Missing,
        };
        self.alloc_type(t, span)
    }

    fn resolve_type(&mut self, name: &Name) -> Res {
        if self.generics.contains(&name.text) {
            return Res::Generic(name.text.clone());
        }
        if let Some((file, id)) = self.lookup_item(&name.text) {
            let s = &self.index.files[file.index()].items[id.index()];
            if s.tag.is_type() {
                return Res::Item(file, id);
            }
            self.report(
                Diagnostic::error(
                    "E0103",
                    format!("`{}` is {}, not a type", name.text, s.tag.describe()),
                    name.span,
                )
                .with_label("a type is expected here"),
            );
            return Res::Error;
        }
        if let Some((res, _)) = self.imports.get(&name.text) {
            return res.clone();
        }
        if let Some(b) = self.builtin(&name.text) {
            if b.is_type() {
                return Res::Builtin(b);
            }
            if let Some((file, id)) = self.index.std_type(&name.text) {
                return Res::Item(file, id);
            }
            self.report(
                Diagnostic::error(
                    "E0103",
                    format!("`{}` is a built-in view, not a type", name.text),
                    name.span,
                )
                .with_label("a type is expected here"),
            );
            return Res::Error;
        }
        if let Some((file, id)) = self.index.std_type(&name.text) {
            return Res::Item(file, id);
        }
        let candidates = self.type_names();
        let mut d = Diagnostic::error(
            "E0103",
            format!("there's no type called `{}`", name.text),
            name.span,
        );
        if let Some(i) = idioms::type_name(&name.text) {
            d = d
                .with_label(if i.rename {
                    format!("Twila calls it `{}`", i.twila)
                } else {
                    "Twila says this another way".to_string()
                })
                .with_note(i.note);
            if i.rename {
                d = d.with_fix(replace_fix(
                    format!("use `{}`", i.twila),
                    name.span,
                    i.twila,
                    Confidence::High,
                ));
            }
        } else if let Some(s) = closest(&name.text, candidates.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `{s}`?"))
                .with_fix(replace_fix(
                    format!("use `{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else {
            d = d.with_label("not declared anywhere");
            if let Some(m) = self.module_exporting(&name.text) {
                d = d
                    .with_note(format!("`{}` comes from the `{m}` module", name.text))
                    .with_fix(
                        Fix::insert(format!("add `use {m}`"), 0, format!("use {m}\n\n")).medium(),
                    );
            }
        }
        self.report(d);
        Res::Error
    }

    // -------------------------------------------------------------- names

    fn builtin(&self, name: &str) -> Option<&'static Builtin> {
        let game = self.ui.kind == Some(UiKind::Game);
        PRELUDE.iter().find_map(|(b, only)| {
            let usable = match only {
                Only::Everywhere => true,
                Only::Games => game,
                Only::Tests => self.in_test,
            };
            (b.name == name && usable).then_some(b)
        })
    }

    fn lookup_item(&self, name: &str) -> Option<(FileId, ItemId)> {
        if let Some((id, _)) = self.summary().find(name) {
            return Some((self.file, id));
        }
        match self.imports.get(name) {
            Some((Res::Item(f, i), _)) => Some((*f, *i)),
            _ => None,
        }
    }

    fn lookup_local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(n, _)| n == name)
            .map(|(_, id)| *id)
    }

    fn resolve_value(&mut self, name: &Name, role: Role) -> Res {
        if let Some(id) = self.lookup_local(&name.text) {
            return Res::Local(id);
        }
        if let Some(item) = self.adt.item {
            if self.adt.names.contains(&name.text) {
                return Res::AdtMember(self.file, item, name.text.clone());
            }
            // `type_` in a method is the field `type`.
            let bare = member_name(name.clone()).text;
            if self.adt.names.contains(&bare) {
                return Res::AdtMember(self.file, item, bare);
            }
        }
        if let Some(item) = self.ui.item
            && let Some(r) = self.ui.names.get(&name.text)
        {
            return Res::UiMember(self.file, item, *r);
        }
        if let Some((file, id)) = self.lookup_item(&name.text) {
            return Res::Item(file, id);
        }
        if let Some((res, _)) = self.imports.get(&name.text) {
            return res.clone();
        }
        if let Some(b) = self.builtin(&name.text) {
            return Res::Builtin(b);
        }
        if self.generics.contains(&name.text) {
            return Res::Generic(name.text.clone());
        }
        self.unresolved(name, role);
        Res::Error
    }

    fn unresolved(&mut self, name: &Name, role: Role) {
        let capital = name.text.starts_with(|c: char| c.is_uppercase());
        if role == Role::Callee && self.in_view && capital {
            let views = self.view_names();
            let mut d = Diagnostic::error(
                "E0101",
                format!("there's no view called `{}`", name.text),
                name.span,
            );
            if let Some(i) = idioms::view(&name.text) {
                d = d
                    .with_label(if i.rename {
                        format!("Twila's is `{}`", i.twila)
                    } else {
                        "Twila says this another way".to_string()
                    })
                    .with_note(i.note);
                if i.rename {
                    d = d.with_fix(replace_fix(
                        format!("use `{}`", i.twila),
                        name.span,
                        i.twila,
                        Confidence::Medium,
                    ));
                }
            } else if let Some(s) = closest(&name.text, views.iter().map(String::as_str)) {
                d = d
                    .with_label(format!("did you mean `{s}`?"))
                    .with_fix(replace_fix(
                        format!("use `{s}`"),
                        name.span,
                        s,
                        Confidence::Medium,
                    ));
            } else {
                d = d
                    .with_label("not a built-in view or a `component`")
                    .with_note("to make your own, declare `component Name { view { ... } }`");
            }
            self.report(d);
            return;
        }
        // A name only the prelude of another context has.
        let elsewhere = PRELUDE
            .iter()
            .find(|(b, only)| b.name == name.text && *only != Only::Everywhere);
        if let Some((_, only)) = elsewhere {
            let place = match only {
                Only::Games => "inside a `game`",
                _ => "inside a `test`",
            };
            self.report(
                Diagnostic::error(
                    "E0102",
                    format!("`{}` only works {place}", name.text),
                    name.span,
                )
                .with_label("not available here"),
            );
            return;
        }
        let candidates = self.value_names();
        let mut d = Diagnostic::error(
            "E0102",
            format!("there's nothing called `{}` here", name.text),
            name.span,
        );
        if let Some(i) = idioms::value(&name.text) {
            d = d
                .with_label(if i.rename {
                    format!("Twila says `{}`", i.twila)
                } else {
                    "Twila says this another way".to_string()
                })
                .with_note(i.note);
            // `str(n)` is `"{n}"`.
            if i.twila == "{x}"
                && let Some(args) = self.text[name.span.end as usize..].strip_prefix('(')
            {
                let mut depth = 0usize;
                let close = args.char_indices().find(|&(_, c)| {
                    match c {
                        '(' => depth += 1,
                        ')' if depth == 0 => return true,
                        ')' => depth -= 1,
                        _ => {}
                    }
                    false
                });
                if let Some((at, _)) = close {
                    let inner = args[..at].trim();
                    if !inner.is_empty() && !inner.contains(['"', '\n', ',']) {
                        let end = name.span.end + 1 + at as u32 + 1;
                        d = d.with_fix(replace_fix(
                            format!("write `\"{{{inner}}}\"`"),
                            Span::new(name.span.start, end),
                            &format!("\"{{{inner}}}\""),
                            Confidence::High,
                        ));
                    }
                }
            }
            if i.rename {
                // `console.log(x)` is `log(x)`: the method goes too.
                let rest = &self.text[name.span.end as usize..];
                let method = ["log", "error", "warn", "info", "debug"].iter().find(|m| {
                    rest.strip_prefix('.')
                        .and_then(|r| r.strip_prefix(**m))
                        .is_some_and(|r| r.starts_with('('))
                });
                let span = match method {
                    Some(m) if name.text == "console" => {
                        Span::new(name.span.start, name.span.end + 1 + m.len() as u32)
                    }
                    _ => name.span,
                };
                if name.text == "console" {
                    d.span = span;
                }
                if name.text != "console" || method.is_some() {
                    d = d.with_fix(replace_fix(
                        format!("use `{}`", i.twila),
                        span,
                        i.twila,
                        Confidence::Medium,
                    ));
                }
            }
        } else if let Some(s) = closest(&name.text, candidates.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `{s}`?"))
                .with_fix(replace_fix(
                    format!("use `{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else if let Some(m) = self.module_exporting(&name.text) {
            d = d
                .with_label("not declared anywhere")
                .with_note(format!("`{}` comes from the `{m}` module", name.text))
                .with_fix(
                    Fix::insert(format!("add `use {m}`"), 0, format!("use {m}\n\n")).medium(),
                );
        } else if prelude::std_module(&name.text).is_some() {
            d = d.with_label("this module isn't imported").with_fix(
                Fix::insert(
                    format!("add `use {}`", name.text),
                    0,
                    format!("use {}\n\n", name.text),
                )
                .medium(),
            );
        } else {
            d = d.with_label("not declared anywhere");
        }
        self.report(d);
    }

    fn module_exporting(&self, name: &str) -> Option<&'static str> {
        prelude::STD
            .iter()
            .find(|m| m.types.iter().any(|t| t.name == name))
            .map(|m| m.name)
    }

    fn value_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .scopes
            .iter()
            .flatten()
            .map(|(n, _)| n.clone())
            .collect();
        out.extend(self.adt.names.iter().cloned());
        out.extend(self.ui.names.keys().cloned());
        out.extend(self.summary().items.iter().filter_map(|s| s.name.clone()));
        out.extend(self.imports.keys().cloned());
        let game = self.ui.kind == Some(UiKind::Game);
        out.extend(
            PRELUDE
                .iter()
                .filter(|(_, only)| match only {
                    Only::Everywhere => true,
                    Only::Games => game,
                    Only::Tests => self.in_test,
                })
                .map(|(b, _)| b.name.to_string()),
        );
        out.sort();
        out.dedup();
        out
    }

    fn type_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self.generics.clone();
        out.extend(
            self.summary()
                .items
                .iter()
                .filter(|s| s.tag.is_type())
                .filter_map(|s| s.name.clone()),
        );
        out.extend(
            self.imports
                .iter()
                .filter(|(_, (r, _))| matches!(r, Res::Item(..) | Res::Builtin(_)))
                .map(|(n, _)| n.clone()),
        );
        out.extend(
            PRELUDE
                .iter()
                .filter(|(b, _)| b.is_type())
                .map(|(b, _)| b.name.to_string()),
        );
        out
    }

    fn view_names(&self) -> Vec<String> {
        let mut out: Vec<String> = PRELUDE
            .iter()
            .filter(|(b, _)| b.is_view())
            .map(|(b, _)| b.name.to_string())
            .collect();
        out.extend(
            self.summary()
                .items
                .iter()
                .filter(|s| s.tag == ItemTag::Ui(UiKind::Component))
                .filter_map(|s| s.name.clone()),
        );
        out
    }

    // -------------------------------------------------------------- bodies

    /// A `BLOCK`, `CLOSURE` body or `MATCH_ARM` body: its statements, in a new scope.
    fn lower_block(&mut self, node: &SyntaxNode) -> ExprId {
        let span = span_of(node);
        let mut stmts: Vec<ExprId> = self.with_scope(|this| {
            node.children()
                .filter(|c| c.kind() != CLOSURE_PARAMS)
                .filter_map(|c| this.lower_stmt(&c))
                .collect()
        });
        // A block that ends in code the parser couldn't read (reported
        // already) has no known result: don't say it ends without one.
        let last = node
            .children_with_tokens()
            .filter(|c| {
                !matches!(
                    c.kind(),
                    WHITESPACE | COMMENT | DOC_COMMENT | SEMICOLON | NEWLINE | L_BRACE | R_BRACE
                )
            })
            .last();
        let unread = last.as_ref().is_some_and(|c| match c.as_node() {
            Some(n) => {
                n.kind() == ERROR
                    || (n.kind() == EXPR_STMT && n.children().all(|x| !is_expr_node(x.kind())))
            }
            None => c.kind() == ERROR_TOKEN,
        });
        if unread {
            stmts.push(self.alloc_expr(Expr::Missing, span));
        }
        self.alloc_expr(Expr::Block(stmts), span)
    }

    fn lower_stmt(&mut self, node: &SyntaxNode) -> Option<ExprId> {
        let span = span_of(node);
        let e = match node.kind() {
            LET_DECL | VAR_DECL => {
                let ty = first_type(node).map(|t| self.lower_type(&t));
                // The value is lowered before the name exists: `let x = x + 1`
                // reads an outer `x`.
                let value = first_expr(node).map(|e| self.lower_expr(&e));
                if name_of(node).is_none()
                    && node
                        .children()
                        .filter(|c| c.kind() == ERROR)
                        .flat_map(|c| c.children_with_tokens())
                        .find(|t| !t.kind().is_trivia())
                        .is_some_and(|t| t.kind() == APP_KW)
                {
                    self.app_named = true;
                }
                let name = name_of(node)?;
                let local = self.declare(name, node.kind() == VAR_DECL, false);
                Expr::Let { local, ty, value }
            }
            FOR_STMT => {
                let iter = match first_expr(node) {
                    Some(e) => self.lower_expr(&e),
                    None => self.alloc_expr(Expr::Missing, span),
                };
                let mut names = node
                    .children()
                    .filter(|c| c.kind() == NAME)
                    .filter_map(|n| to_name(&n));
                let name = names.next()?;
                let other = names.next();
                let (local, second, body) = self.with_scope(|this| {
                    let local = this.declare(name, false, false);
                    let second = other.map(|n| this.declare(n, false, false));
                    let body = match child(node, BLOCK) {
                        Some(b) => this.lower_block(&b),
                        None => this.alloc_expr(Expr::Missing, span),
                    };
                    (local, second, body)
                });
                Expr::For {
                    local,
                    second,
                    iter,
                    body,
                }
            }
            WHILE_STMT => {
                let cond = match first_expr(node) {
                    Some(e) => self.lower_expr(&e),
                    None => self.alloc_expr(Expr::Missing, span),
                };
                let body = match child(node, BLOCK) {
                    Some(b) => self.lower_block(&b),
                    None => self.alloc_expr(Expr::Missing, span),
                };
                Expr::While { cond, body }
            }
            BREAK_STMT => Expr::Break,
            CONTINUE_STMT => Expr::Continue,
            RETURN_STMT => Expr::Return(first_expr(node).map(|e| self.lower_expr(&e))),
            THROW_STMT => Expr::Throw(self.lower_opt(first_expr(node), span)),
            GO_STMT | REPLACE_STMT => {
                let target = child(node, SCREEN_TARGET)?;
                let r = self.lower_screen_target(&target)?;
                if node.kind() == GO_STMT {
                    let how = first_expr(node).map(|e| self.lower_expr(&e));
                    Expr::Go(r, how)
                } else {
                    Expr::Replace(r)
                }
            }
            BACK_STMT if first_expr(node).is_some() => {
                let e = first_expr(node).expect("checked");
                Expr::BackWith(self.lower_expr(&e))
            }
            BACK_STMT => {
                let to = child(node, PATH_TYPE)
                    .and_then(|p| p.children().find(|c| c.kind() == NAME_REF))
                    .and_then(|n| to_name(&n))
                    .map(|name| {
                        let res = self.resolve_screen(&name);
                        ScreenRef {
                            name,
                            res,
                            args: Vec::new(),
                        }
                    });
                Expr::Back(to)
            }
            DRAW_STMT => {
                let e = first_expr(node)?;
                Expr::Draw(self.lower_expr(&e))
            }
            EXPR_STMT => return first_expr(node).map(|e| self.lower_expr(&e)),
            ASSIGN_STMT => {
                let mut exprs = node.children().filter(|c| is_expr_node(c.kind()));
                let target = exprs.next()?;
                let value = exprs.next();
                let op = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find_map(|t| match t.kind() {
                        EQ => Some(AssignOp::Set),
                        PLUS_EQ => Some(AssignOp::Add),
                        MINUS_EQ => Some(AssignOp::Sub),
                        STAR_EQ => Some(AssignOp::Mul),
                        SLASH_EQ => Some(AssignOp::Div),
                        _ => None,
                    })
                    .unwrap_or(AssignOp::Set);
                let target = self.lower_expr(&target);
                let value = match value {
                    Some(v) => self.lower_expr(&v),
                    None => self.alloc_expr(Expr::Missing, span),
                };
                Expr::Assign { op, target, value }
            }
            kind if is_expr_node(kind) => return Some(self.lower_expr(node)),
            _ => return None,
        };
        Some(self.alloc_expr(e, span))
    }

    fn lower_opt(&mut self, node: Option<SyntaxNode>, span: Span) -> ExprId {
        match node {
            Some(n) => self.lower_expr(&n),
            None => self.alloc_expr(Expr::Missing, span),
        }
    }

    /// `expect(condition)` in a test (ADR-051): the test fails unless the
    /// condition holds, saying what was expected and what each side of a
    /// comparison was. It becomes
    /// `{ let l = a; let r = b; if !(l == r) { fail("expected `a == b`, but `a` is {l}") } }`,
    /// so both backends run it as plain code and each side runs once.
    fn lower_expect(&mut self, node: &SyntaxNode) -> Option<ExprId> {
        let callee = node.first_child().filter(|c| c.kind() == NAME_REF)?;
        if callee.text() != "expect"
            || self.lookup_local("expect").is_some()
            || self.lookup_item("expect").is_some()
            || self.builtin("expect").is_none()
            || node.children().skip(1).any(|c| c.kind() == CLOSURE)
        {
            return None;
        }
        let args: Vec<SyntaxNode> = child(node, ARG_LIST)?
            .children()
            .filter(|c| c.kind() == ARG)
            .collect();
        let [arg] = args.as_slice() else {
            return None;
        };
        if name_of(arg).is_some() {
            return None;
        }
        let cond = first_expr(arg)?;
        let span = span_of(node);
        let shown = |n: &SyntaxNode| {
            n.text()
                .to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let src = shown(&cond);
        let local = |l: &mut Self, what: &str, value: ExprId, at: Span| {
            let id = l.alloc_local(
                Name {
                    text: format!("expect {what}"),
                    span: at,
                },
                false,
                false,
            );
            let name = l.alloc_expr(
                Expr::Name {
                    name: Name {
                        text: format!("expect {what}"),
                        span: at,
                    },
                    res: Res::Local(id),
                },
                at,
            );
            let set = l.alloc_expr(
                Expr::Let {
                    local: id,
                    ty: None,
                    value: Some(value),
                },
                at,
            );
            (set, name)
        };
        let mut stmts = Vec::new();
        let mut parts = vec![StrPart::Text(format!("expected `{src}`"))];
        let test = match self.compared(&cond) {
            Some((l, op, r)) => {
                // `none`, `[]` and `.case` take their type from the other
                // side, so they stay in the comparison rather than in a `let`.
                let (l, r) = if needs_context(&l) { (r, l) } else { (l, r) };
                let (ls, rs) = (span_of(&l), span_of(&r));
                let lv = self.lower_expr(&l);
                let rv = self.lower_expr(&r);
                let (set_l, read_l) = local(self, "left", lv, ls);
                stmts.push(set_l);
                let read_r = if needs_context(&r) {
                    rv
                } else {
                    let (set_r, read_r) = local(self, "right", rv, rs);
                    stmts.push(set_r);
                    read_r
                };
                parts.push(StrPart::Text(format!(", but `{}` is ", shown(&l))));
                let shown_l = self.reread(read_l, ls);
                parts.push(StrPart::Expr(shown_l));
                if !matches!(r.kind(), LITERAL | STRING | LIST_LIT) && !needs_context(&r) {
                    parts.push(StrPart::Text(format!(" and `{}` is ", shown(&r))));
                    let shown_r = self.reread(read_r, rs);
                    parts.push(StrPart::Expr(shown_r));
                }
                self.alloc_expr(
                    Expr::Binary {
                        op,
                        lhs: read_l,
                        rhs: read_r,
                    },
                    span_of(&cond),
                )
            }
            None => self.lower_expr(&cond),
        };
        let not = self.alloc_expr(
            Expr::Unary {
                op: UnOp::Not,
                expr: test,
            },
            span,
        );
        let text = self.alloc_expr(Expr::Str(parts), span);
        let fail = self.alloc_expr(
            Expr::Fail(vec![Arg {
                name: None,
                value: text,
            }]),
            span,
        );
        let check = self.alloc_expr(
            Expr::If {
                cond: Cond::Expr(not),
                then: fail,
                else_: None,
            },
            span,
        );
        stmts.push(check);
        Some(self.alloc_expr(Expr::Block(stmts), span))
    }

    /// Another read of a local `expect` made, for its message.
    fn reread(&mut self, read: ExprId, at: Span) -> ExprId {
        let Expr::Name { name, res } = &self.m.exprs[read.index()] else {
            return read;
        };
        let e = Expr::Name {
            name: name.clone(),
            res: res.clone(),
        };
        self.alloc_expr(e, at)
    }

    /// `a == b` (or `!=`, `<`, `>`, `<=`, `>=`): its sides and operator.
    fn compared(&self, n: &SyntaxNode) -> Option<(SyntaxNode, BinOp, SyntaxNode)> {
        if n.kind() != BIN_EXPR {
            return None;
        }
        let op = n
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| !t.kind().is_trivia() && t.kind() != NEWLINE)
            .map(|t| t.kind())?;
        let op = match op {
            EQ2 => BinOp::Eq,
            BANG_EQ => BinOp::Ne,
            LT => BinOp::Lt,
            LT_EQ => BinOp::Le,
            GT => BinOp::Gt,
            GT_EQ => BinOp::Ge,
            _ => return None,
        };
        let mut xs = n.children().filter(|c| is_expr_node(c.kind()));
        Some((xs.next()?, op, xs.next()?))
    }

    fn lower_args(&mut self, list: &SyntaxNode) -> Vec<Arg> {
        list.children()
            .filter(|c| c.kind() == ARG)
            .map(|a| {
                let name = name_of(&a).map(member_name);
                let value = self.lower_opt(first_expr(&a), span_of(&a));
                Arg { name, value }
            })
            .collect()
    }

    pub(crate) fn lower_expr(&mut self, node: &SyntaxNode) -> ExprId {
        let span = span_of(node);
        let e = match node.kind() {
            LITERAL => {
                let t = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia());
                match t.as_ref().map(|t| t.kind()) {
                    Some(INT) => Expr::Literal(Literal::Int(t.unwrap().text().to_string())),
                    Some(FLOAT) => Expr::Literal(Literal::Float(t.unwrap().text().to_string())),
                    Some(DOT) => Expr::Literal(Literal::Float(format!("0{}", node.text()))),
                    Some(TRUE_KW) => Expr::Literal(Literal::Bool(true)),
                    Some(FALSE_KW) => Expr::Literal(Literal::Bool(false)),
                    Some(NONE_KW) => Expr::Literal(Literal::None),
                    Some(COLOR) => Expr::Literal(Literal::Color(t.unwrap().text().to_string())),
                    _ => Expr::Missing,
                }
            }
            STRING => Expr::Str(self.lower_string(node)),
            NAME_REF => return self.lower_name_ref(node, Role::Value),
            IMPLICIT_MEMBER => match node
                .children()
                .find(|c| c.kind() == NAME_REF)
                .and_then(|n| to_name(&n))
            {
                Some(n) => Expr::ImplicitMember(n),
                None => Expr::Missing,
            },
            // `$` and a place: a name, `app`, then `.field` and `[index]`.
            BINDING => match first_expr(node) {
                Some(place) => Expr::Binding(self.lower_expr(&place)),
                None => Expr::Missing,
            },
            PAREN_EXPR => return self.lower_opt(first_expr(node), span),
            POINT_LIT => {
                let mut xs = node.children().filter(|c| is_expr_node(c.kind()));
                let (a, b) = (xs.next(), xs.next());
                let x = self.lower_opt(a, span);
                let y = self.lower_opt(b, span);
                Expr::Point(x, y)
            }
            LIST_LIT => Expr::List(
                node.children()
                    .filter(|c| is_expr_node(c.kind()))
                    .map(|c| self.lower_expr(&c))
                    .collect(),
            ),
            MAP_LIT => Expr::Map(
                node.children()
                    .filter(|c| c.kind() == MAP_ENTRY)
                    .map(|entry| {
                        let mut xs = entry.children().filter(|c| is_expr_node(c.kind()));
                        let (k, v) = (xs.next(), xs.next());
                        let es = span_of(&entry);
                        (self.lower_opt(k, es), self.lower_opt(v, es))
                    })
                    .collect(),
            ),
            IF_EXPR => return self.lower_if(node),
            MATCH_EXPR => {
                let scrutinee = self.lower_opt(first_expr(node), span);
                let arms = node
                    .children()
                    .filter(|c| c.kind() == MATCH_ARM)
                    .map(|a| self.lower_arm(&a))
                    .collect();
                Expr::Match { scrutinee, arms }
            }
            BACKGROUND_EXPR => {
                // A background block runs on another thread: `it` from an
                // outer closure isn't its parameter.
                let saved = std::mem::take(&mut self.closures);
                let body = self.lower_opt(child(node, BLOCK), span);
                self.closures = saved;
                Expr::Background(body)
            }
            FAIL_EXPR => Expr::Fail(
                child(node, ARG_LIST)
                    .map(|a| self.lower_args(&a))
                    .unwrap_or_default(),
            ),
            CLOSURE => return self.lower_closure(node),
            BLOCK => return self.lower_block(node),
            FIELD_EXPR => {
                let base_node = first_expr(node);
                let name = node
                    .children()
                    .filter(|c| c.kind() == NAME_REF)
                    .last()
                    .and_then(|n| to_name(&n))
                    .map(member_name);
                let optional = token(node, QUESTION_DOT).is_some();
                let base = self.lower_opt(base_node, span);
                match name {
                    Some(name) => {
                        if matches!(self.m.expr(base), Expr::AppRef) {
                            self.check_app_member(&name);
                        }
                        Expr::Field {
                            base,
                            name,
                            optional,
                        }
                    }
                    None => return base,
                }
            }
            CALL_EXPR => {
                if let Some(e) = self.lower_expect(node) {
                    return e;
                }
                let callee_node = node.first_child();
                let callee = match &callee_node {
                    // `with(items: x)` in a `type`'s method is `self.with(...)`.
                    Some(c) if c.kind() == NAME_REF && self.bare_with(c) => {
                        let at = span_of(c);
                        let base = self.alloc_expr(Expr::SelfRef, at);
                        let name = Name {
                            text: "with".into(),
                            span: at,
                        };
                        self.alloc_expr(
                            Expr::Field {
                                base,
                                name,
                                optional: false,
                            },
                            at,
                        )
                    }
                    Some(c) if c.kind() == NAME_REF => self.lower_name_ref(c, Role::Callee),
                    Some(c) if is_expr_node(c.kind()) => self.lower_expr(c),
                    _ => self.alloc_expr(Expr::Missing, span),
                };
                let generic_args = child(node, GENERIC_ARGS)
                    .map(|g| {
                        g.children()
                            .filter(|c| is_type_node(c.kind()))
                            .map(|c| self.lower_type(&c))
                            .collect()
                    })
                    .unwrap_or_default();
                let args = child(node, ARG_LIST)
                    .map(|a| self.lower_args(&a))
                    .unwrap_or_default();
                let trailing = node
                    .children()
                    .skip(1)
                    .find(|c| c.kind() == CLOSURE)
                    .map(|c| self.lower_closure(&c));
                Expr::Call {
                    callee,
                    generic_args,
                    args,
                    trailing,
                }
            }
            INDEX_EXPR => {
                let mut xs = node.children().filter(|c| is_expr_node(c.kind()));
                let (b, i) = (xs.next(), xs.next());
                let base = self.lower_opt(b, span);
                let index = self.lower_opt(i, span);
                Expr::Index { base, index }
            }
            BIN_EXPR | RANGE_EXPR => {
                let mut xs = node.children().filter(|c| is_expr_node(c.kind()));
                let (l, r) = (xs.next(), xs.next());
                let op_kind = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia() && t.kind() != NEWLINE)
                    .map(|t| t.kind());
                let lhs = self.lower_opt(l, span);
                let rhs = self.lower_opt(r, span);
                let op = match op_kind {
                    Some(PLUS) => BinOp::Add,
                    Some(MINUS) => BinOp::Sub,
                    Some(STAR) => BinOp::Mul,
                    Some(SLASH) => BinOp::Div,
                    Some(PERCENT) => BinOp::Rem,
                    Some(EQ2) => BinOp::Eq,
                    Some(BANG_EQ) => BinOp::Ne,
                    Some(LT) => BinOp::Lt,
                    Some(LT_EQ) => BinOp::Le,
                    Some(GT) => BinOp::Gt,
                    Some(GT_EQ) => BinOp::Ge,
                    Some(AMP2) => BinOp::And,
                    Some(PIPE2) => BinOp::Or,
                    Some(QUESTION2) => BinOp::Coalesce,
                    Some(DOT2) => {
                        return self.alloc_expr(
                            Expr::Range {
                                lhs,
                                rhs,
                                inclusive: true,
                            },
                            span,
                        );
                    }
                    Some(DOT2_LT) => {
                        return self.alloc_expr(
                            Expr::Range {
                                lhs,
                                rhs,
                                inclusive: false,
                            },
                            span,
                        );
                    }
                    _ => return self.alloc_expr(Expr::Missing, span),
                };
                Expr::Binary { op, lhs, rhs }
            }
            PREFIX_EXPR => {
                let op = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia())
                    .map(|t| t.kind());
                // `await go Pick()`: the `go` is a statement node.
                let inner = match child(node, GO_STMT) {
                    Some(g) => self
                        .lower_stmt(&g)
                        .unwrap_or_else(|| self.alloc_expr(Expr::Missing, span)),
                    None => self.lower_opt(first_expr(node), span),
                };
                match op {
                    Some(MINUS) => Expr::Unary {
                        op: UnOp::Neg,
                        expr: inner,
                    },
                    Some(BANG) => Expr::Unary {
                        op: UnOp::Not,
                        expr: inner,
                    },
                    Some(TRY_KW) => Expr::Try(inner),
                    Some(AWAIT_KW) => Expr::Await(inner),
                    _ => Expr::Missing,
                }
            }
            CATCH_EXPR => {
                let expr = self.lower_opt(first_expr(node), span);
                let (binding, handler) = self.with_scope(|this| {
                    let binding = name_of(node).map(|n| this.declare(n, false, false));
                    let handler = this.lower_opt(child(node, BLOCK), span);
                    (binding, handler)
                });
                Expr::Catch {
                    expr,
                    binding,
                    handler,
                }
            }
            _ => Expr::Missing,
        };
        self.alloc_expr(e, span)
    }

    /// `"card/{last4}"` as a pattern: each `{name}` takes what's there.
    fn text_pattern(&mut self, node: &SyntaxNode) -> Vec<TextPat> {
        let mut parts = Vec::new();
        for e in node.children_with_tokens() {
            match e {
                rowan::NodeOrToken::Token(t) if t.kind() == STRING_TEXT => {
                    parts.push(TextPat::Text(unescape(t.text())));
                }
                rowan::NodeOrToken::Node(n) if n.kind() == INTERP => {
                    let name = first_expr(&n)
                        .filter(|e| e.kind() == NAME_REF)
                        .and_then(|e| to_name(&e));
                    let after_bind = matches!(parts.last(), Some(TextPat::Bind(_)));
                    match name {
                        Some(name) if !after_bind => {
                            let l = self.declare(name, false, false);
                            parts.push(TextPat::Bind(l));
                        }
                        _ => {
                            let span = span_of(&n);
                            let d = if after_bind {
                                Diagnostic::error(
                                    "E0131",
                                    "two names side by side in a text pattern can't be told apart",
                                    span,
                                )
                                .with_label("put some text between them, like `{a}/{b}`")
                            } else {
                                Diagnostic::error(
                                    "E0131",
                                    "in a text pattern, `{ }` holds a name to take the text that's there",
                                    span,
                                )
                                .with_label("write a new name here, like `{id}`")
                            };
                            self.report(d);
                        }
                    }
                }
                _ => {}
            }
        }
        parts
    }

    fn lower_string(&mut self, node: &SyntaxNode) -> Vec<StrPart> {
        let mut parts = Vec::new();
        for e in node.children_with_tokens() {
            match e {
                rowan::NodeOrToken::Token(t) if t.kind() == STRING_TEXT => {
                    parts.push(StrPart::Text(unescape(t.text())));
                }
                rowan::NodeOrToken::Node(n) if n.kind() == INTERP => {
                    let s = span_of(&n);
                    let e = self.lower_opt(first_expr(&n), s);
                    parts.push(StrPart::Expr(e));
                }
                _ => {}
            }
        }
        parts
    }

    fn lower_name_ref(&mut self, node: &SyntaxNode, role: Role) -> ExprId {
        let span = span_of(node);
        let Some(tok) = name_token(node) else {
            return self.alloc_expr(Expr::Missing, span);
        };
        let name = Name {
            text: tok.text().to_string(),
            span: tok_span(&tok),
        };
        let e = match tok.kind() {
            SELF_KW => {
                if !self.in_method {
                    self.report(
                        Diagnostic::error(
                            "E0105",
                            "`self` only works inside a method of a `type` or `entity`",
                            name.span,
                        )
                        .with_label("there's no `self` here")
                        .with_note(if self.ui.item.is_some() {
                            "in an app, screen, component or game, use state and parameters by name"
                        } else {
                            "methods are `fn`s declared inside a `type { }` or `entity { }`"
                        }),
                    );
                }
                Expr::SelfRef
            }
            APP_KW => Expr::AppRef,
            IT_KW => Expr::Name {
                res: self.resolve_it(&name),
                name,
            },
            _ => Expr::Name {
                res: self.resolve_value(&name, role),
                name,
            },
        };
        self.alloc_expr(e, span)
    }

    /// A call of `with` by itself inside a `type`'s method, where nothing
    /// else is called `with`.
    fn bare_with(&self, node: &SyntaxNode) -> bool {
        self.in_method
            && self.adt.is_type
            && name_token(node).is_some_and(|t| t.kind() == IDENT && t.text() == "with")
            && self.lookup_local("with").is_none()
            && !self.adt.names.iter().any(|n| n == "with")
    }

    fn resolve_it(&mut self, name: &Name) -> Res {
        let Some(frame) = self.closures.last() else {
            self.report(
                Diagnostic::error(
                    "E0105",
                    "`it` only works inside a `{ }` block passed to a call",
                    name.span,
                )
                .with_label("there's no block here for `it` to come from")
                .with_note("for example `todos.filter { it.done }`: `it` is each todo in turn"),
            );
            return Res::Error;
        };
        if let Some(explicit) = frame.explicit.clone() {
            let block = frame.span;
            let line = line_of(self.text, block.start);
            self.report(
                Diagnostic::error(
                    "E0105",
                    format!("this block names its value `{explicit}`, so `it` isn't set"),
                    name.span,
                )
                .with_label(format!("use `{explicit}` here"))
                .with_secondary(
                    Span::at(block.start),
                    format!("the block on line {line} starts here"),
                )
                .with_fix(replace_fix(
                    format!("use `{explicit}`"),
                    name.span,
                    &explicit,
                    Confidence::High,
                )),
            );
            return Res::Error;
        }
        if let Some(id) = frame.it {
            return Res::Local(id);
        }
        let id = self.alloc_local(name.clone(), false, false);
        self.closures.last_mut().unwrap().it = Some(id);
        Res::Local(id)
    }

    fn check_app_member(&mut self, name: &Name) {
        if self.app_named {
            return;
        }
        let Some((file, id)) = self.index.app_for(self.file) else {
            return;
        };
        let app = &self.index.files[file.index()].items[id.index()];
        if app.members.iter().any(|m| m == &name.text) {
            return;
        }
        let app_name = app.name.clone().unwrap_or_default();
        let mut d = Diagnostic::error(
            "E0102",
            format!("the app `{app_name}` has no state called `{}`", name.text),
            name.span,
        );
        if let Some(s) = closest(&name.text, app.members.iter().map(String::as_str)) {
            d = d
                .with_label(format!("did you mean `app.{s}`?"))
                .with_fix(replace_fix(
                    format!("use `app.{s}`"),
                    name.span,
                    s,
                    Confidence::Medium,
                ));
        } else {
            d = d.with_label("not declared in the app").with_note(format!(
                "to share a value between screens, declare `state {}` in `app {app_name}`",
                name.text
            ));
        }
        self.report(d);
    }

    fn lower_closure(&mut self, node: &SyntaxNode) -> ExprId {
        let span = span_of(node);
        let params_node = child(node, CLOSURE_PARAMS);
        self.scopes.push(Vec::new());
        let mut params = Vec::new();
        let mut names = Vec::new();
        if let Some(list) = &params_node {
            for p in list.children().filter(|c| c.kind() == CLOSURE_PARAM) {
                let binding = token(&p, DOLLAR).is_some();
                if let Some(n) = name_of(&p) {
                    names.push(n.clone());
                    params.push(self.declare(n, binding, binding));
                }
            }
        }
        self.check_unique(&names);
        self.closures.push(ClosureFrame {
            explicit: names.first().map(|n| n.text.clone()),
            it: None,
            span,
        });
        let body = self.lower_block(node);
        let frame = self.closures.pop().unwrap();
        self.scopes.pop();
        let implicit_it = frame.it.is_some();
        if let Some(it) = frame.it {
            params.push(it);
        }
        self.alloc_expr(
            Expr::Closure {
                params,
                implicit_it,
                body,
            },
            span,
        )
    }

    fn lower_if(&mut self, node: &SyntaxNode) -> ExprId {
        let span = span_of(node);
        // `if let .loaded(feed) = state { a } else { b }` is
        // `match state { .loaded(feed) => a, _ => b }`.
        if let Some(c) = child(node, CONDITION)
            && let Some(p) = c
                .children()
                .find(|p| matches!(p.kind(), CASE_PAT | LITERAL_PAT))
        {
            let scrutinee = self.lower_opt(first_expr(&c), span_of(&c));
            let first = self.with_scope(|this| {
                let pats = this
                    .lower_pat(&p)
                    .map(|pat| this.alloc_pat(pat))
                    .into_iter()
                    .collect();
                let body = this.lower_opt(child(node, BLOCK), span);
                Arm { pats, body }
            });
            let otherwise = match child(node, ELSE_BRANCH) {
                Some(e) => match child(&e, IF_EXPR) {
                    Some(nested) => self.lower_if(&nested),
                    None => self.lower_opt(child(&e, BLOCK), span_of(&e)),
                },
                None => self.alloc_expr(Expr::Block(Vec::new()), span),
            };
            let rest = Arm {
                pats: vec![self.alloc_pat(Pat::Wildcard)],
                body: otherwise,
            };
            return self.alloc_expr(
                Expr::Match {
                    scrutinee,
                    arms: vec![first, rest],
                },
                span,
            );
        }
        let (cond, then) = if let Some(c) = child(node, CONDITION) {
            let value = self.lower_opt(first_expr(&c), span_of(&c));
            self.with_scope(|this| {
                let local = match name_of(&c) {
                    Some(n) => this.declare(n, false, false),
                    None => this.alloc_local(
                        Name {
                            text: "_".into(),
                            span: span_of(&c),
                        },
                        false,
                        false,
                    ),
                };
                let then = this.lower_opt(child(node, BLOCK), span);
                (Cond::Let { local, value }, then)
            })
        } else {
            let c = self.lower_opt(first_expr(node), span);
            let then = self.lower_opt(child(node, BLOCK), span);
            (Cond::Expr(c), then)
        };
        let else_ = child(node, ELSE_BRANCH).map(|e| match child(&e, IF_EXPR) {
            Some(nested) => self.lower_if(&nested),
            None => self.lower_opt(child(&e, BLOCK), span_of(&e)),
        });
        self.alloc_expr(Expr::If { cond, then, else_ }, span)
    }

    /// A pattern of a `match` arm or an `if let`, declaring the names it
    /// takes in the scope it's in.
    fn lower_pat(&mut self, p: &SyntaxNode) -> Option<Pat> {
        Some(match p.kind() {
            CASE_PAT => {
                let name = p
                    .children()
                    .find(|c| c.kind() == NAME_REF)
                    .and_then(|n| to_name(&n))?;
                let subs = p
                    .children()
                    .filter(|c| c.kind() == SUB_PAT)
                    .map(|s| {
                        let label = s
                            .children()
                            .find(|c| c.kind() == NAME_REF)
                            .and_then(|n| to_name(&n));
                        let local = name_of(&s).map(|n| self.declare(n, false, false));
                        SubPat { label, local }
                    })
                    .collect();
                Pat::Case { name, subs }
            }
            WILDCARD_PAT => Pat::Wildcard,
            LITERAL_PAT => match child(p, STRING) {
                Some(s) if s.children().any(|c| c.kind() == INTERP) => {
                    Pat::Text(self.text_pattern(&s))
                }
                Some(s) => Pat::Str(
                    s.children_with_tokens()
                        .filter_map(|t| t.into_token())
                        .filter(|t| t.kind() == STRING_TEXT)
                        .map(|t| t.text().to_string())
                        .collect(),
                ),
                None => {
                    let text: String = p
                        .children_with_tokens()
                        .filter_map(|t| t.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .map(|t| t.text().to_string())
                        .collect();
                    Pat::Literal(match text.as_str() {
                        "true" => Literal::Bool(true),
                        "false" => Literal::Bool(false),
                        "none" => Literal::None,
                        t if t.contains('.') => Literal::Float(t.to_string()),
                        t => Literal::Int(t.to_string()),
                    })
                }
            },
            _ => return None,
        })
    }

    fn lower_arm(&mut self, node: &SyntaxNode) -> Arm {
        let span = span_of(node);
        self.with_scope(|this| {
            let mut pats = Vec::new();
            for p in node.children() {
                if let Some(pat) = this.lower_pat(&p) {
                    pats.push(this.alloc_pat(pat));
                }
            }
            let body = match child(node, BLOCK) {
                Some(b) => this.lower_block(&b),
                None => match node
                    .children()
                    .filter(|c| !matches!(c.kind(), CASE_PAT | WILDCARD_PAT | LITERAL_PAT))
                    .last()
                {
                    Some(stmt) => this
                        .lower_stmt(&stmt)
                        .unwrap_or_else(|| this.alloc_expr(Expr::Missing, span)),
                    None => this.alloc_expr(Expr::Missing, span),
                },
            };
            Arm { pats, body }
        })
    }
}

/// Text as written in quotes, with its escapes made into the characters
/// they stand for. The lexer has already reported any it doesn't know;
/// those stay as written.
pub(crate) fn unescape(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(c @ ('"' | '\\' | '{' | '}')) => out.push(c),
            Some('u') if chars.peek() == Some(&'{') => {
                chars.next();
                let hex: String = chars.by_ref().take_while(|c| *c != '}').collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(c) => out.push(c),
                    None => out.push('\u{fffd}'),
                }
            }
            Some(c) => {
                out.push('\\');
                out.push(c);
            }
            None => out.push('\\'),
        }
    }
    out
}
