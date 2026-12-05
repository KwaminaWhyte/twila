//! Bidirectional type inference, exhaustiveness, `!` error checking and thread-safety checks.
//!
//! [`check_with`] loads a program together with `std/core.kn`, which declares
//! the built-in types, functions and views in Kente itself, then checks every
//! body. Type errors are E02xx (types), E03xx (errors and `async`) and E04xx
//! (views).

pub mod bundle;
mod check;
mod ty;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kente_diagnostics::{Diagnostic, LineIndex};
use kente_hir::Program;
use kente_hir::hir::{ExprId, FileId};

pub use check::theme_number;
pub use kente_hir::local_imports;
pub use ty::{Def, FnTy, Ty};

/// The built-ins, as the checker sees them.
pub const STD_SOURCE: &str = include_str!("../std/core.kn");
/// Where `std/core.kn` sits in a [`Program`]. Not a real path.
pub const STD_PATH: &str = "<std>/core.kn";

pub struct Checked {
    pub program: Program,
    /// The file holding `std/core.kn`.
    pub std: FileId,
    /// Type errors, by file.
    errors: Vec<Vec<Diagnostic>>,
    /// The type of every checked expression, with inference finished.
    pub expr_tys: HashMap<(FileId, ExprId), Ty>,
    /// Which argument went to which parameter, at each call.
    pub call_args: HashMap<(FileId, ExprId), CallArgs>,
    /// The type each field and case field of a user `type`, `entity` or
    /// `enum` declares (for decoding JSON into it).
    pub type_tys: HashMap<(FileId, kente_hir::hir::TypeId), Ty>,
}

/// How a call's arguments map to its callee's parameters.
#[derive(Clone, Debug)]
pub struct CallArgs {
    /// The parameter names, in order (`#0`, `#1`, ... for a function value).
    pub params: Vec<String>,
    /// The argument given for each parameter, or `None` for its default.
    pub given: Vec<Option<ExprId>>,
    /// Common view arguments (`gap:`, `padding:`, ...), in source order.
    pub extras: Vec<(String, ExprId)>,
}

impl Checked {
    /// The files the user wrote (not `std/core.kn`).
    pub fn user_files(&self) -> impl Iterator<Item = (FileId, &kente_hir::File)> {
        self.program
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (FileId(i as u32), f))
            .filter(|(id, _)| *id != self.std)
    }

    /// A type as messages write it: `List<Todo>`, `String?`.
    pub fn show(&self, t: &Ty) -> String {
        ty::show(t, &|d: Def| {
            self.program.files[d.file.index()].module.items[d.item.index()]
                .name
                .as_ref()
                .map(|n| n.text.clone())
                .unwrap_or_default()
        })
    }

    /// Syntax and name errors, then type errors on lines that have neither
    /// (those are usually knock-on effects), in source order.
    pub fn diagnostics(&self, file: FileId) -> Vec<&Diagnostic> {
        let f = &self.program.files[file.index()];
        let mut out = f.diagnostics();
        let lines = LineIndex::new(&f.text);
        let bad: Vec<usize> = out.iter().map(|d| lines.line(d.span.start)).collect();
        out.extend(
            self.errors[file.index()]
                .iter()
                .filter(|d| !bad.contains(&lines.line(d.span.start))),
        );
        out.sort_by_key(|d| (d.span.start, d.span.end));
        out
    }
}

/// Load `roots`, the files they import, and `std/core.kn`, then check them.
/// `read` and `list` are as in [`Program::load_with`].
pub fn check_with(
    roots: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<String>,
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
) -> Checked {
    check_parsed(roots, read, list, &|_, text| kente_syntax::parse(text))
}

/// Like [`check_with`], with `parse` giving each file's tree (see
/// [`Program::load_parsed`]). `std/core.kn` is parsed through it too, at
/// [`STD_PATH`].
pub fn check_parsed(
    roots: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<String>,
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
    parse: &dyn Fn(&Path, &str) -> kente_syntax::Parse,
) -> Checked {
    let std_path = PathBuf::from(STD_PATH);
    let mut all = roots.to_vec();
    all.push(std_path.clone());
    let program = Program::load_parsed(
        &all,
        &|p| {
            if p == std_path {
                Some(STD_SOURCE.to_string())
            } else {
                read(p)
            }
        },
        list,
        parse,
    );
    let std = program
        .files
        .iter()
        .position(|f| f.path == std_path)
        .map(|i| FileId(i as u32))
        .expect("std/core.kn is always loaded");
    let mut c = check::Checker::new(&program, std);
    c.run();
    let type_tys = c.field_types();
    let errors = std::mem::take(&mut c.diags);
    let expr_tys = c.finished_types();
    let call_args = std::mem::take(&mut c.call_args);
    drop(c);
    Checked {
        program,
        std,
        errors,
        expr_tys,
        call_args,
        type_tys,
    }
}

/// Load from disk.
pub fn check_files(roots: &[PathBuf]) -> Checked {
    check_with(roots, &|p| std::fs::read_to_string(p).ok(), &|dir| {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        std::fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    })
}

/// A phone's dev build: a [`bundle`] of files, or one file on its own.
pub fn check_bundle(text: &str) -> Checked {
    let Some(files) = bundle::decode(text) else {
        return check_single(text);
    };
    let entry = files[0].0.clone();
    let files: HashMap<PathBuf, String> = files.into_iter().collect();
    check_with(&[entry], &move |p| files.get(p).cloned(), &|_| Vec::new())
}

/// One file on its own, for tests and tools.
pub fn check_single(text: &str) -> Checked {
    let text = text.to_string();
    check_with(
        &[PathBuf::from("main.kn")],
        &move |p| (p == Path::new("main.kn")).then(|| text.clone()),
        &|_| Vec::new(),
    )
}
