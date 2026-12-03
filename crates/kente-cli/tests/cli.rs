//! Runs the real `kente` binary.

use std::path::{Path, PathBuf};
use std::process::Command;

fn kente(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kente"))
        .args(args)
        .current_dir(repo())
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn check_passes_on_the_examples() {
    let (ok, out) = kente(&["check", "examples"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("✓ checked "), "{out}");
}

#[test]
fn check_reports_errors_and_fails() {
    let (ok, out) = kente(&["check", "tests/diagnostics/E0123_semicolon.kn"]);
    assert!(!ok);
    assert!(
        out.contains("error[E0123]: Kente doesn't use semicolons"),
        "{out}"
    );
    assert!(out.contains("✗ 1 error in 1 file"), "{out}");
}

#[test]
fn check_json_follows_the_docs_04_schema() {
    let (ok, out) = kente(&["check", "tests/diagnostics/E0129_leading_dot.kn", "--json"]);
    assert!(!ok);
    assert!(
        out.starts_with(
            "{\"command\":\"check\",\"files\":1,\"ok\":false,\"diagnostics\":[{\"code\":\"E0129\""
        ),
        "{out}"
    );
    assert!(
        out.contains("\"fixes\":[{\"title\":\"add the leading zero\",\"confidence\":\"high\""),
        "{out}"
    );
}

#[test]
fn explain_knows_syntax_codes() {
    let (ok, out) = kente(&["explain", "E0127"]);
    assert!(ok);
    assert!(
        out.starts_with("E0127: two statements on one line"),
        "{out}"
    );
}

#[test]
fn unknown_command_is_explained() {
    let (ok, out) = kente(&["chek"]);
    assert!(!ok);
    assert!(
        out.contains("doesn't have a command called `chek`"),
        "{out}"
    );
}
