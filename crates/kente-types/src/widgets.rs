//! Widgets (ADR-045): what the phone can show outside the app.
//!
//! - E0236: a view a widget can't show (a `Button`, a `TextField`, a
//!   `List`...) in a widget's view, or in a component it shows.
//! - E0237: a widget's parameter with no default: the phone shows the
//!   widget with its defaults in the widget gallery and before the app
//!   first updates it.
//! - E0238: `Widgets.update` or `LiveActivity.start` given something that
//!   isn't a widget.

use std::collections::HashSet;

use kente_diagnostics::{Confidence, Diagnostic, Edit, Fix, Span};
use kente_hir::hir::{Expr, ExprId, FileId, ItemId, ItemKind, MemberKind, Res, TypeRef, Ui};
use kente_hir::{File, Program};

/// The views a widget can show: what WidgetKit, Android's RemoteViews and
/// an ongoing notification can all draw.
pub const VIEWS: &[&str] = &[
    "Widget", "Column", "Row", "Stack", "Spacer", "Divider", "Text", "Image", "Icon", "Progress",
    "Badge", "Link",
];

/// Errors by file.
pub fn check(p: &Program, std: FileId, errors: &mut [Vec<Diagnostic>]) {
    let mut seen: HashSet<(FileId, ItemId)> = HashSet::new();
    for (i, f) in p.files.iter().enumerate() {
        let file = FileId(i as u32);
        if file == std {
            continue;
        }
        for (k, item) in f.module.items.iter().enumerate() {
            let ItemKind::Ui(u) = &item.kind else {
                continue;
            };
            if !u.widget {
                continue;
            }
            let name = item.name.as_ref().map_or("", |n| n.text.as_str());
            defaults(f, u, name, &mut errors[i]);
            if let Some(view) = view_of(u) {
                seen.insert((file, ItemId(k as u32)));
                shows(p, std, file, view, name, &mut seen, errors);
            }
        }
        takes_widgets(p, file, f, &mut errors[i]);
    }
}

fn view_of(u: &Ui) -> Option<ExprId> {
    u.members.iter().find_map(|m| match &m.kind {
        MemberKind::View(e) => Some(*e),
        _ => None,
    })
}

// ------------------------------------------------------------- E0236

/// The views under `e` (in `file`): each one a widget can't show is an
/// error; a component it shows is looked into once.
fn shows(
    p: &Program,
    std: FileId,
    file: FileId,
    e: ExprId,
    widget: &str,
    seen: &mut HashSet<(FileId, ItemId)>,
    errors: &mut [Vec<Diagnostic>],
) {
    let m = &p.files[file.index()].module;
    if let Expr::Call {
        callee,
        args,
        trailing,
        ..
    } = m.expr(e)
        && let Expr::Name { name, res } = m.expr(*callee)
    {
        match res {
            Res::Builtin(b) if b.is_view() && !VIEWS.contains(&b.name) => {
                let span = m.expr_spans[e.index()];
                let mut d = Diagnostic::error(
                    "E0236",
                    format!("a widget can't show a `{}`", b.name),
                    name.span,
                )
                .with_label(format!("`{widget}` shows this outside the app"))
                .with_note(
                    "the phone draws a widget without running the app, so it shows only `Column`, `Row`, `Stack`, `Spacer`, `Divider`, `Text`, `Image`, `Icon`, `Progress`, `Badge` and `Link`",
                );
                d = match b.name {
                    "Button" => d.with_note(
                        "a tap on a widget opens its `Widget(link:)`, or a `Link`'s `to:`, in the app's `on open(link)`",
                    ),
                    "Scroll" | "List" | "Grid" => {
                        d.with_note("a widget doesn't scroll: show the first few with `for`")
                    }
                    _ => d,
                };
                if let Some(fix) = fix(m, b.name, span, name.span, args, *trailing) {
                    d = d.with_fix(fix);
                }
                errors[file.index()].push(d);
                return;
            }
            Res::Item(f, id) if p.files[f.index()].path != p.files[std.index()].path => {
                let item = p.files[f.index()].module.item(*id);
                if let ItemKind::Ui(u) = &item.kind
                    && seen.insert((*f, *id))
                    && let Some(view) = view_of(u)
                {
                    shows(p, std, *f, view, widget, seen, errors);
                }
            }
            _ => {}
        }
    }
    for c in m.expr(e).children() {
        shows(p, std, file, c, widget, seen, errors);
    }
}

