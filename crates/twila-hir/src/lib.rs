//! Name resolution, desugaring (`$x`, trailing blocks, `it`) and the module graph.
//!
//! [`Program::load`] parses the files it's given, follows `use "./file"`
//! imports to load the rest, and lowers each file to a [`hir::Module`] with
//! every name resolved. Mistakes become diagnostics (E0101-E0108, E0601-E0603);
//! lowering never fails.

pub mod hir;
mod lower;
pub use lower::member_name;
pub mod prelude;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};

use twila_diagnostics::{Diagnostic, LineIndex, Span};
use twila_syntax::{Parse, SyntaxKind::*, SyntaxNode};

use hir::{FileId, ItemId, Module, Res, UiKind};

/// Where `std/core.twl` (the built-in types, functions and views) sits in a
/// [`Program`]. Not a real path.
pub const STD_PATH: &str = "<std>/core.twl";

pub struct File {
    pub path: PathBuf,
    pub text: String,
    pub parse: Parse,
    pub module: Module,
    /// Name-resolution errors (the parser's are in `parse.errors()`).
    pub errors: Vec<Diagnostic>,
}

impl File {
    /// Syntax errors, then resolution errors on lines without a syntax error
    /// (those are usually knock-on effects), in source order.
    pub fn diagnostics(&self) -> Vec<&Diagnostic> {
        let lines = LineIndex::new(&self.text);
        let bad: Vec<usize> = self
            .parse
            .errors()
            .iter()
            .map(|d| lines.line(d.span.start))
            .collect();
        let mut out: Vec<&Diagnostic> = self.parse.errors().iter().collect();
        out.extend(
            self.errors
                .iter()
                .filter(|d| !bad.contains(&lines.line(d.span.start))),
        );
        out.sort_by_key(|d| (d.span.start, d.span.end));
        out
    }
}

pub struct Program {
    pub files: Vec<File>,
}

/// The packages a program can import (ADR-035): `use "charts" { BarChart }`
/// reads `lib.twl` in the folder of the package `charts`, and
/// `use "charts/bars" { Bars }` reads its `bars.twl`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packages {
    /// Each installed package's folder, by name.
    pub dirs: std::collections::BTreeMap<String, PathBuf>,
    /// Packages twila.toml asks for that aren't installed, with what to
    /// do about it (E0232).
    pub missing: std::collections::BTreeMap<String, String>,
}

impl Packages {
    /// The package an import names, if it names one: `charts` for
    /// `"charts"` and `"charts/bars"`, never for `"./charts"`.
    pub fn named<'a>(&self, import: &'a str) -> Option<&'a str> {
        if import.starts_with('.') || import.starts_with('/') {
            return None;
        }
        let name = import.split('/').next()?;
        (self.dirs.contains_key(name) || self.missing.contains_key(name)).then_some(name)
    }
}

impl Program {
    /// Load `roots` and every file they import. `read` returns a file's text,
    /// or `None` if it can't be read.
    pub fn load(roots: &[PathBuf], read: &dyn Fn(&Path) -> Option<String>) -> Program {
        Program::load_with(roots, read, &|_| Vec::new())
    }

    /// Like [`Program::load`], with `list` giving the `.twl` files in a folder,
    /// for suggesting the right name when an import is misspelled.
    pub fn load_with(
        roots: &[PathBuf],
        read: &dyn Fn(&Path) -> Option<String>,
        list: &dyn Fn(&Path) -> Vec<PathBuf>,
    ) -> Program {
        Program::load_parsed(roots, read, list, &|_, text| twila_syntax::parse(text))
    }

    /// Like [`Program::load_packages`], with no packages.
    pub fn load_parsed(
        roots: &[PathBuf],
        read: &dyn Fn(&Path) -> Option<String>,
        list: &dyn Fn(&Path) -> Vec<PathBuf>,
        parse: &dyn Fn(&Path, &str) -> Parse,
    ) -> Program {
        Program::load_packages(roots, read, list, parse, &Packages::default())
    }

