//! Every diagnostic from the front end (syntax, names, types, and the
//! warnings: `W` codes) has an input in `tests/diagnostics/`:
//! a file `CODE_what.twl`, or a folder `CODE_what/` whose `main.twl` imports
//! the other files (and a `stored.lock` beside it, for E0217, and a `twila.toml`, read too). For each one this checks (AGENTS.md rule 1, docs/04 §2):
//! - every diagnostic has the code in the name (one root cause, one error)
//! - the first fix-it, applied, leaves a program with no errors
//! - the code has a `twila explain` entry
//! - the rendered output matches its snapshot (`cargo insta review` to update)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use twila_diagnostics::{Diagnostic, Style, apply_edits, explain, render};
use twila_hir::hir::FileId;
use twila_types::Checked;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/diagnostics")
}

/// A case's files: path in the case → text. Folders too (a package's,
/// for E0231), but not `assets/`.
fn case_files(path: &Path) -> HashMap<String, String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
        for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "assets") {
                    walk(&p, base, out);
                }
            // twila.toml too: its `[env]` keys (E0220); stored.lock for
            // E0217; twila.lock for packages.
            } else if p
                .extension()
                .is_some_and(|e| e == "twl" || e == "toml" || e == "lock")
            {
                out.push(p.strip_prefix(base).unwrap().to_path_buf());
            }
        }
    }
    let paths: Vec<PathBuf> = if path.is_dir() {
        let mut out = Vec::new();
        walk(path, path, &mut out);
        out
    } else {
        vec![PathBuf::from(path.file_name().unwrap())]
    };
    let base = if path.is_dir() {
        path
    } else {
        path.parent().unwrap()
    };
    paths
        .iter()
        .map(|p| {
            let name = p.to_string_lossy().replace('\\', "/");
            (name, std::fs::read_to_string(base.join(p)).unwrap())
        })
        .collect()
}

fn load(files: &HashMap<String, String>, root: &str, assets: &[PathBuf]) -> Checked {
    let names: Vec<PathBuf> = files.keys().map(PathBuf::from).collect();
    twila_types::check_with(
        &[PathBuf::from(root)],
        &|p| files.get(&p.to_string_lossy().into_owned()).cloned(),
        &|dir| {
            if dir == Path::new("assets") {
                assets.to_vec()
            } else {
                names.clone()
            }
        },
    )
}

/// A folder case's `assets/` files (fonts, by name: they can be empty).
fn case_assets(path: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(path.join("assets"))
        .map(|d| {
            d.flatten()
                .map(|e| PathBuf::from("assets").join(e.file_name()))
                .collect()
        })
        .unwrap_or_default()
}

/// (file name, text, diagnostic) for every error in the program, and
/// with `warnings`, every warning too.
fn reported(c: &Checked, warnings: bool) -> Vec<(String, &str, &Diagnostic)> {
    c.user_files()
        .flat_map(|(id, f): (FileId, _)| {
            let name = f.path.to_string_lossy().into_owned();
            let mut all = c.diagnostics(id);
            if warnings {
                all.extend(c.warnings(id));
            }
            all.into_iter()
                .map(move |d| (name.clone(), f.text.as_str(), d))
        })
        .collect()
}

#[test]
fn every_diagnostic_has_a_snapshot_and_a_working_fix() {
    let mut cases: Vec<PathBuf> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            (name.starts_with('E') || name.starts_with('W'))
                && (p.is_dir() || name.ends_with(".twl"))
        })
        .collect();
    cases.sort();
    assert!(cases.len() >= 40, "only {} cases", cases.len());

    for path in cases {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let code = &stem[..5];
        let files = case_files(&path);
        let root = if path.is_dir() {
            "main.twl".to_string()
        } else {
            format!("{stem}.twl")
        };
        let assets = case_assets(&path);
        let program = load(&files, &root, &assets);
        let warns = code.starts_with('W');
        let found = reported(&program, warns);

        assert!(!found.is_empty(), "{stem}: expected an error, got none");
        for (_, _, d) in &found {
            assert_eq!(
                d.code, code,
                "{stem}: one root cause should give one error, also got {} ({})",
                d.code, d.message
            );
        }
        assert!(
            explain::lookup(code).is_some(),
            "{code} has no `twila explain` entry"
        );

        let (file, text, first) = &found[0];
        if let Some(fix) = first.fixes.first() {
            let mut fixed = files.clone();
            fixed.insert(file.clone(), apply_edits(text, &fix.edits));
            let again = load(&fixed, &root, &assets);
            let left: Vec<&String> = reported(&again, warns)
                .into_iter()
                .map(|(_, _, d)| &d.message)
                .collect();
            assert!(
                left.is_empty(),
                "{stem}: the fix `{}` doesn't work:\n{}\n{left:?}",
                fix.title,
                fixed[file],
            );
        }

        let rendered = found
            .iter()
            .map(|(f, text, d)| render(d, f, text, Style::default()))
            .collect::<Vec<_>>()
            .join("\n");
        insta::with_settings!({
            snapshot_path => dir().join("snapshots"),
            prepend_module_to_snapshot => false,
            omit_expression => true,
        }, {
            insta::assert_snapshot!(stem.clone(), rendered);
        });
    }
}