/// What to write instead: a `Scroll` is a `Column` (or a `Row` across), a
/// `Button`'s label is `Text`; anything else goes.
fn fix(
    m: &kente_hir::hir::Module,
    view: &str,
    span: Span,
    name: Span,
    args: &[kente_hir::hir::Arg],
    trailing: Option<ExprId>,
) -> Option<Fix> {
    let edit = |span: Span, insert: &str| Edit {
        span,
        insert: insert.to_string(),
    };
    match view {
        "Scroll" => {
            let across = args.iter().any(|a| {
                a.name.as_ref().is_some_and(|n| n.text == "axis")
                    && matches!(m.expr(a.value), Expr::ImplicitMember(c) if c.text == "horizontal")
            });
            // Only `axis:` and the content: other arguments are a scroll's.
            if args.iter().any(|a| {
                a.name
                    .as_ref()
                    .is_some_and(|n| n.text != "axis" && n.text != "content")
            }) {
                return None;
            }
            let to = if across { "Row" } else { "Column" };
            let mut edits = vec![edit(name, to)];
            // `Scroll(axis: .horizontal) { ... }` is `Row { ... }`.
            if let (Some(first), Some(t)) = (args.first(), trailing)
                && args.len() == 1
            {
                let open = Span::new(name.end, m.expr_spans[first.value.index()].end + 1);
                let body = m.expr_spans[t.index()];
                if open.end <= body.start {
                    edits.push(edit(open, ""));
                }
            }
            Some(Fix {
                title: format!("show it in a `{to}`"),
                confidence: Confidence::Medium,
                edits,
            })
        }
        "Button" => {
            let label = args.first().filter(|a| a.name.is_none())?;
            let label = m.expr_spans[label.value.index()];
            let end = trailing.map_or(span.end, |t| m.expr_spans[t.index()].end);
            Some(Fix {
                title: "show its label as `Text`".into(),
                confidence: Confidence::Medium,
                edits: vec![edit(name, "Text"), edit(Span::new(label.end, end), ")")],
            })
        }
        _ => {
            let end = trailing.map_or(span.end, |t| m.expr_spans[t.index()].end.max(span.end));
            Some(Fix {
                title: format!("leave out the `{view}`"),
                confidence: Confidence::Medium,
                edits: vec![edit(Span::new(span.start, end), "")],
            })
        }
    }
}

// ------------------------------------------------------------- E0237

fn defaults(f: &File, u: &Ui, widget: &str, out: &mut Vec<Diagnostic>) {
    let m = &f.module;
    for p in &u.params {
        if p.default.is_some() {
            continue;
        }
        let local = m.local(p.local);
        let mut d = Diagnostic::error(
            "E0237",
            format!("the widget's `{}` needs a default", local.name.text),
            local.name.span,
        )
        .with_label("the phone shows the widget with its defaults first")
        .with_note(format!(
            "the widget gallery, and a fresh install until the app calls `Widgets.update({widget}(...))`, show `{widget}` with its defaults: give each parameter one, like a sample"
        ));
        if let Some(ty) = p.ty
            && let Some(value) = empty(m, ty)
        {
            let at = m.type_spans[ty.index()].end;
            d = d.with_fix(Fix {
                title: format!("give it `{value}`"),
                confidence: Confidence::Medium,
                edits: vec![Edit {
                    span: Span::new(at, at),
                    insert: format!(" = {value}"),
                }],
            });
        }
        out.push(d);
    }
}

/// A plain default for a type that has one.
fn empty(m: &kente_hir::hir::Module, ty: kente_hir::hir::TypeId) -> Option<&'static str> {
    match m.ty(ty) {
        TypeRef::Optional(_) => Some("none"),
        TypeRef::Path { path, .. } => match path.last()?.text.as_str() {
            "String" => Some("\"\""),
            "Int" => Some("0"),
            "Float" => Some("0.0"),
            "Bool" => Some("false"),
            "List" => Some("[]"),
            _ => None,
        },
        _ => None,
    }
}

// ------------------------------------------------------------- E0238

/// `Widgets.update(x)` and `LiveActivity.start(x)`: `x` is a widget.
fn takes_widgets(p: &Program, file: FileId, f: &File, out: &mut Vec<Diagnostic>) {
    let m = &f.module;
    for e in &m.exprs {
        let Expr::Call { callee, args, .. } = e else {
            continue;
        };
        let Expr::Field { base, name, .. } = m.expr(*callee) else {
            continue;
        };
        let call = match m.expr(*base) {
            Expr::Name {
                res: Res::Builtin(b),
                ..
            } => format!("{}.{}", b.name, name.text),
            _ => continue,
        };
        if !matches!(call.as_str(), "Widgets.update" | "LiveActivity.start") {
            continue;
        }
        let Some(arg) = args.first() else { continue };
        let span = m.expr_spans[arg.value.index()];
        let mut d = Diagnostic::error("E0238", format!("`{call}` takes a widget"), span);
        match m.expr(arg.value) {
            Expr::Call { callee, .. } => match m.expr(*callee) {
                Expr::Name {
                    res: Res::Item(fi, id),
                    name: used,
                } => {
                    let item = p.files[fi.index()].module.item(*id);
                    let ItemKind::Ui(u) = &item.kind else {
                        continue;
                    };
                    if u.widget {
                        continue;
                    }
                    d = d
                        .with_label(format!("`{}` is a {}", used.text, u.kind.keyword()))
                        .with_note("the phone draws a widget outside the app: declare it `widget`");
                    if *fi == file
                        && let Some(n) = &item.name
                        && u.kind == kente_hir::hir::UiKind::Component
                    {
                        let kw = Span::new(n.span.start.saturating_sub(10), n.span.start - 1);
                        d = d.with_secondary(n.span, "declared here").with_fix(Fix {
                            title: format!("declare `{}` a `widget`", n.text),
                            confidence: Confidence::Medium,
                            edits: vec![Edit {
                                span: kw,
                                insert: "widget".into(),
                            }],
                        });
                    }
                }
                _ => {
                    d = d.with_label("this isn't a widget").with_note(
                        "pass a call of a `widget`: `Widgets.update(DataLeft(plan: plan))`",
                    );
                }
            },
            _ => {
                d = d
                    .with_label("this isn't a widget")
                    .with_note("pass a call of a `widget`: `Widgets.update(DataLeft(plan: plan))`");
            }
        }
        out.push(d);
    }
}
