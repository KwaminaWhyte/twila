//! `kente check`: reports every error and warning in `.kn` files and the files they
//! import: syntax, names and types.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kente_diagnostics::{Style, render, to_json};

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let json = args.contains(&"--json");
    let roots: Vec<&str> = args.iter().copied().filter(|a| *a != "--json").collect();
    if let Some(flag) = roots.iter().find(|a| a.starts_with('-')) {
        eprintln!("error: `kente check` doesn't take `{flag}`");
        eprintln!();
        eprintln!("help: for example");
        eprintln!("  │ kente check examples/ --json");
        return ExitCode::FAILURE;
    }
    match report(&roots, json, color) {
        Ok((text, ok)) => {
            print!("{text}");
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// What `kente check` prints for `roots` (the current folder when there
/// are none), and whether there were no errors. `kente mcp` gives the same
/// text. A failure to read the files comes back as `Err`, ready to print.
pub fn report(roots: &[&str], json: bool, color: bool) -> Result<(String, bool), String> {
    let roots: Vec<&str> = if roots.is_empty() {
        vec!["."]
    } else {
        roots.to_vec()
    };
    let files = gather(&roots).map_err(|e| format!("error: {e}"))?.all;
    if files.is_empty() {
        return Err(format!("error: no `.kn` files in {}", roots.join(", ")));
    }

    let style = Style { color };
    let mut human = String::new();
    let mut items = Vec::new();
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut bad_files = 0usize;
    for file in &files {
        if std::fs::read_to_string(file).is_err() {
            return Err(format!(
                "error: can't read `{}` as UTF-8 text",
                file.display()
            ));
        }
    }
    let mut n = 0;
    let mut seen = std::collections::HashSet::new();
    for roots in programs(&files) {
        if let Some(entry) = roots.first() {
            crate::pkg::ensure(entry)?;
        }
        let checked = kente_types::check_files(&roots);
        // kente.toml's `[env]` (ADR-028) and `[auth]` (ADR-033) tables.
        let toml_errors: Vec<&String> = checked
            .env
            .errors
            .iter()
            .chain(&checked.auth.errors)
            .collect();
        let clean = toml_errors.is_empty()
            && checked
                .user_files()
                .all(|(id, _)| checked.diagnostics(id).is_empty());
        if clean {
            write_lock(&checked, &roots);
        }
        // kente.toml's mistakes, once per folder.
        if let Some((_, entry)) = checked.user_files().next()
            && !toml_errors.is_empty()
        {
            let toml = entry
                .path
                .parent()
                .unwrap_or(Path::new(""))
                .join("kente.toml");
            if seen.insert(normalize(&toml)) {
                bad_files += 1;
                for e in &toml_errors {
                    errors += 1;
                    if json {
                        items.push(format!(
                            "{{\"severity\":\"error\",\"file\":{},\"message\":{}}}",
                            crate::build::quote(&toml.to_string_lossy()),
                            crate::build::quote(e)
                        ));
                    } else {
                        human.push_str(&format!("error: {}: {e}\n\n", toml.display()));
                    }
                }
            }
        }
        for (id, file) in checked.user_files() {
            if !seen.insert(normalize(&file.path)) {
                continue;
            }
            n += 1;
            let shown = file.path.to_string_lossy();
            let found = checked.diagnostics(id);
            if !found.is_empty() {
                bad_files += 1;
            }
            let warned = checked.warnings(id);
            warnings += warned.len();
            errors += found.len();
            for d in found.into_iter().chain(warned) {
                if json {
                    items.push(to_json(d, &shown, &file.text));
                } else {
                    human.push_str(&render(d, &shown, &file.text, style));
                    human.push('\n');
                }
            }
        }
    }

    let files_word = if n == 1 { "file" } else { "files" };
    let mut out = String::new();
    if json {
        out = format!(
            "{{\"command\":\"check\",\"files\":{n},\"ok\":{},\"diagnostics\":[{}]}}\n",
            errors == 0,
            items.join(",")
        );
    } else if errors == 0 {
        out.push_str(&human);
        let warned = match warnings {
            0 => String::new(),
            1 => ", 1 warning".into(),
            w => format!(", {w} warnings"),
        };
        out.push_str(&format!("✓ checked {n} {files_word}: no errors{warned}\n"));
    } else {
        out.push_str(&human);
        let errors_word = if errors == 1 { "error" } else { "errors" };
        let in_files = if bad_files == 1 { "file" } else { "files" };
        out.push_str(&format!(
            "✗ {errors} {errors_word} in {bad_files} {in_files} (checked {n} {files_word})\n"
        ));
    }
    Ok((out, errors == 0))
}

/// Keep the app's `stored.lock` (ADR-027) up to date with its stored
/// entities, once they check: what phones will keep from now on.
fn write_lock(checked: &kente_types::Checked, roots: &[PathBuf]) {
    let Some(entry) = roots.first() else {
        return;
    };
    let path = kente_types::stored::lock_path(entry);
    let old = std::fs::read_to_string(&path).ok();
    if let Some(text) = kente_types::stored::lock_text(checked, old.as_deref())
        && old.as_deref() != Some(text.as_str())
        && let Err(e) = std::fs::write(&path, text)
    {
        eprintln!("warning: couldn't write `{}`: {e}", path.display());
    }
}

/// The `.kn` files a command was given.
pub(crate) struct Gathered {
    /// The files named, and those in the folders named.
    pub named: Vec<PathBuf>,
    /// Those, and every file of the apps they belong to: a screen file or
    /// folder of an app split into files comes with its app (see
    /// [`app_folder`]).
    pub all: Vec<PathBuf>,
}

pub(crate) fn gather(roots: &[&str]) -> Result<Gathered, String> {
    let (mut named, mut all) = (Vec::new(), Vec::new());
    for root in roots {
        let path = Path::new(root);
        if !path.exists() {
            return Err(format!("`{root}` doesn't exist"));
        }
        collect(path, &mut named);
        let app = app_folder(path);
        collect(app.as_deref().unwrap_or(path), &mut all);
    }
    for list in [&mut named, &mut all] {
        list.sort();
        list.dedup();
    }
    Ok(Gathered { named, all })
}

/// The programs among `files`: each file no other one imports starts one,
/// with the files it imports. An app split into files (`bank.kn` and its
/// `screens/`) is checked as one program, so its screens see its `app` and
/// `theme`, and two apps in one folder don't see each other's.
pub(crate) fn programs(files: &[PathBuf]) -> Vec<Vec<PathBuf>> {
    let imports: Vec<Vec<PathBuf>> = files
        .iter()
        .map(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            kente_types::local_imports(f, &text)
                .iter()
                .map(|p| normalize(p))
                .collect()
        })
        .collect();
    let imported: std::collections::HashSet<&PathBuf> = imports.iter().flatten().collect();
    let mut roots: Vec<Vec<PathBuf>> = files
        .iter()
        .filter(|f| !imported.contains(&normalize(f)))
        .map(|f| vec![f.clone()])
        .collect();
    // Files that only import each other: check them together.
    let reached: std::collections::HashSet<PathBuf> = reach(files, &imports, &roots);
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

/// The folder of the app `path` (a file or folder) belongs to: the nearest
/// one with a `kente.toml`, itself or above it.
fn app_folder(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let found = path
        .ancestors()
        .find(|d| d.join("kente.toml").is_file())?
        .to_path_buf();
    // Shown relative, as the user typed it.
    let cwd = std::env::current_dir().ok()?;
    match found.strip_prefix(&cwd) {
        Ok(p) if p.as_os_str().is_empty() => Some(PathBuf::from(".")),
        Ok(p) => Some(p.to_path_buf()),
        Err(_) => Some(found),
    }
}

/// Every collected file a program of `roots` takes in.
fn reach(
    files: &[PathBuf],
    imports: &[Vec<PathBuf>],
    roots: &[Vec<PathBuf>],
) -> std::collections::HashSet<PathBuf> {
    let index: std::collections::HashMap<PathBuf, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (normalize(f), i))
        .collect();
    let mut seen = std::collections::HashSet::new();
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

/// `./a/../b.kn` → `b.kn`, as imports are resolved.
pub(crate) fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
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

/// `.kn` files under `path`, skipping hidden folders, `target` and `.kente`.
pub(crate) fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().is_some_and(|e| e == "kn") {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two apps in one folder, one of them split into files: each is its own
    /// program, so the split app's screen sees its own `app`.
    #[test]
    fn each_app_is_checked_with_its_own_files() {
        let dir = std::env::temp_dir().join(format!("kente-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("screens")).unwrap();
        let write = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        write(
            "bank.kn",
            "use \"./screens/home\" { Home }\n\napp Bank {\n  state txns = [1, 2]\n  start Home()\n}\n",
        );
        write(
            "screens/home.kn",
            "pub screen Home {\n  view {\n    Text(\"{app.txns.count}\")\n  }\n}\n\ntest \"home counts\" {\n  let bank = launch(Home())\n  bank.waitFor(text: \"2\")\n}\n",
        );
        write(
            "other.kn",
            "app Other {\n  state name = \"x\"\n  view {\n    Text(name)\n  }\n}\n",
        );
        let mut files = Vec::new();
        collect(&dir, &mut files);
        files.sort();
        let progs = programs(&files);
        assert_eq!(progs.len(), 2, "{progs:?}");
        for p in &progs {
            let checked = kente_types::check_files(p);
            for (id, f) in checked.user_files() {
                assert!(checked.diagnostics(id).is_empty(), "{}", f.path.display());
            }
        }
        // A screen's test runs in its app, and says which file it's in.
        let bank = progs.iter().find(|p| p[0].ends_with("bank.kn")).unwrap();
        let b = crate::build::build_all(bank, false).unwrap();
        let tests = &b.module.program.tests;
        assert_eq!(tests.len(), 1);
        assert!(
            tests[0].file.ends_with("screens/home.kn"),
            "{}",
            tests[0].file
        );
        let results = kente_runtime::testing::run_tests(std::rc::Rc::new(b.module), &[], None);
        assert!(results[0].failure.is_none(), "{:?}", results[0].failure);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
