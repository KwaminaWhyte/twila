//! Every syntax diagnostic has an input in `tests/diagnostics/E01xx_*.kn`.
//! For each file this checks (AGENTS.md rule 1, docs/04 §2):
//! - every diagnostic has the code in the file name (one root cause, one error)
//! - the first fix-it, applied, leaves a file with no errors
//! - the code has a `kente explain` entry
//! - the rendered output matches its snapshot (`cargo insta review` to update)

use std::path::{Path, PathBuf};

use kente_diagnostics::{Style, apply_edits, explain, render};

fn inputs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/diagnostics");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "kn")
                && p.file_name().unwrap().to_string_lossy().starts_with("E01")
        })
        .collect();
    files.sort();
    files
}

#[test]
fn syntax_diagnostics() {
    let files = inputs();
    assert!(!files.is_empty());
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/diagnostics/snapshots");
    for path in files {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let code = &stem[..5];
        let file = format!("{stem}.kn");
        let text = std::fs::read_to_string(&path).unwrap();
        let parse = kente_syntax::parse(&text);
        let errors = parse.errors();

        assert!(!errors.is_empty(), "{file}: expected an error, got none");
        for d in errors {
            assert_eq!(
                d.code, code,
                "{file}: one root cause should give one error, also got {} ({})",
                d.code, d.message
            );
        }
        assert!(
            explain::lookup(code).is_some(),
            "{code} has no `kente explain` entry"
        );

        if let Some(fix) = errors[0].fixes.first() {
            let fixed = apply_edits(&text, &fix.edits);
            let again = kente_syntax::parse(&fixed);
            assert!(
                again.errors().is_empty(),
                "{file}: the fix `{}` doesn't compile:\n{fixed}\n{:?}",
                fix.title,
                again.errors()
            );
        }

        let rendered: String = errors
            .iter()
            .map(|d| render(d, &file, &text, Style::default()))
            .collect::<Vec<_>>()
            .join("\n");
        insta::with_settings!({
            snapshot_path => &snapshots,
            prepend_module_to_snapshot => false,
            omit_expression => true,
            input_file => &path,
        }, {
            insta::assert_snapshot!(stem.clone(), rendered);
        });
    }
}
