//! Incremental query database; only recompiles what changed.
//!
//! The editor (or `twila check --watch`, or the LSP) keeps one [`Driver`]
//! per workspace and tells it when a file's text changes. A workspace holds
//! one or more programs, as `twila check` groups them (see [`workspace`]),
//! and they share one database, so a file two programs use is parsed once.
//! Queries are memoized by `salsa`:
//! - [`parse`] runs per file, so an edit reparses only the edited file;
//! - [`check`] resolves names and checks types for one program, reusing
//!   every unchanged file's tree. It reruns only when a file it read
//!   changed, and both steps are fast (docs/06 §1).

pub mod workspace;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use salsa::Setter;
use twila_diagnostics::Diagnostic;
use twila_syntax::Parse;
use twila_types::Checked;

/// One source file: its path and current text.
#[salsa::input]
pub struct SourceFile {
    #[returns(ref)]
    pub path: PathBuf,
    #[returns(ref)]
    pub text: String,
}

/// One program: the files it can read, and which ones are roots.
#[salsa::input]
pub struct Project {
    #[returns(ref)]
    pub roots: Vec<PathBuf>,
    #[returns(ref)]
    pub files: BTreeMap<PathBuf, SourceFile>,
    /// `std/core.twl`.
    pub std: SourceFile,
    /// Bumped when files the editor doesn't hold (twila.toml, assets,
    /// packages) may have changed on disk.
    pub disk: u64,
}

/// A file's syntax tree.
#[derive(Clone, PartialEq, Eq)]
pub struct Parsed(pub Parse);

#[salsa::tracked(returns(ref))]
pub fn parse(db: &dyn salsa::Database, file: SourceFile) -> Parsed {
    Parsed(twila_syntax::parse(file.text(db)))
}

/// Everything `twila check` reports, for one program.
#[derive(Clone)]
pub struct Report(pub Arc<Checked>);

impl PartialEq for Report {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[salsa::tracked(returns(ref))]
pub fn check(db: &dyn salsa::Database, project: Project) -> Report {
    Report(Arc::new(run_check(db, project, None)))
}

/// Check `project`, with `change` (a path and its text) in place of that
/// file's text when given. Only [`check`] memoizes.
fn run_check(db: &dyn salsa::Database, project: Project, change: Option<(&Path, &str)>) -> Checked {
    let files = project.files(db);
    let std = project.std(db);
    project.disk(db);
    // twila.toml's `[env]` keys type `env.name` (ADR-028), and twila.lock
    // says where packages are (ADR-035): from disk when the editor hasn't
    // given them. So are the files of packages, which the editor rarely
    // has open: an import of a package reads an absolute path.
    let read = |p: &Path| match (change, files.get(p)) {
        (Some((c, text)), _) if c == p => Some(text.to_string()),
        (_, Some(f)) => Some(f.text(db).clone()),
        (_, None)
            if p.file_name()
                .is_some_and(|n| n == "twila.toml" || n == twila_types::packages::LOCK) =>
        {
            std::fs::read_to_string(p).ok()
        }
        (_, None) if p.is_absolute() => std::fs::read_to_string(p).ok(),
        (_, None) => None,
    };
    // A folder's files: those the driver holds, and for a real folder what's
    // on disk too (fonts in `assets`, `locales/*.json`), as `twila check`
    // sees them.
    let list = |dir: &Path| {
        let mut out: Vec<PathBuf> = files
            .keys()
            .filter(|p| p.parent() == Some(dir))
            .cloned()
            .collect();
        if dir.is_absolute()
            && let Ok(entries) = std::fs::read_dir(dir)
        {
            out.extend(entries.flatten().map(|e| e.path()));
            out.sort();
            out.dedup();
        }
        out
    };
    let parse_file = |p: &Path, text: &str| match (change, files.get(p)) {
        (Some((c, _)), _) if c == p => twila_syntax::parse(text),
        (_, Some(f)) => parse(db, *f).0.clone(),
        _ if p == Path::new(twila_types::STD_PATH) => parse(db, *std).0.clone(),
        _ => twila_syntax::parse(text),
    };
    twila_types::check_parsed(project.roots(db), &read, &list, &parse_file)
}

#[salsa::db]
#[derive(Default, Clone)]
pub struct Database {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for Database {}

/// A long-lived compiler session for a workspace.
pub struct Driver {
    db: Database,
    std: SourceFile,
    files: BTreeMap<PathBuf, SourceFile>,
    programs: Vec<Project>,
    disk: u64,
}

impl Driver {
    /// A session for the one program starting at `roots`. Files are added
    /// with [`Driver::set_file`].
    pub fn new(roots: Vec<PathBuf>) -> Driver {
        let mut d = Driver::with_db(Database::default());
        d.set_programs(vec![roots]);
        d
    }

