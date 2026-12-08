//! Which `.twl` files make up a workspace, and how they group into programs.
//! `twila check` and the language server both use this, so an editor shows
//! exactly what `twila check` prints.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

/// The programs among `files`: each file no other one imports starts one,
/// with the files it imports. An app split into files (`app/app.twl` and its
/// `app/screens/`) is checked as one program, so its screens see its `app` and
/// `theme`, and two apps in one folder don't see each other's. `read`
/// gives a file's text.
pub fn programs(files: &[PathBuf], read: &dyn Fn(&Path) -> Option<String>) -> Vec<Vec<PathBuf>> {
    let imports: Vec<Vec<PathBuf>> = files
        .iter()
        .map(|f| imports_of(f, &read(f).unwrap_or_default()))
        .collect();
    programs_from(files, &imports)
}

/// The local files `text` (the file at `path`) imports, normalized.
pub fn imports_of(path: &Path, text: &str) -> Vec<PathBuf> {
    twila_types::local_imports(path, text)
        .iter()
        .map(|p| normalize(p))
        .collect()
}

/// [`programs`], given what each file imports (`imports[i]` for `files[i]`).
pub fn programs_from(files: &[PathBuf], imports: &[Vec<PathBuf>]) -> Vec<Vec<PathBuf>> {
    let imported: HashSet<&PathBuf> = imports.iter().flatten().collect();
    let mut roots: Vec<Vec<PathBuf>> = files
        .iter()
        .filter(|f| !imported.contains(&normalize(f)))
        .map(|f| vec![f.clone()])
        .collect();
    // Files that only import each other: check them together.
    let reached = reach(files, imports, &roots);
    let rest: Vec<PathBuf> = files
        .iter()
        .filter(|f| !reached.contains(&normalize(f)))
        .cloned()
        .collect();
    if !rest.is_empty() {
        roots.push(rest);
    }
    roots
}

/// Every collected file a program of `roots` takes in.
fn reach(files: &[PathBuf], imports: &[Vec<PathBuf>], roots: &[Vec<PathBuf>]) -> HashSet<PathBuf> {
    let index: HashMap<PathBuf, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (normalize(f), i))
        .collect();
    let mut seen = HashSet::new();
    let mut stack: Vec<PathBuf> = roots.iter().flatten().map(|f| normalize(f)).collect();
    while let Some(p) = stack.pop() {
        if !seen.insert(p.clone()) {
            continue;
        }
        if let Some(&i) = index.get(&p) {
            stack.extend(imports[i].iter().cloned());
        }
    }
    seen
}

/// The folder of the app `path` (a file or folder) belongs to: the nearest
/// one with a `twila.toml`, itself or above it. Absolute.
pub fn app_folder(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    path.ancestors()
        .find(|d| d.join("twila.toml").is_file())
        .map(Path::to_path_buf)
}

/// `./a/../b.twl` → `b.twl`, as imports are resolved.
pub fn normalize(p: &Path) -> PathBuf {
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

/// `.twl` files under `path`, skipping hidden folders and `target`.
pub fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().is_some_and(|e| e == "twl") {
            out.push(path.to_path_buf());
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if p.is_dir() && (name.starts_with('.') || name == "target") {
            continue;
        }
        collect(&p, out);
    }
}
