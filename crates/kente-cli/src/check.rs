//! `kente check`: reports every error in `.kn` files. For now that's syntax
//! errors; names and types come next in Phase 1.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kente_diagnostics::{Style, render, to_json};

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let json = args.contains(&"--json");
    let mut roots: Vec<&str> = args.iter().copied().filter(|a| *a != "--json").collect();
    if let Some(flag) = roots.iter().find(|a| a.starts_with('-')) {
        eprintln!("error: `kente check` doesn't take `{flag}`");
        eprintln!();
        eprintln!("help: for example");
        eprintln!("  │ kente check examples/ --json");
        return ExitCode::FAILURE;
    }
    if roots.is_empty() {
        roots.push(".");
    }

    let mut files = Vec::new();
    for root in &roots {
        let path = Path::new(root);
        if !path.exists() {
            eprintln!("error: `{root}` doesn't exist");
            return ExitCode::FAILURE;
        }
        collect(path, &mut files);
    }
    files.sort();
    if files.is_empty() {
        eprintln!("error: no `.kn` files in {}", roots.join(", "));
        return ExitCode::FAILURE;
    }

    let style = Style { color };
    let mut human = String::new();
    let mut items = Vec::new();
    let mut errors = 0usize;
    let mut bad_files = 0usize;
    for file in &files {
        let shown = file.to_string_lossy();
        let Ok(text) = std::fs::read_to_string(file) else {
            eprintln!("error: can't read `{shown}` as UTF-8 text");
            return ExitCode::FAILURE;
        };
        let parse = kente_syntax::parse(&text);
        if !parse.errors().is_empty() {
            bad_files += 1;
        }
        for d in parse.errors() {
            errors += 1;
            if json {
                items.push(to_json(d, &shown, &text));
            } else {
                human.push_str(&render(d, &shown, &text, style));
                human.push('\n');
            }
        }
    }

    let n = files.len();
    let files_word = if n == 1 { "file" } else { "files" };
    if json {
        println!(
            "{{\"command\":\"check\",\"files\":{n},\"ok\":{},\"diagnostics\":[{}]}}",
            errors == 0,
            items.join(",")
        );
    } else if errors == 0 {
        println!("✓ checked {n} {files_word}: no errors");
    } else {
        print!("{human}");
        let errors_word = if errors == 1 { "error" } else { "errors" };
        let in_files = if bad_files == 1 { "file" } else { "files" };
        println!("✗ {errors} {errors_word} in {bad_files} {in_files} (checked {n} {files_word})");
    }
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `.kn` files under `path`, skipping hidden folders, `target` and `.kente`.
fn collect(path: &Path, out: &mut Vec<PathBuf>) {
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
