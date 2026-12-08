//! Bidirectional type inference, exhaustiveness, `!` error checking and thread-safety checks.
//!
//! [`check_with`] loads a program together with `std/core.kn`, which declares
//! the built-in types, functions and views in Kente itself, then checks every
//! body. Type errors are E02xx (types), E03xx (errors and `async`) and E04xx
//! (views).

pub mod auth;
pub mod bundle;
mod check;
pub mod env;
mod lint;
pub mod packages;
pub mod pay;
pub mod stored;
mod ty;
pub mod widgets;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kente_diagnostics::{Diagnostic, LineIndex};
use kente_hir::Program;
use kente_hir::hir::{ExprId, FileId, LocalId};

pub use check::theme_number;
pub use kente_hir::{Packages, local_imports};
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
    /// Warnings, by file: code that runs but that some people can't use.
    warnings: Vec<Vec<Diagnostic>>,
    /// The type of every checked expression, with inference finished.
    pub expr_tys: HashMap<(FileId, ExprId), Ty>,
    /// Which argument went to which parameter, at each call.
    pub call_args: HashMap<(FileId, ExprId), CallArgs>,
    /// The type of every local (`let`, parameter, loop variable).
    pub local_tys: HashMap<(FileId, LocalId), Ty>,
    /// The type each `.case` was expected to be, even when the case is
    /// misspelled: an editor offers that enum's cases.
    pub implicit_tys: HashMap<(FileId, ExprId), Ty>,
    /// The type each field and case field of a user `type`, `entity` or
    /// `enum` declares (for decoding JSON into it).
    pub type_tys: HashMap<(FileId, kente_hir::hir::TypeId), Ty>,
    /// The app's translations (ADR-024): each `locales/<code>.json` beside
    /// its entry file, by code.
    pub translations: Vec<Translation>,
    /// kente.toml's `[env]` and `[secrets]` tables (ADR-028); empty when
    /// there's no kente.toml beside the entry file.
    pub env: env::EnvSpec,
    /// kente.toml's `[auth.<name>]` sign-in providers (ADR-033).
    pub auth: auth::AuthSpec,
    /// kente.toml's `[pay]` table: Apple Pay and Google Pay (ADR-043).
    pub pay: pay::PaySpec,
}

/// One `locales/<code>.json`: `fr`, `fr-CA`, `ar`.
#[derive(Clone, Debug)]
pub struct Translation {
    pub locale: String,
    pub path: PathBuf,
    pub text: String,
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

