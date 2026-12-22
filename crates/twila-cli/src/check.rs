//! `twila check`: reports every error and warning in `.twl` files and the files they
//! import: syntax, names and types.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use twila_diagnostics::{Style, render, to_json};

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let json = args.contains(&"--json");
    let roots: Vec<&str> = args.iter().copied().filter(|a| *a != "--json").collect();
    if let Some(flag) = roots.iter().find(|a| a.starts_with('-')) {
        return crate::help::unknown_flag("check", flag, &["--json"]);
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

/// What `twila check` prints for `roots` (the current folder when there
/// are none), and whether there were no errors. `twila mcp` gives the same
/// text. A failure to read the files comes back as `Err`, ready to print.
pub fn report(roots: &[&str], json: bool, color: bool) -> Result<(String, bool), String> {
    let roots: Vec<&str> = if roots.is_empty() {
        vec!["."]
    } else {
        roots.to_vec()
    };
    let files = gather(&roots).map_err(|e| format!("error: {e}"))?.all;
    if files.is_empty() {
        return Err(no_files(&roots));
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
    let groups = programs(&files);
    let apps = app_folders(&groups);
    for roots in groups {
        let left_over = is_left_over(&roots, &apps);
        if let Some(entry) = roots.first() {
            crate::pkg::ensure(entry)?;
        }
        let checked = twila_types::check_files(&roots);
        // twila.toml's `[env]` (ADR-028) and `[auth]` (ADR-033) tables.
        // Its `[app]` and `[ios]` tables too, so a bad team ID shows here
        // and not only at `twila build ios`.
        let app_error: Option<String> = roots.first().and_then(|entry| {
            let dir = twila_types::project_dir(entry);
            let text = std::fs::read_to_string(dir.join("twila.toml")).ok()?;
            crate::config::parse(&text, dir).err()
        });
        let toml_errors: Vec<&String> = checked
            .env
            .errors
            .iter()
            .chain(&checked.auth.errors)
            .chain(&checked.pay.errors)
            .chain(&app_error)
            .collect();
        let clean = toml_errors.is_empty()
            && checked
                .user_files()
                .all(|(id, _)| checked.diagnostics(id).is_empty());
        if clean {
            write_lock(&checked, &roots);
        }
        // twila.toml's mistakes, once per folder.
        if let Some((_, entry)) = checked.user_files().next()
            && !toml_errors.is_empty()
        {
            let toml = twila_types::project_dir(&entry.path).join("twila.toml");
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
            let warned = checked.warnings(id);
            // The app builds without this file, so asking `model.twl` for a
            // type that's gone from it stops nothing. Any other mistake may
            // be in a new screen the app doesn't open yet: an error.
            let stale = left_over
                && found
                    .iter()
                    .all(|d| d.code == "E0603" && d.message.contains("has nothing called"));
            let (found, warned) = if stale {
                let all = found.into_iter().map(|d| {
                    let mut d = d.clone();
                    d.severity = twila_diagnostics::Severity::Warning;
                    d
                });
                (Vec::new(), all.chain(warned.into_iter().cloned()).collect())
            } else {
                (
                    found.into_iter().cloned().collect::<Vec<_>>(),
                    warned.into_iter().cloned().collect::<Vec<_>>(),
                )
            };
            if !found.is_empty() {
                bad_files += 1;
            }
            warnings += warned.len();
            errors += found.len();
            for d in found.iter().chain(&warned) {
                // A sample screen still asking for `Item` after `model.twl`
                // was rewritten: deleting it is the fix, not adding `Item`.
                let noted;
                let d = if left_over && matches!(d.code, "E0102" | "E0103" | "E0106" | "E0603") {
                    let name = file
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_default();
                    noted = d.clone().with_note(format!(
                        "the app doesn't use {name}: if it's left over, delete it"
                    ));
                    &noted
                } else {
                    d
                };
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
fn write_lock(checked: &twila_types::Checked, roots: &[PathBuf]) {
    let Some(entry) = roots.first() else {
        return;
    };
    let path = twila_types::stored::lock_path(entry);
    let old = std::fs::read_to_string(&path).ok();
    if let Some(text) = twila_types::stored::lock_text(checked, old.as_deref())
        && old.as_deref() != Some(text.as_str())
        && let Err(e) = std::fs::write(&path, text)
    {
        eprintln!("warning: couldn't write `{}`: {e}", path.display());
    }
}

/// The `.twl` files a command was given.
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
        if path.is_file() && path.extension().is_none_or(|x| x != "twl") {
            return Err(format!("`{root}` isn't a .twl file"));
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

/// The programs among `files` (see [`twila_driver::workspace::programs`]).
/// The folders whose `app/app.twl` starts one of `groups`.
pub(crate) fn app_folders(groups: &[Vec<PathBuf>]) -> std::collections::HashSet<PathBuf> {
    groups
        .iter()
        .filter_map(|g| g.first())
        .filter(|f| f.file_name().is_some_and(|n| n == "app.twl"))
        .filter_map(|f| twila_driver::workspace::app_folder(f))
        .collect()
}

/// A program in an app's folder that doesn't start with its `app.twl`:
/// files the app doesn't use.
pub(crate) fn is_left_over(program: &[PathBuf], apps: &std::collections::HashSet<PathBuf>) -> bool {
    program.first().is_some_and(|f| {
        f.file_name().is_none_or(|n| n != "app.twl")
            && twila_driver::workspace::app_folder(f).is_some_and(|d| apps.contains(&d))
    })
}

pub(crate) fn programs(files: &[PathBuf]) -> Vec<Vec<PathBuf>> {
    twila_driver::workspace::programs(files, &|f| std::fs::read_to_string(f).ok())
}

/// The folder of the app `path` (a file or folder) belongs to: the nearest
/// one with a `twila.toml`, itself or above it.
fn app_folder(path: &Path) -> Option<PathBuf> {
    let found = twila_driver::workspace::app_folder(path)?;
    // Shown relative, as the user typed it.
    let cwd = std::env::current_dir().ok()?;
    match found.strip_prefix(&cwd) {
        Ok(p) if p.as_os_str().is_empty() => Some(PathBuf::from(".")),
        Ok(p) => Some(p.to_path_buf()),
        Err(_) => Some(found),
    }
}

pub(crate) use twila_driver::workspace::{collect, normalize};

/// The error for roots with no `.twl` files in them, and what to do.
pub(crate) fn no_files(roots: &[&str]) -> String {
    if roots == ["."] {
        "error: there are no .twl files here: run this in an app's folder, or make one with `twila new my-app`".to_string()
    } else {
        format!("error: there are no .twl files in {}", roots.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two apps in one folder, one of them split into files: each is its own
    /// program, so the split app's screen sees its own `app`.
    #[test]
    fn each_app_is_checked_with_its_own_files() {
        let dir = std::env::temp_dir().join(format!("twila-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("screens")).unwrap();
        let write = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        write(
            "bank.twl",
            "use \"./screens/home\" { Home }\n\napp Bank {\n  state txns = [1, 2]\n  start Home()\n}\n",
        );
        write(
            "screens/home.twl",
            "pub screen Home {\n  view {\n    Text(\"{app.txns.count}\")\n  }\n}\n\ntest \"home counts\" {\n  let bank = launch(Home())\n  bank.waitFor(text: \"2\")\n}\n",
        );
        write(
            "other.twl",
            "app Other {\n  state name = \"x\"\n  view {\n    Text(name)\n  }\n}\n",
        );
        let mut files = Vec::new();
        collect(&dir, &mut files);
        files.sort();
        let progs = programs(&files);
        assert_eq!(progs.len(), 2, "{progs:?}");
        for p in &progs {
            let checked = twila_types::check_files(p);
            for (id, f) in checked.user_files() {
                assert!(checked.diagnostics(id).is_empty(), "{}", f.path.display());
            }
        }
        // A screen's test runs in its app, and says which file it's in.
        let bank = progs.iter().find(|p| p[0].ends_with("bank.twl")).unwrap();
        let b = crate::build::build_all(bank, false).unwrap();
        let tests = &b.module.program.tests;
        assert_eq!(tests.len(), 1);
        assert!(
            tests[0].file.ends_with("screens/home.twl"),
            "{}",
            tests[0].file
        );
        let results = twila_runtime::testing::run_tests(std::rc::Rc::new(b.module), &[], None);
        assert!(results[0].failure.is_none(), "{:?}", results[0].failure);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The sample screens still asking for `Item` after `model.twl` was
    /// rewritten: their errors say the app doesn't use them.
    #[test]
    fn errors_in_files_the_app_left_behind_say_so() {
        let dir = std::env::temp_dir().join(format!("twila-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app/screens")).unwrap();
        let write = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        write(
            "twila.toml",
            "[app]\nname = \"Quiz\"\nid = \"dev.twila.quiz\"\n",
        );
        write(
            "app/app.twl",
            "use \"./screens/quiz\" { Quiz }\n\napp QuizApp {\n  start Quiz()\n}\n",
        );
        write("app/model.twl", "pub type Question {\n  text: String\n}\n");
        write(
            "app/screens/quiz.twl",
            "use \"../model\" { Question }\n\npub screen Quiz {\n  state q = Question(text: \"Ready?\")\n\n  view {\n    Text(q.text)\n  }\n}\n",
        );
        write(
            "app/screens/home.twl",
            "use \"../model\" { Item }\n\npub screen Home {\n  view {\n    Text(\"Items\")\n  }\n}\n",
        );
        let root = dir.to_string_lossy().into_owned();
        let (out, ok) = report(&[root.as_str()], false, false).unwrap();
        // The app builds without it, so it's a warning.
        assert!(ok, "{out}");
        assert!(out.contains("no errors, 1 warning"), "{out}");
        assert!(
            out.contains("the app doesn't use home.twl: if it's left over, delete it"),
            "{out}"
        );
        assert_eq!(out.matches("doesn't use").count(), 1, "{out}");
        // A new screen with a mistake of its own is still an error.
        write(
            "app/screens/home.twl",
            "use \"../model\" { Item }\n\npub screen Home {\n  view {\n    Txt(\"Items\")\n  }\n}\n",
        );
        let (_, ok) = report(&[root.as_str()], false, false).unwrap();
        assert!(!ok);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
