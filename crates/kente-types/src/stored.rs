//! `stored.lock` (ADR-026): the fields of an app's stored entities as
//! phones keep them, beside the app's entry file. `kente check` writes it
//! and compares the entities declared now with it, so a change that saved
//! records can't follow is an error (E0217) before it reaches a phone:
//! a field added with no default, or a field's type changed.
//!
//! ```text
//! Payee
//!   id: Id
//!   indexed name: String
//!   phone: String
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use kente_diagnostics::{Confidence, Diagnostic, Edit, Fix, Span};
use kente_hir::hir::{AdtKind, FileId, ItemKind};

use crate::Checked;

/// The lock's file name.
pub const LOCK: &str = "stored.lock";

/// Where an app's lock goes: beside its entry file.
pub fn lock_path(entry: &Path) -> PathBuf {
    entry.parent().unwrap_or(Path::new("")).join(LOCK)
}

/// A field as the lock writes it: `indexed name: String`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LockField {
    name: String,
    ty: String,
    indexed: bool,
}

type Lock = BTreeMap<String, Vec<LockField>>;

fn parse(text: &str) -> Lock {
    let mut out = Lock::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            let name = line.trim().to_string();
            out.entry(name.clone()).or_default();
            current = Some(name);
            continue;
        }
        let (Some(entity), Some((name, ty))) = (&current, line.trim().split_once(':')) else {
            continue;
        };
        let (indexed, name) = match name.trim().strip_prefix("indexed ") {
            Some(n) => (true, n.trim()),
            None => (false, name.trim()),
        };
        out.entry(entity.clone()).or_default().push(LockField {
            name: name.to_string(),
            ty: ty.trim().to_string(),
            indexed,
        });
    }
    out
}

fn write(lock: &Lock) -> String {
    let mut out = String::from(
        "# The stored entities as phones keep them (`kente check` keeps this up to date).\n\
         # Commit it: it's how the compiler knows which changes saved records can follow.\n",
    );
    for (name, fields) in lock {
        out.push('\n');
        out.push_str(name);
        out.push('\n');
        for f in fields {
            let indexed = if f.indexed { "indexed " } else { "" };
            out.push_str(&format!("  {indexed}{}: {}\n", f.name, f.ty));
        }
    }
    out
}

/// A field of a stored entity declared now, with where it's written.
struct Declared {
    lock: LockField,
    was: Option<String>,
    optional: bool,
    has_default: bool,
    /// The type as written, to replace or follow.
    ty_span: Option<Span>,
    name_span: Span,
}

/// Every stored entity in the program: its file, name and fields.
fn declared(c: &Checked) -> Vec<(FileId, String, Vec<Declared>)> {
    let mut out = Vec::new();
    for (file, f) in c.user_files() {
        for item in &f.module.items {
            let (ItemKind::Adt(a), Some(name)) = (&item.kind, &item.name) else {
                continue;
            };
            if a.kind != AdtKind::Entity || !a.stored {
                continue;
            }
            let fields = a
                .fields
                .iter()
                .map(|fd| {
                    let ty = fd.ty.and_then(|t| c.type_tys.get(&(file, t)));
                    Declared {
                        lock: LockField {
                            name: fd.name.text.clone(),
                            ty: ty.map(|t| c.show(t)).unwrap_or_default(),
                            indexed: fd.indexed.is_some(),
                        },
                        was: fd.was.as_ref().map(|w| w.text.clone()),
                        optional: matches!(ty, Some(crate::Ty::Optional(_))),
                        has_default: fd.default.is_some(),
                        ty_span: fd.ty.map(|t| f.module.type_spans[t.index()]),
                        name_span: fd.name.span,
                    }
                })
                .collect();
            out.push((file, name.text.clone(), fields));
        }
    }
    out
}

/// The lock for the program as declared now, keeping entities the old
/// lock has that are gone from the code (phones still have their tables).
/// `None` when nothing is stored.
pub fn lock_text(c: &Checked, old: Option<&str>) -> Option<String> {
    let now = declared(c);
    if now.is_empty() {
        return None;
    }
    let mut lock = old.map(parse).unwrap_or_default();
    for (_, name, fields) in now {
        lock.insert(name, fields.into_iter().map(|f| f.lock).collect());
    }
    Some(write(&lock))
}

/// A value of a simple type, for a new field's default.
fn empty_value(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "String" => "\"\"",
        "Int" => "0",
        "Float" => "0.0",
        "Bool" => "false",
        _ if ty.starts_with("List<") => "[]",
        _ => return None,
    })
}

/// E0217: what saved records (as `lock` says) can't follow.
pub(crate) fn check(c: &Checked, lock: &str) -> Vec<(FileId, Diagnostic)> {
    let lock = parse(lock);
    let mut out = Vec::new();
    for (file, entity, fields) in declared(c) {
        let Some(kept) = lock.get(&entity) else {
            continue;
        };
        for f in &fields {
            let old = kept.iter().find(|k| k.name == f.lock.name).or_else(|| {
                let was = f.was.as_deref()?;
                kept.iter().find(|k| k.name == was)
            });
            let name = &f.lock.name;
            let ty = &f.lock.ty;
            match old {
                Some(old) if old.ty == *ty || *ty == format!("{}?", old.ty) => {}
                Some(old) => {
                    let mut d = Diagnostic::error(
                        "E0217",
                        format!("`{entity}.{name}` was `{}`, so records kept on phones can't be read as `{ty}`", old.ty),
                        f.ty_span.unwrap_or(f.name_span),
                    )
                    .with_label(format!("phones keep `{name}` as `{}`", old.ty))
                    .with_note(format!(
                        "keep the type, or add a new field (`{name}2: {ty} = ...`) and fill it from the old one"
                    ));
                    if let Some(span) = f.ty_span {
                        d = d.with_fix(Fix {
                            title: format!("keep `{}`", old.ty),
                            confidence: Confidence::Medium,
                            edits: vec![Edit {
                                span,
                                insert: old.ty.clone(),
                            }],
                        });
                    }
                    out.push((file, d));
                }
                None if f.optional || f.has_default => {}
                None => {
                    let mut d = Diagnostic::error(
                        "E0217",
                        format!("records of `{entity}` kept on phones have no `{name}`"),
                        f.name_span,
                    )
                    .with_label("a new field needs a value for the records saved before it")
                    .with_note(format!(
                        "give it a default (`{name}: {ty} = ...`), make it optional (`{ty}?`), or if it's an old field renamed, say so: `{name}: {ty} was oldName`"
                    ));
                    if let Some(span) = f.ty_span {
                        d = d.with_fix(match empty_value(ty) {
                            Some(v) => Fix::insert(
                                format!("default to `{v}`"),
                                span.end,
                                format!(" = {v}"),
                            ),
                            None => Fix::insert(format!("make it `{ty}?`"), span.end, "?"),
                        });
                    }
                    out.push((file, d));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_reads_back_what_it_wrote() {
        let mut lock = Lock::new();
        lock.insert(
            "Payee".into(),
            vec![
                LockField {
                    name: "id".into(),
                    ty: "Id".into(),
                    indexed: false,
                },
                LockField {
                    name: "name".into(),
                    ty: "Map<String, Int>".into(),
                    indexed: true,
                },
            ],
        );
        assert_eq!(parse(&write(&lock)), lock);
    }
}
