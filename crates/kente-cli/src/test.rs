//! `kente test`: runs the `test` blocks in `.kn` files on the headless host.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use kente_runtime::testing::run_tests;

use crate::build::{build, mocks};

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut roots = Vec::new();
    let mut mock_file = None;
    let mut only = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--mocks" | "--filter" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("error: `{}` needs a value", args[i]);
                    return ExitCode::FAILURE;
                };
                if args[i] == "--mocks" {
                    mock_file = Some(PathBuf::from(v));
                } else {
                    only = Some(v.to_string());
                }
                i += 1;
            }
            "--device" => {
                eprintln!("error: `kente test --device` comes with the device hosts (Phase 3)");
                return ExitCode::FAILURE;
            }
            a if a.starts_with('-') => {
                eprintln!("error: `kente test` doesn't take `{a}`");
                return ExitCode::FAILURE;
            }
            a => roots.push(a),
        }
        i += 1;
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
        crate::check::collect(path, &mut files);
    }
    files.sort();

    let (mut passed, mut failed) = (0, 0);
    for file in &files {
        let b = match build(file, color) {
            Ok(b) => b,
            Err(e) => {
                eprint!("{e}");
                return ExitCode::FAILURE;
            }
        };
        if b.module.program.tests.is_empty() {
            continue;
        }
        // Canned HTTP: `--mocks`, else `<app>.mocks.json` beside the file.
        let beside = file.with_extension("mocks.json");
        let ms = match mock_file
            .as_deref()
            .or(beside.exists().then_some(beside.as_path()))
        {
            Some(f) => match mocks(f) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            },
            None => Vec::new(),
        };
        println!("{}", file.display());
        for r in run_tests(Rc::new(b.module), &ms, only.as_deref()) {
            match r.failure {
                None => {
                    passed += 1;
                    println!("  ✓ {} ({} ms)", r.name, r.ms);
                }
                Some(why) => {
                    failed += 1;
                    println!("  ✗ {}\n    {why}", r.name);
                }
            }
        }
    }
    let total = passed + failed;
    if total == 0 {
        println!("no tests found");
        return ExitCode::SUCCESS;
    }
    if failed == 0 {
        println!("✓ {passed} passed");
        ExitCode::SUCCESS
    } else {
        println!("✗ {failed} failed, {passed} passed");
        ExitCode::FAILURE
    }
}
