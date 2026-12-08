//! The outline of a file: its items and what's inside them.

use kente_diagnostics::Span;
use kente_hir::hir::*;

use crate::analysis::Analysis;
use crate::json::{Json, obj};
use crate::text::range_json;

// The protocol's symbol kinds.
const CLASS: u32 = 5;
const METHOD: u32 = 6;
const PROPERTY: u32 = 7;
const FIELD: u32 = 8;
const ENUM: u32 = 10;
const INTERFACE: u32 = 11;
const FUNCTION: u32 = 12;
const CONSTANT: u32 = 14;
const STRUCT: u32 = 23;
const ENUM_MEMBER: u32 = 22;
const MODULE: u32 = 2;

fn symbol(text: &str, name: &str, kind: u32, range: Span, at: Span, children: Vec<Json>) -> Json {
    obj([
        ("name", name.into()),
        ("kind", kind.into()),
        ("range", range_json(text, range)),
        ("selectionRange", range_json(text, at)),
        ("children", Json::Arr(children)),
    ])
}

pub fn document_symbols(a: &Analysis) -> Json {
    let text = a.text();
    let m = &a.c.program.files[a.file.index()].module;
    let leaf = |n: &Name, kind: u32| symbol(text, &n.text, kind, n.span, n.span, Vec::new());
    let mut out = Vec::new();
    for item in &m.items {
        let Some(name) = &item.name else { continue };
        // An item's span covers it whole; never smaller than its name.
        let range = Span::new(
            item.span.start.min(name.span.start),
            item.span.end.max(name.span.end),
        );
        let (kind, children): (u32, Vec<Json>) = match &item.kind {
            ItemKind::Use(_) | ItemKind::Test(..) | ItemKind::Theme(_) => continue,
            ItemKind::Const { .. } => (CONSTANT, Vec::new()),
            ItemKind::Fn(_) => (FUNCTION, Vec::new()),
            ItemKind::Adt(adt) => (
                if adt.kind == AdtKind::Enum {
                    ENUM
                } else {
                    STRUCT
                },
                adt.fields
                    .iter()
                    .map(|f| leaf(&f.name, FIELD))
                    .chain(adt.cases.iter().map(|c| leaf(&c.name, ENUM_MEMBER)))
                    .chain(adt.methods.iter().map(|f| leaf(&f.name, METHOD)))
                    .collect(),
            ),
            ItemKind::Interface(i) => (
                INTERFACE,
                i.fields
                    .iter()
                    .map(|f| leaf(&f.name, FIELD))
                    .chain(i.fns.iter().map(|f| leaf(&f.name, METHOD)))
                    .collect(),
            ),
            ItemKind::Extern(e) => (
                MODULE,
                e.fns.iter().map(|f| leaf(&f.name, METHOD)).collect(),
            ),
            ItemKind::Ui(ui) => (
                CLASS,
                ui.members
                    .iter()
                    .filter_map(|mem| {
                        let kind = match mem.kind {
                            MemberKind::Fn(_) => METHOD,
                            _ => PROPERTY,
                        };
                        mem.kind.name().map(|n| leaf(n, kind))
                    })
                    .collect(),
            ),
        };
        out.push(symbol(text, &name.text, kind, range, name.span, children));
    }
    Json::Arr(out)
}