    /// Like [`Program::load_with`], with `parse` giving each file's tree, so
    /// an incremental driver can reuse trees of files that didn't change,
    /// and `packages` the packages imports can name.
    pub fn load_packages(
        roots: &[PathBuf],
        read: &dyn Fn(&Path) -> Option<String>,
        list: &dyn Fn(&Path) -> Vec<PathBuf>,
        parse: &dyn Fn(&Path, &str) -> Parse,
        packages: &Packages,
    ) -> Program {
        let mut listings: HashMap<PathBuf, Vec<String>> = HashMap::new();
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut texts: Vec<String> = Vec::new();
        let mut parses: Vec<Parse> = Vec::new();
        let mut queue: VecDeque<PathBuf> = roots.iter().map(|p| normalize(p)).collect();
        while let Some(path) = queue.pop_front() {
            if paths.contains(&path) {
                continue;
            }
            let Some(text) = read(&path) else {
                // Roots are checked by the caller; imports are reported as E0602.
                let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
                listings.entry(dir.clone()).or_insert_with(|| {
                    list(&dir)
                        .iter()
                        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
                        .filter_map(|p| p.file_stem())
                        .map(|s| format!("./{}", s.to_string_lossy()))
                        .collect()
                });
                continue;
            };
            let parse = parse(&path, &text);
            for import in file_imports(&parse.syntax()) {
                queue.push_back(import_path(&path, &import, packages));
            }
            // `use charts` for a package is E0231; its fix lists what the
            // package offers, so load it.
            for name in module_imports(&parse.syntax()) {
                if packages.dirs.contains_key(&name) {
                    queue.push_back(import_path(&path, &name, packages));
                }
            }
            paths.push(path);
            texts.push(text);
            parses.push(parse);
        }

        let summaries = parses.iter().map(|p| Summary::of(&p.syntax())).collect();
        let by_path = paths
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), FileId(i as u32)))
            .collect();
        let index = Index {
            files: summaries,
            texts,
            paths,
            by_path,
            listings,
            packages: packages.clone(),
        };

        let mut files = Vec::new();
        for (i, parse) in parses.into_iter().enumerate() {
            let text = &index.texts[i];
            let mut l = lower::Lowerer::new(FileId(i as u32), text, &index);
            l.lower_file(&parse.syntax());
            files.push(File {
                path: index.paths[i].clone(),
                text: text.clone(),
                parse,
                module: l.m,
                errors: l.diags,
            });
        }
        suggest_imports(&mut files, roots, read, list);
        Program { files }
    }

    /// Load from disk.
    pub fn load_files(roots: &[PathBuf]) -> Program {
        Program::load_with(roots, &|p| std::fs::read_to_string(p).ok(), &|dir| {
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

    /// One file on its own, for tests and tools.
    pub fn single(text: &str) -> Program {
        let text = text.to_string();
        Program::load(&[PathBuf::from("main.twl")], &move |p| {
            (p == Path::new("main.twl")).then(|| text.clone())
        })
    }
}

/// The `"./models"` of every `use "./models" { ... }`.
/// The local files `text` (the file at `path`) imports with `use "./x"`,
/// as paths beside `path`.
pub fn local_imports(path: &Path, text: &str) -> Vec<PathBuf> {
    let parse = twila_syntax::parse(text);
    file_imports(&parse.syntax())
        .iter()
        .map(|i| import_path(path, i, &Packages::default()))
        .collect()
}

/// The first name of every `use name` (not `use "./file"`).
fn module_imports(root: &SyntaxNode) -> Vec<String> {
    root.children()
        .filter(|c| c.kind() == USE_DECL)
        .filter(|u| u.children().all(|c| c.kind() != STRING))
        .filter_map(|u| u.children().find(|c| c.kind() == NAME_REF))
        .map(|n| n.text().to_string().trim().to_string())
        .collect()
}

fn file_imports(root: &SyntaxNode) -> Vec<String> {
    root.children()
        .filter(|c| c.kind() == USE_DECL)
        .filter_map(|u| u.children().find(|c| c.kind() == STRING))
        .map(|s| string_text(&s))
        .collect()
}

fn string_text(s: &SyntaxNode) -> String {
    s.children_with_tokens()
        .filter_map(|t| t.into_token())
        .filter(|t| t.kind() == STRING_TEXT)
        .map(|t| t.text().to_string())
        .collect()
}

/// The file an import reads: `"./models"` beside `from`, `"charts"` the
/// package's `lib.twl`, `"charts/bars"` its `bars.twl`.
fn import_path(from: &Path, import: &str, packages: &Packages) -> PathBuf {
    if let Some(name) = packages.named(import)
        && let Some(dir) = packages.dirs.get(name)
    {
        let rest = import[name.len()..].trim_start_matches('/');
        let file = if rest.is_empty() { "lib" } else { rest };
        return normalize(&dir.join(format!("{file}.twl")));
    }
    let dir = from.parent().unwrap_or(Path::new(""));
    normalize(&dir.join(format!("{import}.twl")))
}

/// `a/./b/../c.twl` → `a/c.twl`, without touching the file system.
/// A name used but declared nowhere in its file, that another file of the
/// program makes `pub`: say where it lives and offer the `use` line (or
/// add the name to that file's `use` when there is one).
fn suggest_imports(
    files: &mut [File],
    roots: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<String>,
    list: &dyn Fn(&Path) -> Vec<PathBuf>,
) {
    use hir::{ItemKind, UseTarget};
    use twila_diagnostics::{Edit, Fix};
    let wanted =
        |d: &Diagnostic| matches!(d.code, "E0102" | "E0103" | "E0106") && d.fixes.is_empty();
    if !files.iter().any(|f| f.errors.iter().any(wanted)) {
        return;
    }
    // Where each public name lives: the program's files, then the other
    // `.twl` files of the project (a file nothing imports yet isn't loaded).
    let mut paths: Vec<PathBuf> = files.iter().map(|f| f.path.clone()).collect();
    let mut exported: Vec<(String, usize)> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if f.path == Path::new(STD_PATH) {
            continue;
        }
        for it in &f.module.items {
            if let (true, Some(n)) = (it.public, &it.name) {
                exported.push((n.text.clone(), i));
            }
        }
    }
    if let Some(root) = roots.iter().find(|r| r.as_path() != Path::new(STD_PATH)) {
        let dir = root.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut stack = vec![(dir, 0)];
        while let Some((d, depth)) = stack.pop() {
            for p in list(&d) {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.starts_with('.') || paths.contains(&normalize(&p)) {
                    continue;
                }
                if p.extension().is_some_and(|e| e == "twl") {
                    let Some(text) = read(&p) else { continue };
                    let at = paths.len();
                    paths.push(normalize(&p));
                    for line in text.lines() {
                        let mut w = line.split_whitespace();
                        if w.next() != Some("pub") {
                            continue;
                        }
                        let _kind = w.next();
                        if let Some(n) = w.next() {
                            let n: String = n
                                .chars()
                                .take_while(|c| c.is_alphanumeric() || *c == '_')
                                .collect();
                            if !n.is_empty() {
                                exported.push((n, at));
                            }
                        }
                    }
                } else if p.extension().is_none()
                    && depth < 4
                    && !matches!(name, "target" | "node_modules")
                {
                    stack.push((p, depth + 1));
                }
            }
        }
    }
    for (i, f) in files.iter_mut().enumerate() {
        let text = f.text.clone();
        // Where a new `use` line goes: after the last `use` at the top.
        let after_uses = f
            .module
            .items
            .iter()
            .filter(|it| matches!(it.kind, ItemKind::Use(_)))
            .map(|it| it.span.end as usize)
            .max()
            .map(|end| text[end..].find('\n').map_or(text.len(), |n| end + n + 1));
        let uses: Vec<(String, Option<usize>)> = f
            .module
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Use(u) => match &u.target {
                    UseTarget::File { path, .. } => {
                        // The `}` closing its names, to add one before.
                        let span = &text[it.span.start as usize..it.span.end as usize];
                        Some((
                            path.clone(),
                            span.rfind('}').map(|c| it.span.start as usize + c),
                        ))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect();
        for d in f.errors.iter_mut() {
            if !wanted(d) {
                continue;
            }
            let Some(name) = text.get(d.span.start as usize..d.span.end as usize) else {
                continue;
            };
            let Some(&(_, from)) = exported.iter().find(|(n, j)| n == name && *j != i) else {
                continue;
            };
            let target = relative(&paths[i], &paths[from]);
            // Already named there: the error is about something else
            // (the app has the same name), so adding it again won't help.
            if f.module.items.iter().any(|it| {
                matches!(&it.kind, ItemKind::Use(u) if matches!(&u.target,
                    UseTarget::File { path, names, .. } if *path == target && names.iter().any(|n| n.text == name)))
            }) {
                continue;
            }
            let used = uses.iter().find(|(p, _)| *p == target);
            d.label = Some(match used {
                Some(_) => format!("`{name}` is in {target}.twl, but its `use` doesn't name it"),
                None => format!("`{name}` is in {target}.twl, which this file doesn't use"),
            });
            let fix = match used {
                Some((_, Some(close))) => {
                    // After the last name: `{ api }` becomes `{ api, helper }`.
                    let at = text[..*close].trim_end().len();
                    Fix {
                        title: format!("add `{name}` to `use \"{target}\"`"),
                        confidence: twila_diagnostics::Confidence::High,
                        edits: vec![Edit {
                            span: Span::at(at as u32),
                            insert: format!(", {name}"),
                        }],
                    }
                }
                _ => Fix::insert(
                    format!("add `use \"{target}\" {{ {name} }}`"),
                    after_uses.unwrap_or(0) as u32,
                    if after_uses.is_some() {
                        format!("use \"{target}\" {{ {name} }}\n")
                    } else {
                        format!("use \"{target}\" {{ {name} }}\n\n")
                    },
                ),
            };
            d.fixes.push(fix);
        }
    }
}

/// How `to` is written in a `use` from the file `from`: "./api",
/// "../model", "./screens/home" (no `.twl`).
fn relative(from: &Path, to: &Path) -> String {
    let base: Vec<_> = from
        .parent()
        .unwrap_or(Path::new(""))
        .components()
        .collect();
    let to = to.with_extension("");
    let target: Vec<_> = to.components().collect();
    let common = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let ups = base.len() - common;
    let rest: Vec<String> = target[common..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let lead = if ups == 0 {
        "./".to_string()
    } else {
        "../".repeat(ups)
    };
    format!("{lead}{}", rest.join("/"))
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            c => out.push(c),
        }
    }
    out
}

// ------------------------------------------------------------------ the index

/// What the top-level items of a file are, before any body is lowered.
#[derive(Debug)]
pub(crate) struct Summary {
    pub items: Vec<ItemSummary>,
}

#[derive(Debug)]
pub(crate) struct ItemSummary {
    pub name: Option<String>,
    pub span: Span,
    pub public: bool,
    pub tag: ItemTag,
    /// For an app: its state, derived values and functions.
    pub members: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ItemTag {
    Use,
    Const,
    Fn,
    Type,
    Entity,
    Enum,
    Interface,
    Extern,
    Theme,
    Test,
    Ui(UiKind),
}

impl ItemTag {
    fn is_type(self) -> bool {
        matches!(
            self,
            ItemTag::Type
                | ItemTag::Entity
                | ItemTag::Enum
                | ItemTag::Interface
                | ItemTag::Extern
                | ItemTag::Ui(_)
        )
    }

    fn describe(self) -> &'static str {
        match self {
            ItemTag::Use => "an import",
            ItemTag::Const => "a constant",
            ItemTag::Fn => "a function",
            ItemTag::Type => "a type",
            ItemTag::Entity => "an entity",
            ItemTag::Enum => "an enum",
            ItemTag::Interface => "an interface",
            ItemTag::Extern => "an extern module",
            ItemTag::Theme => "the theme",
            ItemTag::Test => "a test",
            ItemTag::Ui(UiKind::App) => "the app",
            ItemTag::Ui(UiKind::Screen) => "a screen",
            ItemTag::Ui(UiKind::Component) => "a component",
            ItemTag::Ui(UiKind::Game) => "a game",
        }
    }

    fn keyword(self) -> &'static str {
        match self {
            ItemTag::Use => "use",
            ItemTag::Const => "let",
            ItemTag::Fn => "fn",
            ItemTag::Type => "type",
            ItemTag::Entity => "entity",
            ItemTag::Enum => "enum",
            ItemTag::Interface => "interface",
            ItemTag::Extern => "extern module",
            ItemTag::Theme => "theme",
            ItemTag::Test => "test",
            ItemTag::Ui(k) => k.keyword(),
        }
    }
}

impl Summary {
    fn of(root: &SyntaxNode) -> Summary {
        let items = root
            .children()
            .filter(|c| lower::is_item_node(c.kind()))
            .map(|node| {
                let tag = match node.kind() {
                    USE_DECL => ItemTag::Use,
                    LET_DECL | VAR_DECL => ItemTag::Const,
                    FN_DECL => ItemTag::Fn,
                    TYPE_DECL => ItemTag::Type,
                    ENTITY_DECL => ItemTag::Entity,
                    ENUM_DECL => ItemTag::Enum,
                    INTERFACE_DECL => ItemTag::Interface,
                    EXTERN_DECL => ItemTag::Extern,
                    THEME_DECL => ItemTag::Theme,
                    TEST_DECL => ItemTag::Test,
                    APP_DECL => ItemTag::Ui(UiKind::App),
                    SCREEN_DECL => ItemTag::Ui(UiKind::Screen),
                    // A widget is a component the phone also shows on
                    // the home screen (ADR-045).
                    COMPONENT_DECL | WIDGET_DECL => ItemTag::Ui(UiKind::Component),
                    _ => ItemTag::Ui(UiKind::Game),
                };
                let name = lower::name_of(&node);
                let members = node
                    .children()
                    .find(|c| c.kind() == MEMBER_BLOCK)
                    .map(|b| {
                        b.children()
                            .filter(|m| {
                                matches!(m.kind(), STATE_DECL | DERIVED_DECL | LET_DECL | FN_DECL)
                            })
                            .filter_map(|m| lower::name_of(&m))
                            .map(|n| n.text)
                            .collect()
                    })
                    .unwrap_or_default();
                ItemSummary {
                    span: name
                        .as_ref()
                        .map(|n| n.span)
                        .unwrap_or_else(|| lower::span_of(&node)),
                    name: name.map(|n| n.text),
                    public: node.children_with_tokens().any(|t| t.kind() == PUB_KW),
                    tag,
                    members,
                }
            })
            .collect();
        Summary { items }
    }

    fn find(&self, name: &str) -> Option<(ItemId, &ItemSummary)> {
        self.items
            .iter()
            .enumerate()
            .find(|(_, s)| s.name.as_deref() == Some(name) && s.tag != ItemTag::Use)
            .map(|(i, s)| (ItemId(i as u32), s))
    }
}

pub(crate) struct Index {
    pub files: Vec<Summary>,
    pub texts: Vec<String>,
    pub paths: Vec<PathBuf>,
    pub by_path: HashMap<PathBuf, FileId>,
    /// `./name` for each `.twl` file in folders where an import was missing.
    pub listings: HashMap<PathBuf, Vec<String>>,
    /// The packages imports can name (ADR-035).
    pub packages: Packages,
}

impl Index {
    /// A type `std/core.twl` declares (an `interface`, `enum` or `type`), so
    /// every value a built-in gives has a type an annotation can name:
    /// `state alerts: PermissionStatus`, `fn size() -> TextStyle`. Types a
    /// standard module exports still need its `use` (`HttpError`).
    pub fn std_type(&self, name: &str) -> Option<(FileId, ItemId)> {
        let file = *self.by_path.get(Path::new(STD_PATH))?;
        if crate::prelude::STD
            .iter()
            .any(|m| m.types.iter().any(|t| t.name == name))
        {
            return None;
        }
        let (id, s) = self.files[file.index()].find(name)?;
        matches!(s.tag, ItemTag::Interface | ItemTag::Enum | ItemTag::Type).then_some((file, id))
    }

    fn string_value(&self, s: &SyntaxNode) -> Option<(String, Span)> {
        Some((string_text(s), lower::span_of(s)))
    }

    fn resolve_file(&self, from: FileId, import: &str) -> Option<FileId> {
        let path = import_path(&self.paths[from.index()], import, &self.packages);
        self.by_path.get(&path).copied()
    }

    /// The imports that would name a `.twl` file in the folder `import`
    /// looks in, written as `import` starts: `../version` for `../versions`.
    fn modules_near(&self, from: FileId, import: &str) -> Vec<String> {
        let Some((prefix, _)) = import.rsplit_once('/') else {
            return self.sibling_modules(from);
        };
        if prefix == "." {
            return self.sibling_modules(from);
        }
        let here = &self.paths[from.index()];
        let dir = import_path(here, import, &self.packages)
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf();
        let mut out: Vec<String> = self
            .paths
            .iter()
            .filter(|p| *p != here && p.parent().unwrap_or(Path::new("")) == dir)
            .filter_map(|p| p.file_stem())
            .map(|s| format!("{prefix}/{}", s.to_string_lossy()))
            .collect();
        if let Some(listed) = self.listings.get(&dir) {
            out.extend(
                listed
                    .iter()
                    .map(|s| format!("{prefix}/{}", s.trim_start_matches("./"))),
            );
        }
        out.sort();
        out.dedup();
        out
    }

    /// `./name` for the other `.twl` files in the same folder.
    fn sibling_modules(&self, from: FileId) -> Vec<String> {
        let here = &self.paths[from.index()];
        let dir = here.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut out: Vec<String> = self
            .paths
            .iter()
            .filter(|p| *p != here && p.parent().unwrap_or(Path::new("")) == dir)
            .filter_map(|p| p.file_stem())
            .map(|s| format!("./{}", s.to_string_lossy()))
            .collect();
        let own = here
            .file_stem()
            .map(|s| format!("./{}", s.to_string_lossy()));
        if let Some(listed) = self.listings.get(&dir) {
            out.extend(listed.iter().filter(|s| Some(*s) != own.as_ref()).cloned());
        }
        out.sort();
        out.dedup();
        out
    }

    /// Screens and games this file can name.
    fn screens(&self, file: FileId, imports: &HashMap<String, (Res, Span)>) -> Vec<String> {
        let is_screen = |s: &ItemSummary| {
            matches!(
                s.tag,
                ItemTag::Ui(UiKind::Screen) | ItemTag::Ui(UiKind::Game)
            )
        };
        let mut out: Vec<String> = self.files[file.index()]
            .items
            .iter()
            .filter(|s| is_screen(s))
            .filter_map(|s| s.name.clone())
            .collect();
        for (name, (res, _)) in imports {
            if let Res::Item(f, i) = res
                && is_screen(&self.files[f.index()].items[i.index()])
            {
                out.push(name.clone());
            }
        }
        out.sort();
        out
    }

    /// The app that `app.x` in this file refers to: the one in this file, or
    /// the only one in the program.
    fn app_for(&self, file: FileId) -> Option<(FileId, ItemId)> {
        let apps_in = |f: usize| {
            self.files[f]
                .items
                .iter()
                .enumerate()
                .filter(|(_, s)| s.tag == ItemTag::Ui(UiKind::App))
                .map(move |(i, _)| (FileId(f as u32), ItemId(i as u32)))
        };
        if let Some(a) = apps_in(file.index()).next() {
            return Some(a);
        }
        let mut all = (0..self.files.len()).flat_map(apps_in);
        let first = all.next()?;
        all.next().is_none().then_some(first)
    }
}
