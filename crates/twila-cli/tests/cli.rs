//! Runs the real `twila` binary.

use std::path::{Path, PathBuf};
use std::process::Command;

fn twila(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_twila"))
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
    let (ok, out) = twila(&["check", "examples"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("✓ checked "), "{out}");
}

#[test]
fn check_reports_a_bad_ios_team_in_twila_toml() {
    let dir = std::env::temp_dir().join(format!("twila-team-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("app.twl"),
        "app Team {\n  start Home()\n}\n\nscreen Home {\n  view {\n    Text(\"Hi\")\n  }\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("twila.toml"), "[ios]\nteam = \"abc\"\n").unwrap();
    let app = dir.join("app.twl");
    let (ok, out) = twila(&["check", app.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!ok, "{out}");
    assert!(
        out.contains("`team` is a 10-character Apple team ID"),
        "{out}"
    );
}

#[test]
fn check_reports_errors_and_fails() {
    let (ok, out) = twila(&["check", "tests/diagnostics/E0123_semicolon.twl"]);
    assert!(!ok);
    assert!(
        out.contains("error[E0123]: Twila doesn't use semicolons"),
        "{out}"
    );
    assert!(out.contains("✗ 1 error in 1 file"), "{out}");
}

#[test]
fn check_json_follows_the_docs_04_schema() {
    let (ok, out) = twila(&["check", "tests/diagnostics/E0129_leading_dot.twl", "--json"]);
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
    let (ok, out) = twila(&["explain", "E0127"]);
    assert!(ok);
    assert!(
        out.starts_with("E0127: two statements on one line"),
        "{out}"
    );
}

#[test]
fn unknown_command_is_explained() {
    let (ok, out) = twila(&["chek"]);
    assert!(!ok);
    assert!(out.contains("has no command `chek`"), "{out}");
    assert!(out.contains("did you mean `check`?"), "{out}");
    // Short: no list of every command after it.
    assert!(out.lines().count() < 6, "{out}");
}

#[test]
fn twila_alone_says_where_to_start() {
    let (ok, out) = twila(&[]);
    assert!(ok, "{out}");
    assert!(out.contains("twila new my-app"), "{out}");
    assert!(out.contains("`twila help`"), "{out}");
}

#[test]
fn every_command_answers_help() {
    for cmd in [
        "new",
        "check",
        "fix",
        "fmt",
        "test",
        "run",
        "dev",
        "build",
        "bench",
        "drive",
        "crashes",
        "i18n",
        "add",
        "remove",
        "install",
        "publish-update",
        "updates",
        "mock-server",
        "doctor",
        "explain",
        "docs",
        "mcp",
        "lsp",
    ] {
        let (ok, out) = twila(&[cmd, "--help"]);
        assert!(ok, "twila {cmd} --help: {out}");
        assert!(out.contains("Usage: twila"), "twila {cmd} --help: {out}");
    }
    let (ok, out) = twila(&["help", "check"]);
    assert!(ok && out.starts_with("Usage: twila check"), "{out}");
}

#[test]
fn a_mistyped_flag_gets_the_right_one() {
    for (args, want) in [
        (&["check", "--jsn"][..], "did you mean `--json`?"),
        (&["test", "--filtr", "x"][..], "did you mean `--filter`?"),
        (&["fmt", "--chek"][..], "did you mean `--check`?"),
        (&["run", "--headles"][..], "did you mean `--headless`?"),
        (&["dev", "--wbe"][..], "did you mean `--web`?"),
        (&["doctor", "--jsn"][..], "did you mean `--json`?"),
    ] {
        let (ok, out) = twila(args);
        assert!(!ok, "{args:?}: {out}");
        assert!(out.contains(want), "{args:?}: {out}");
    }
}

#[test]
fn a_file_that_isnt_twila_is_named() {
    for args in [
        &["check", "README.md"][..],
        &["fmt", "README.md"][..],
        &["run", "--headless", "README.md"][..],
    ] {
        let (ok, out) = twila(args);
        assert!(!ok, "{args:?}: {out}");
        assert!(
            out.contains("`README.md` isn't a .twl file"),
            "{args:?}: {out}"
        );
    }
}

#[test]
fn explain_suggests_the_likely_code() {
    let (ok, out) = twila(&["explain", "E0299"]);
    assert!(!ok);
    assert!(out.contains("did you mean `E0209`"), "{out}");
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("twila-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn twila_in(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_twila"))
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
    let (ok, out) = twila_in(&dir, &["new", "market-list"]);
    assert!(ok, "{out}");
    let app = dir.join("market-list");
    let agents = std::fs::read_to_string(app.join("AGENTS.md")).unwrap();
    assert!(
        agents.contains(
            "Always run `twila check --json` after edits; fix all errors before continuing."
        ),
        "{agents}"
    );
    assert!(agents.contains("`app/screens/home.twl`"), "{agents}");
    assert_eq!(
        std::fs::read_to_string(app.join("CLAUDE.md")).unwrap(),
        "@AGENTS.md\n"
    );
    assert!(
        std::fs::read_to_string(app.join("app/app.twl"))
            .unwrap()
            .contains("app MarketList {")
    );
    // Run in the project folder, commands find the app in `app/`.
    let (ok, out) = twila_in(&app, &["run", "--headless"]);
    assert!(ok && out.contains("title=\"Market List\""), "{out}");
    let (ok, out) = twila_in(&app, &["check"]);
    assert!(ok, "{out}");
    let (ok, out) = twila_in(&app, &["test"]);
    assert!(ok && out.contains("✓ 2 passed"), "{out}");
    let (ok, out) = twila_in(&app, &["fmt", "--check", "."]);
    assert!(ok, "{out}");
    // Not over an app that's there.
    let (ok, out) = twila_in(&dir, &["new", "market-list"]);
    assert!(!ok && out.contains("isn't empty"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The unhappy paths a newcomer meets first, each with what to do next.
#[test]
fn a_new_app_s_mistakes_say_what_to_do() {
    let dir = scratch("mistakes");
    // Nothing here yet.
    let (ok, out) = twila_in(&dir, &["check"]);
    assert!(!ok && out.contains("`twila new my-app`"), "{out}");
    let (ok, out) = twila_in(&dir, &["test"]);
    assert!(!ok && out.contains("`twila new my-app`"), "{out}");

    let (ok, out) = twila_in(&dir, &["new", "shop"]);
    assert!(ok, "{out}");
    let app = dir.join("shop");
    // `app.twl` is `app/app.twl` in a project.
    let (ok, out) = twila_in(&app, &["run", "--headless", "app.twl"]);
    assert!(!ok && out.contains("did you mean `app/app.twl`?"), "{out}");
    // A filter that matches nothing fails, rather than passing.
    let (ok, out) = twila_in(&app, &["test", "--filter", "no such test"]);
    assert!(
        !ok && out.contains("no test's name contains `no such test`"),
        "{out}"
    );
    // A failing test's lines all sit under it.
    let home = app.join("app/screens/home.twl");
    let text = std::fs::read_to_string(&home).unwrap();
    std::fs::write(&home, text.replace("\"1 to do\"", "\"2 to do\"")).unwrap();
    let (ok, out) = twila_in(&app, &["test"]);
    assert!(!ok, "{out}");
    let failed = out.lines().position(|l| l.contains("✗ adding")).unwrap();
    let column = out.lines().nth(failed).unwrap().find('✗').unwrap();
    for l in out
        .lines()
        .skip(failed + 1)
        .take_while(|l| !l.starts_with('✗'))
    {
        assert!(
            l.len() - l.trim_start().len() > column,
            "`{l}` isn't under the test:\n{out}"
        );
    }
    assert!(out.contains("the screen shows:"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every starter template, written out by `twila new`, checks, is
/// formatted and passes its own tests, with no server.
#[test]
fn every_template_checks_formats_and_passes_its_tests() {
    let dir = scratch("templates");
    let (ok, list) = twila_in(&dir, &["new", "--list"]);
    assert!(ok, "{list}");
    let names: Vec<&str> = list
        .lines()
        .filter_map(|l| l.strip_prefix("  ")?.split_whitespace().next())
        .collect();
    assert_eq!(
        names,
        ["app", "tabs", "game", "offline-first", "auth", "chat"],
        "{list}"
    );
    for t in names {
        let name = format!("my-{t}");
        let (ok, out) = twila_in(&dir, &["new", &name, "--template", t]);
        assert!(ok, "{t}: {out}");
        let app = dir.join(&name);
        for f in [
            "README.md",
            "AGENTS.md",
            "CLAUDE.md",
            ".mcp.json",
            ".gitignore",
            "twila.toml",
        ] {
            let text = std::fs::read_to_string(app.join(f)).unwrap();
            assert!(!text.contains("{{"), "{t}: a hole left in {f}:\n{text}");
        }
        assert!(!app.join("ABOUT.md").exists() && !app.join("WHERE.md").exists());
        for args in [&["check"][..], &["fmt", "--check", "."], &["test"]] {
            let (ok, out) = twila_in(&app, args);
            assert!(ok, "{t}: twila {}\n{out}", args.join(" "));
        }
    }
    let (ok, out) = twila_in(&dir, &["new", "x", "--template", "nope"]);
    assert!(
        !ok && out.contains("there's no template called `nope`"),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn docs_llm_writes_llms_txt_and_the_full_reference() {
    let dir = scratch("docs");
    let (ok, out) = twila_in(&dir, &["docs", "--llm", "--out", "public"]);
    assert!(ok, "{out}");
    let full = std::fs::read_to_string(dir.join("public/llms-full.txt")).unwrap();
    let index = std::fs::read_to_string(dir.join("public/llms.txt")).unwrap();
    assert!(full.starts_with("# Twila reference for AI agents"));
    assert!(full.len().div_ceil(4) <= 25_000, "{} bytes", full.len());
    assert!(index.contains("(llms-full.txt)"), "{index}");
    let (ok, printed) = twila_in(&dir, &["docs", "--llm"]);
    assert!(ok);
    assert_eq!(printed, full);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fix_applies_a_high_confidence_fix() {
    let dir = scratch("fix");
    std::fs::write(
        dir.join("a.twl"),
        "app A {\n  state x = .5\n  view {\n    Text(\"{x}\")\n  }\n}\n",
    )
    .unwrap();
    let (ok, out) = twila_in(&dir, &["fix", "a.twl"]);
    assert!(ok, "{out}");
    assert!(
        out.starts_with("fixed a.twl:2: add the leading zero (E0129)\n"),
        "{out}"
    );
    assert!(out.ends_with("✓ checked 1 file: no errors\n"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Editors name a file by its full path; an app's files are found relative
/// to the folder it's run in.
#[test]
fn test_takes_an_apps_file_by_its_full_path() {
    let app = repo().canonicalize().unwrap().join("examples/quiz.twl");
    assert!(twila(&["test", app.to_str().unwrap()]).1.contains("passed"));
    let app = repo()
        .canonicalize()
        .unwrap()
        .join("examples/bank/app/app.twl");
    let (_, out) = twila(&["test", app.to_str().unwrap(), "--filter", "no such test"]);
    assert!(out.contains("no test's name contains"), "{out}");
    let one = twila(&["test", app.to_str().unwrap()]);
    assert_eq!(
        one.1.lines().last(),
        twila(&["test", "examples/bank/app/app.twl"])
            .1
            .lines()
            .last()
    );
    assert!(one.1.contains("passed"), "{}", one.1);
}
