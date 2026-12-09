//! `twila fmt`: rewrites `.twl` files in the one Twila layout (ADR-012).
//! `--check` changes nothing and fails if any file isn't formatted, for CI.

use std::path::Path;
use std::process::ExitCode;

use twila_syntax::fmt::{format, same_tokens};

pub fn run(args: &[&str]) -> ExitCode {
    let check = args.contains(&"--check");
    let mut roots: Vec<&str> = args.iter().copied().filter(|a| *a != "--check").collect();
    if let Some(flag) = roots.iter().find(|a| a.starts_with('-')) {
        // The one layout has no options (ADR-012); `--check` only reports.
        return crate::help::unknown_flag("fmt", flag, &["--check"]);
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
        if path.is_file() && path.extension().is_none_or(|x| x != "twl") {
            eprintln!("error: `{root}` isn't a .twl file");
            return ExitCode::FAILURE;
        }
        crate::check::collect(path, &mut files);
    }
    files.sort();
    if files.is_empty() {
        eprintln!("{}", crate::check::no_files(&roots));
        return ExitCode::FAILURE;
    }

    let mut changed = Vec::new();
    let mut broken = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            eprintln!("error: can't read `{}` as UTF-8 text", file.display());
            return ExitCode::FAILURE;
        };
        let Some(out) = format(&text) else {
            broken.push(file);
            continue;
        };
        if out == text {
            continue;
        }
        // The formatter only moves spaces; never write anything else.
        if !same_tokens(&text, &out) {
            eprintln!(
                "error: formatting `{}` would change its code; this is a bug in `twila fmt`",
                file.display()
            );
            return ExitCode::FAILURE;
        }
        if !check && let Err(e) = std::fs::write(file, &out) {
            eprintln!("error: can't write `{}`: {e}", file.display());
            return ExitCode::FAILURE;
        }
        changed.push(file);
    }

    for f in &broken {
        eprintln!(
            "error: `{}` has syntax errors, so it wasn't formatted",
            f.display()
        );
    }
    if !broken.is_empty() {
        eprintln!();
        eprintln!("help: see them with");
        eprintln!("  │ twila check {}", broken[0].display());
    }
    let n = files.len();
    let files_word = if n == 1 { "file" } else { "files" };
    if check {
        for f in &changed {
            println!("not formatted: {}", f.display());
        }
        if changed.is_empty() && broken.is_empty() {
            println!("✓ {n} {files_word} formatted");
            return ExitCode::SUCCESS;
        }
        if !changed.is_empty() {
            let need = if changed.len() == 1 { "needs" } else { "need" };
            println!("✗ {} of {n} {files_word} {need} `twila fmt`", changed.len());
        }
        return ExitCode::FAILURE;
    }
    for f in &changed {
        println!("formatted {}", f.display());
    }
    println!("✓ {n} {files_word}: {} changed", changed.len());
    if broken.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
