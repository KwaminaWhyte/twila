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
fn check_reports_a_bad_ios_team_in_kente_toml() {
    let dir = std::env::temp_dir().join(format!("kente-team-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("app.kn"),
        "app Team {\n  start Home()\n}\n\nscreen Home {\n  view {\n    Text(\"Hi\")\n  }\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("kente.toml"), "[ios]\nteam = \"abc\"\n").unwrap();
    let app = dir.join("app.kn");
    let (ok, out) = kente(&["check", app.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!ok, "{out}");
    assert!(
        out.contains("`team` is a 10-character Apple team ID"),
        "{out}"
    );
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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kente-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn kente_in(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kente"))
        .args(args)
        .current_dir(dir)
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

#[test]
fn new_writes_an_app_that_checks_with_agents_md() {
    let dir = scratch("new");
    let (ok, out) = kente_in(&dir, &["new", "market-list"]);
    assert!(ok, "{out}");
    let app = dir.join("market-list");
    let agents = std::fs::read_to_string(app.join("AGENTS.md")).unwrap();
    assert!(
        agents.contains(
            "Always run `kente check --json` after edits; fix all errors before continuing."
        ),
        "{agents}"
    );
    assert!(agents.contains("`app/screens/home.kn`"), "{agents}");
    assert_eq!(
        std::fs::read_to_string(app.join("CLAUDE.md")).unwrap(),
        "@AGENTS.md\n"
    );
    assert!(
        std::fs::read_to_string(app.join("app/app.kn"))
            .unwrap()
            .contains("app MarketList {")
    );
    // Run in the project folder, commands find the app in `app/`.
    let (ok, out) = kente_in(&app, &["run", "--headless"]);
    assert!(ok && out.contains("title=\"Market List\""), "{out}");
    let (ok, out) = kente_in(&app, &["check"]);
    assert!(ok, "{out}");
    let (ok, out) = kente_in(&app, &["test"]);
    assert!(ok && out.contains("✓ 2 passed"), "{out}");
    let (ok, out) = kente_in(&app, &["fmt", "--check", "."]);
    assert!(ok, "{out}");
    // Not over an app that's there.
    let (ok, out) = kente_in(&dir, &["new", "market-list"]);
    assert!(!ok && out.contains("isn't empty"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn docs_llm_writes_llms_txt_and_the_full_reference() {
    let dir = scratch("docs");
    let (ok, out) = kente_in(&dir, &["docs", "--llm", "--out", "public"]);
    assert!(ok, "{out}");
    let full = std::fs::read_to_string(dir.join("public/llms-full.txt")).unwrap();
    let index = std::fs::read_to_string(dir.join("public/llms.txt")).unwrap();
    assert!(full.starts_with("# Kente reference for AI agents"));
    assert!(full.len().div_ceil(4) <= 25_000, "{} bytes", full.len());
    assert!(index.contains("(llms-full.txt)"), "{index}");
    let (ok, printed) = kente_in(&dir, &["docs", "--llm"]);
    assert!(ok);
    assert_eq!(printed, full);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fix_applies_a_high_confidence_fix() {
    let dir = scratch("fix");
    std::fs::write(
        dir.join("a.kn"),
        "app A {\n  state x = .5\n  view {\n    Text(\"{x}\")\n  }\n}\n",
    )
    .unwrap();
    let (ok, out) = kente_in(&dir, &["fix", "a.kn"]);
    assert!(ok, "{out}");
    assert!(
        out.starts_with("fixed a.kn:2: add the leading zero (E0129)\n"),
        "{out}"
    );
    assert!(out.ends_with("✓ checked 1 file: no errors\n"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}