    /// Warnings in `file` (they don't stop a run or a build), in source
    /// order. Only for a program with no errors: they'd be noise.
    pub fn warnings(&self, file: FileId) -> Vec<&Diagnostic> {
        if self
            .user_files()
            .any(|(f, _)| !self.diagnostics(f).is_empty())
        {
            return Vec::new();
        }
        let mut out: Vec<&Diagnostic> = self.warnings[file.index()].iter().collect();
        out.sort_by_key(|d| (d.span.start, d.span.end));
        out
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
    check_inner(roots, read, list, parse, None)
}

/// An app's project folder, where `kente.toml`, `assets/`, `locales/` and
/// `mocks/` are: the entry's folder, or its parent when the entry is in a
/// folder called `app` (`stones/app/app.kn` is the project `stones/`). An
/// `app` folder holding its own `kente.toml` is a project itself.
pub fn project_dir(entry: &Path) -> &Path {
    let dir = entry.parent().unwrap_or(Path::new(""));
    if dir.file_name().is_some_and(|n| n == "app") && !dir.join("kente.toml").is_file() {
        dir.parent().unwrap_or(Path::new(""))
    } else {
        dir
    }
}

/// The packages the program at `roots` sees (ADR-035), from the kente.toml
/// and kente.lock in its project folder.
pub fn packages_with(roots: &[PathBuf], read: &dyn Fn(&Path) -> Option<String>) -> Packages {
    let Some(entry) = roots.first() else {
        return Packages::default();
    };
    let dir = project_dir(entry);
    let toml = read(&dir.join("kente.toml"));
    let lock = read(&dir.join(packages::LOCK));
    if toml.is_none() && lock.is_none() {
        return Packages::default();
    }
    packages::resolve_dirs(dir, toml.as_deref(), lock.as_deref())
}

/// [`packages_with`], reading from disk.
pub fn packages_of(entry: &Path) -> Packages {
    packages_with(&[entry.to_path_buf()], &|p| std::fs::read_to_string(p).ok())
}

fn check_inner(
    roots: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<String>,
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
    parse: &dyn Fn(&Path, &str) -> kente_syntax::Parse,
    packages: Option<Packages>,
) -> Checked {
    let std_path = PathBuf::from(STD_PATH);
    let mut all = roots.to_vec();
    all.push(std_path.clone());
    let packages = packages.unwrap_or_else(|| packages_with(roots, read));
    let program = Program::load_packages(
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
        &packages,
    );
    let std = program
        .files
        .iter()
        .position(|f| f.path == std_path)
        .map(|i| FileId(i as u32))
        .expect("std/core.kn is always loaded");
    let toml = roots
        .first()
        .and_then(|e| read(&project_dir(e).join("kente.toml")));
    let env = toml.as_deref().map(env::parse).unwrap_or_default();
    let auth = toml.as_deref().map(auth::parse).unwrap_or_default();
    let pay = toml.as_deref().map(pay::parse).unwrap_or_default();
    let mut c = check::Checker::new(&program, std);
    c.env = toml.is_some().then(|| env.keys());
    c.auth = auth.names().iter().map(|n| n.to_string()).collect();
    c.run();
    let type_tys = c.field_types();
    let mut errors = std::mem::take(&mut c.diags);
    check_fonts(&program, std, roots, list, &mut errors);
    widgets::check(&program, std, &mut errors);
    let expr_tys = c.finished_types();
    let local_tys = c.finished_locals();
    let implicit_tys = c.finished_implicit();
    let call_args = std::mem::take(&mut c.call_args);
    drop(c);
    let warnings = lint::lints(&program, std);
    let mut checked = Checked {
        program,
        std,
        errors,
        warnings,
        expr_tys,
        call_args,
        local_tys,
        implicit_tys,
        type_tys,
        translations: translations(roots, read, list),
        env,
        auth,
        pay,
    };
    // E0217: changes to stored entities that kept records can't follow.
    if let Some(lock) = roots.first().and_then(|e| read(&stored::lock_path(e))) {
        for (file, d) in stored::check(&checked, &lock) {
            checked.errors[file.index()].push(d);
        }
    }
    checked
}

/// The `locales/*.json` files beside the entry (the first root), by code.
fn translations(
    roots: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<String>,
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
) -> Vec<Translation> {
    let Some(entry) = roots.first() else {
        return Vec::new();
    };
    let dir = project_dir(entry).join("locales");
    let mut out: Vec<Translation> = list(&dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| {
            let locale = path.file_stem()?.to_str()?.to_string();
            let text = read(&path)?;
            Some(Translation { locale, path, text })
        })
        .collect();
    out.sort_by(|a, b| a.locale.cmp(&b.locale));
    out
}

/// E0132: a theme's `text` token names a font that isn't in the app's
/// `assets` folder (`text title = 28 bold Fraunces` wants
/// `assets/Fraunces.ttf` or `.otf`): the project folder's `assets`,
/// wherever the theme is. Only where the files can be listed: one file on
/// its own (tests, tools) has no folder to look in; a phone's dev bundle
/// names its assets.
fn check_fonts(
    p: &Program,
    std: FileId,
    roots: &[PathBuf],
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
    errors: &mut [Vec<Diagnostic>],
) {
    use kente_diagnostics::{Confidence, Edit, Fix, Span, closest};
    use kente_hir::hir::ItemKind;
    const WORDS: [&str; 5] = ["regular", "medium", "semibold", "bold", "italic"];
    let Some(dir) = roots.first().map(|e| project_dir(e)) else {
        return;
    };
    let mut fonts: Option<Vec<String>> = None;
    for (i, f) in p.files.iter().enumerate() {
        if FileId(i as u32) == std {
            continue;
        }
        let tokens: Vec<_> = f
            .module
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Theme(t) => Some(t),
                _ => None,
            })
            .flatten()
            .filter(|t| t.kind.text == "text")
            .collect();
        if tokens.is_empty() || list(dir).is_empty() {
            continue;
        }
        let fonts = fonts.get_or_insert_with(|| {
            list(&dir.join("assets"))
                .iter()
                .filter(|p| p.extension().is_some_and(|e| e == "ttf" || e == "otf"))
                .filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
                .collect()
        });
        for t in tokens {
            let mut named = None;
            let mut from = t.name.span.end as usize;
            for v in t.values.iter().skip(1) {
                let word = v.trim_matches('"');
                let Some(at) = f.text.get(from..).and_then(|rest| rest.find(v.as_str())) else {
                    continue;
                };
                let start = (from + at) as u32;
                from += at + v.len();
                let span = Span::new(start, start + v.len() as u32);
                if WORDS.contains(&word) {
                    continue;
                }
                // One font a token: a second is a mistake, not a fallback.
                if let Some(first) = named {
                    let gone = Span::new(start.saturating_sub(1), span.end);
                    errors[i].push(
                        Diagnostic::error("E0132", "a text token takes one font", span)
                            .with_label(format!("`{first}` is this token's font already"))
                            .with_fix(Fix {
                                title: format!("remove `{word}`"),
                                confidence: Confidence::Medium,
                                edits: vec![Edit {
                                    span: gone,
                                    insert: String::new(),
                                }],
                            })
                            .with_note("for another font, make another token: `text brandBold = 30 FrauncesBold`"),
                    );
                    continue;
                }
                named = Some(word);
                if fonts.iter().any(|f| f == word) {
                    continue;
                }
                let mut d = Diagnostic::error(
                    "E0132",
                    format!("there's no font `{word}` in the app's `assets` folder"),
                    span,
                );
                let fix = |with: &str, title: String| Fix {
                    title,
                    confidence: Confidence::Medium,
                    edits: vec![Edit {
                        span,
                        insert: with.to_string(),
                    }],
                };
                if let Some(w) = closest(word, WORDS) {
                    d = d
                        .with_label(format!("did you mean `{w}`?"))
                        .with_fix(fix(w, format!("use `{w}`")));
                } else if let Some(name) = closest(word, fonts.iter().map(String::as_str)) {
                    d = d
                        .with_label(format!("did you mean `{name}`?"))
                        .with_fix(fix(name, format!("use the font `{name}`")));
                } else {
                    d = d.with_label(format!("add `assets/{word}.ttf` or `.otf`"));
                }
                errors[i].push(d.with_note(
                    "after the size, a word names a font file: `text title = 28 bold Fraunces` \
                     uses `assets/Fraunces.ttf` or `.otf`. Weights are `regular`, `medium`, \
                     `semibold` and `bold`, and `italic` slants it",
                ));
            }
        }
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
    let packages = bundle::packages(&files);
    let files: HashMap<PathBuf, String> = files.into_iter().collect();
    // Found by listing a folder: the translations, and the fonts in
    // `assets` (named, not sent: the phone fetches those itself).
    let mut paths: Vec<PathBuf> = files.keys().cloned().collect();
    paths.extend(bundle::assets(text));
    check_inner(
        &[entry],
        &move |p| files.get(p).cloned(),
        &move |dir| {
            paths
                .iter()
                .filter(|p| p.parent() == Some(dir))
                .cloned()
                .collect()
        },
        &|_, text| kente_syntax::parse(text),
        Some(packages),
    )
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
