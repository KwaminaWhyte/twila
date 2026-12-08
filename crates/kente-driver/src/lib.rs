//! Incremental query database; only recompiles what changed.
//!
//! The editor (or `kente check --watch`, or the LSP) keeps one [`Driver`]
//! and tells it when a file's text changes. Queries are memoized by `salsa`:
//! - [`parse`] runs per file, so an edit reparses only the edited file;
//! - [`check`] resolves names and checks types for the whole program,
//!   reusing every unchanged file's tree. It reruns only when some file
//!   changed, and both steps are fast (docs/06 §1).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kente_diagnostics::Diagnostic;
use kente_syntax::Parse;
use kente_types::Checked;
use salsa::Setter;

/// One source file: its path and current text.
#[salsa::input]
pub struct SourceFile {
    #[returns(ref)]
    pub path: PathBuf,
    #[returns(ref)]
    pub text: String,
}

/// The files of the program, and which ones are roots.
#[salsa::input]
pub struct Project {
    #[returns(ref)]
    pub roots: Vec<PathBuf>,
    #[returns(ref)]
    pub files: BTreeMap<PathBuf, SourceFile>,
    /// `std/core.kn`.
    pub std: SourceFile,
}

/// A file's syntax tree.
#[derive(Clone, PartialEq, Eq)]
pub struct Parsed(pub Parse);

#[salsa::tracked(returns(ref))]
pub fn parse(db: &dyn salsa::Database, file: SourceFile) -> Parsed {
    Parsed(kente_syntax::parse(file.text(db)))
}

/// Everything `kente check` reports, for the whole program.
#[derive(Clone)]
pub struct Report(pub Arc<Checked>);

impl PartialEq for Report {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[salsa::tracked(returns(ref))]
pub fn check(db: &dyn salsa::Database, project: Project) -> Report {
    let files = project.files(db);
    let std = project.std(db);
    // kente.toml's `[env]` keys type `env.name` (ADR-028), and kente.lock
    // says where packages are (ADR-035): from disk when the editor hasn't
    // given them. So are the files of packages, which the editor rarely
    // has open: an import of a package reads an absolute path.
    let read = |p: &Path| match files.get(p) {
        Some(f) => Some(f.text(db).clone()),
        None if p
            .file_name()
            .is_some_and(|n| n == "kente.toml" || n == kente_types::packages::LOCK) =>
        {
            std::fs::read_to_string(p).ok()
        }
        None if p.is_absolute() => std::fs::read_to_string(p).ok(),
        None => None,
    };
    let list = |dir: &Path| {
        files
            .keys()
            .filter(|p| p.parent() == Some(dir))
            .cloned()
            .collect::<Vec<_>>()
    };
    let parse_file = |p: &Path, text: &str| match files.get(p) {
        Some(f) => parse(db, *f).0.clone(),
        None if p == Path::new(kente_types::STD_PATH) => parse(db, *std).0.clone(),
        None => kente_syntax::parse(text),
    };
    Report(Arc::new(kente_types::check_parsed(
        project.roots(db),
        &read,
        &list,
        &parse_file,
    )))
}

#[salsa::db]
#[derive(Default, Clone)]
pub struct Database {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for Database {}

/// A long-lived compiler session.
pub struct Driver {
    db: Database,
    project: Project,
}

impl Driver {
    /// A session for the program starting at `roots`. Files are added with
    /// [`Driver::set_file`].
    pub fn new(roots: Vec<PathBuf>) -> Driver {
        Driver::with_db(Database::default(), roots)
    }

    fn with_db(db: Database, roots: Vec<PathBuf>) -> Driver {
        let std = SourceFile::new(
            &db,
            PathBuf::from(kente_types::STD_PATH),
            kente_types::STD_SOURCE.to_string(),
        );
        let project = Project::new(&db, roots, BTreeMap::new(), std);
        Driver { db, project }
    }

    /// Add a file, or change its text.
    pub fn set_file(&mut self, path: PathBuf, text: String) {
        if let Some(f) = self.project.files(&self.db).get(&path).copied() {
            if f.text(&self.db) != &text {
                f.set_text(&mut self.db).to(text);
            }
            return;
        }
        let f = SourceFile::new(&self.db, path.clone(), text);
        let mut files = self.project.files(&self.db).clone();
        files.insert(path, f);
        self.project.set_files(&mut self.db).to(files);
    }

    pub fn remove_file(&mut self, path: &Path) {
        let mut files = self.project.files(&self.db).clone();
        if files.remove(path).is_some() {
            self.project.set_files(&mut self.db).to(files);
        }
    }

    /// The checked program, from cache if nothing changed.
    pub fn checked(&self) -> Arc<Checked> {
        check(&self.db, self.project).0.clone()
    }

    /// Every diagnostic, by file path (std excluded).
    pub fn diagnostics(&self) -> Vec<(PathBuf, Vec<Diagnostic>)> {
        let c = self.checked();
        c.user_files()
            .map(|(id, f)| {
                (
                    f.path.clone(),
                    c.diagnostics(id).into_iter().cloned().collect(),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