    /// A session with no programs yet; see [`Driver::set_programs`].
    pub fn workspace() -> Driver {
        Driver::with_db(Database::default())
    }

    fn with_db(db: Database) -> Driver {
        let std = SourceFile::new(
            &db,
            PathBuf::from(twila_types::STD_PATH),
            twila_types::STD_SOURCE.to_string(),
        );
        Driver {
            db,
            std,
            files: BTreeMap::new(),
            programs: Vec::new(),
            disk: 0,
        }
    }

    /// The programs to check, each as its roots (see
    /// [`workspace::programs`]). A program whose roots didn't change keeps
    /// what it already checked.
    pub fn set_programs(&mut self, programs: Vec<Vec<PathBuf>>) {
        let old = std::mem::take(&mut self.programs);
        for roots in programs {
            let kept = old
                .iter()
                .copied()
                .find(|p| p.roots(&self.db) == &roots)
                .unwrap_or_else(|| {
                    Project::new(&self.db, roots, self.files.clone(), self.std, self.disk)
                });
            self.programs.push(kept);
        }
    }

    /// The roots of each program, in order.
    pub fn programs(&self) -> Vec<Vec<PathBuf>> {
        self.programs
            .iter()
            .map(|p| p.roots(&self.db).clone())
            .collect()
    }

    /// Add a file, or change its text.
    pub fn set_file(&mut self, path: PathBuf, text: String) {
        if let Some(f) = self.files.get(&path).copied() {
            if f.text(&self.db) != &text {
                f.set_text(&mut self.db).to(text);
            }
            return;
        }
        let f = SourceFile::new(&self.db, path.clone(), text);
        self.files.insert(path, f);
        self.share_files();
    }

    pub fn remove_file(&mut self, path: &Path) {
        if self.files.remove(path).is_some() {
            self.share_files();
        }
    }

    fn share_files(&mut self) {
        for p in self.programs.clone() {
            p.set_files(&mut self.db).to(self.files.clone());
        }
    }

    /// The text the driver holds for `path`.
    pub fn text(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(|f| f.text(&self.db).as_str())
    }

    /// Every file the driver holds.
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.keys()
    }

    /// Files on disk that the driver doesn't hold (twila.toml, twila.lock,
    /// assets, packages) may have changed: check again.
    pub fn disk_changed(&mut self) {
        self.disk += 1;
        for p in self.programs.clone() {
            p.set_disk(&mut self.db).to(self.disk);
        }
    }

    /// The first program, checked, from cache if nothing changed.
    pub fn checked(&self) -> Arc<Checked> {
        self.checked_program(0)
    }

    /// Program `i`, checked, from cache if nothing it reads changed.
    pub fn checked_program(&self, i: usize) -> Arc<Checked> {
        check(&self.db, self.programs[i]).0.clone()
    }

    /// Program `i` checked with `text` in place of `path`'s text, without
    /// changing anything the driver holds: for an editor's "what if" (a
    /// completion tries a name where the cursor is).
    pub fn checked_with(&self, i: usize, path: &Path, text: &str) -> Checked {
        run_check(&self.db, self.programs[i], Some((path, text)))
    }

    /// Every diagnostic, by file path (std excluded), as `twila check`
    /// gives them: a file in two programs is reported by the first.
    pub fn diagnostics(&self) -> Vec<(PathBuf, Vec<Diagnostic>)> {
        let mut out: Vec<(PathBuf, Vec<Diagnostic>)> = Vec::new();
        for i in 0..self.programs.len() {
            let c = self.checked_program(i);
            for (id, f) in c.user_files() {
                if out.iter().any(|(p, _)| *p == f.path) {
                    continue;
                }
                let found = c.diagnostics(id);
                let warned = c.warnings(id);
                out.push((
                    f.path.clone(),
                    found.into_iter().chain(warned).cloned().collect(),
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
