//! `twila docs --llm`: the whole reference an AI agent needs, as one
//! Markdown file of at most 25,000 tokens (docs/05 §2). It's put together
//! from the sources of truth, so it never drifts from them: the language
//! reference (docs/02), the standard library as the checker reads it
//! (std/core.twl), the CLI's own help and the error codes `twila explain`
//! knows.

use std::path::Path;
use std::process::ExitCode;

/// The token budget (docs/05 §2).
pub const BUDGET: usize = 25_000;

const LANGUAGE: &str = include_str!("../../../docs/02-language.md");

/// Sections of docs/02 left out: the design's reasons, open questions, and
/// native Swift and Kotlin (agents writing Twila code rarely need them, and
/// the budget is tight). When docs/02 grows past the budget, leave out more
/// here, or say it shorter there.
const SKIPPED: &[&str] = &[
    "## Design rules",
    "## 14. Native escape hatch",
    "## 17. Open questions",
];

/// Paragraphs left out, by how they start: releasing an app, which the
/// CLI's own help below covers.
const LEFT_OUT: &[&str] = &["- **Over-the-air updates**"];

/// Sections whose paragraphs shrink to their first sentence: each view's
/// arguments are in the standard library below, so a line on what it does
/// is enough here, however many views there come to be. An app works in
/// other languages with nothing written, so a line on each part will do.
const SHORTENED: &[&str] = &["### Built-in views", "### Languages"];

const HEADER: &str = "\
# Twila reference for AI agents

> Twila is one language for native iOS and Android apps: `.twl` files compile to native views
> (UIKit, Android Views), with a browser preview and a headless host for tests and agents.

## How to work

- After every edit run `twila check --json` (or the MCP `check` tool) and fix every error.
  Each diagnostic has a code, a place and often a fix; `twila fix` applies the safe ones; `twila explain <code>` says more.
- Run the app with `twila run --headless app.twl` and use it with `twila drive` (`tree`, `tap`, `type`, `wait`).
- Write tests as `test \"...\" { }` blocks next to the screen they test; run them with `twila test`. `twila fmt` formats.
- Only use syntax shown here: if something isn't here, it doesn't exist yet.

## Common mistakes

- No semicolons, one statement per line (E0123, E0127). Numbers need a digit before the dot: `0.5` (E0129).
- Only the first argument of a call may be unnamed: `Text(title, style: .headline)`, `Button(\"Pay\") { pay() }`.
- There's no `null`: optional types are `T?`, the empty value is `none`; unwrap with `??`, `if let` or `?.` (E0206).
- Text interpolation is `\"{name}\"`, not `${name}` or `\\(name)`; a brace in text is `\\{`.
- Other frameworks' words aren't Twila's: `Column`/`Row` (not `VStack`/`HStack`), `.count` (not `length`), `log` (not `print`),
  `if c { a } else { b }` (not `c ? a : b`), `n += 1` (not `n++`), a button's action in its `{ }` block (not `onClick:`).
  `twila check` names Twila's word, often with a fix (E0134).
- Tests check with `expect(shop.sees(\"Paid\"))`, `expect(total == 3)`. Name what `launch` gives
  anything but `app` or `view`: `let shop = launch(Home())`, then `shop.tap(\"Buy\")` (E0126). A test in a file of its own
  needs a `use` for the screens it launches (E0102).
- Controls that change state take a binding with `$`: `TextField(\"Name\", text: $name)`, `Toggle(\"On\", on: $on)` (E0401).
- `let` can't change; `var` can. State that views show is `state` on a screen, a component or the app.
- A call that can fail needs `try` or `catch` (E0302); one that takes time needs `await` inside an `async` function (E0301, E0304).
- `match` must handle every case (E0209). There are no tuples (E0128): declare a `type`.
- Views can't change state while they draw (E0411): change it in `on tap`, a button's block or a function.
- Screens read the app's state as `app.name`. Another file's declarations need `pub` and `use \"./file\" { Name }` (E0603).
  Standard modules need a `use` in each file: `use http`, `use time`, `use device` (E0102). Built-in types (`Float`, `Color`) need none (E0601).
- An app and its screens can't share a name: `app QuizApp { start Quiz() }` (E0104).
- Changing a type? Change or delete every file that uses it, the starter's samples too (E0603).
- `go Rates()` opens any screen; the screen says how it comes up: `Screen(title: \"Rates\", presentation: .sheet)`.
- Colors are named in `theme { }` (`color brand = #E4572E`, then `.brand`) or made with `Color.rgb(red: 228, green: 87, blue: 46)`.
";

pub fn run(args: &[&str]) -> ExitCode {
    let mut llm = false;
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--llm" => llm = true,
            "--out" => {
                let Some(dir) = args.get(i + 1) else {
                    eprintln!(
                        "error: `--out` needs a folder: `twila docs --llm --out site/public`"
                    );
                    return ExitCode::FAILURE;
                };
                out = Some(*dir);
                i += 1;
            }
            a => return crate::help::unknown_flag("docs", a, &["--llm", "--out"]),
        }
        i += 1;
    }
    if !llm {
        println!(
            "The docs: docs/02-language.md (the language), site/ (guides) and `twila explain <code>`.\n\
             `twila docs --llm` prints the whole reference for AI agents in one Markdown file;\n\
             `twila docs --llm --out DIR` writes it as DIR/llms-full.txt, with DIR/llms.txt beside it."
        );
        return ExitCode::SUCCESS;
    }
    let text = reference();
    match out {
        None => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Some(dir) => {
            let dir = Path::new(dir);
            let wrote = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(dir.join("llms-full.txt"), &text))
                .and_then(|()| std::fs::write(dir.join("llms.txt"), index(&text)));
            match wrote {
                Ok(()) => {
                    println!(
                        "Wrote {} and {} (about {} tokens; the budget is {BUDGET}).",
                        dir.join("llms-full.txt").display(),
                        dir.join("llms.txt").display(),
                        tokens(&text)
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: can't write to `{}`: {e}", dir.display());
                    ExitCode::FAILURE
                }
            }
        }
    }
}

/// About how many tokens `text` is: four bytes each, a common rule for
/// English and code.
pub fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// The whole reference.
pub fn reference() -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{HEADER}\nThis reference is for `twila {}`.\n\n",
        crate::VERSION
    ));
    out.push_str("# Language\n\n");
    out.push_str(&language());
    out.push_str("\n# Standard library\n\n");
    out.push_str(
        "The built-in types, functions and views, as the checker reads them. A built-in type is an `interface`; \
         the statics of type `X` live in `extern module x`, whose `fn init` is the constructor `X(...)`. \
         `extern module views` holds the built-in views, each `-> View`; every view also takes the arguments of `ViewArgs`. \
         An argument of type `T?` can be left out: `none`. \
         A trailing `_` lets a name be a keyword: `on_` is the `on:` argument. `X ! E` can fail with `E`.\n\n```twila-std\n",
    );
    out.push_str(&std_surface());
    out.push_str("```\n\n# CLI\n\n```text\n");
    out.push_str(&unpadded(&crate::help::usage()));
    out.push_str("\n```\n\n```text\n");
    out.push_str(&unpadded(crate::run::DRIVE_USAGE));
    out.push_str(
        "\n```\n\n# Error codes\n\n`twila explain <code>` gives each one's long explanation.\n\n",
    );
    for e in twila_diagnostics::explain::ENTRIES {
        out.push_str(&format!("- {}: {}\n", e.code, e.title));
    }
    out
}

/// docs/02 under this file's `# Language`: its own title and the
/// [`SKIPPED`] sections left out.
fn language() -> String {
    let mut out = String::new();
    let mut skipping = false;
    let mut shortening = false;
    let mut fenced = false;
    for line in LANGUAGE.lines() {
        let fence = line.trim_start().starts_with("```");
        if fence {
            fenced = !fenced;
        }
        if !fenced && line.starts_with('#') {
            if line.starts_with("# ") {
                continue;
            }
            if line.starts_with("## ") {
                skipping = SKIPPED.iter().any(|s| line.starts_with(s));
            }
            if line.starts_with("## ") || line.starts_with("### ") {
                shortening = SHORTENED.iter().any(|s| line.starts_with(s));
            }
            if skipping {
                continue;
            }
        }
        if skipping || LEFT_OUT.iter().any(|s| line.starts_with(s)) {
            continue;
        }
        // A paragraph or list item (not code or a table) in a shortened
        // section: its first sentence.
        let prose = shortening
            && !fenced
            && !fence
            && !line.starts_with(['#', '|', ' '])
            && !line.is_empty();
        let line = without_decisions(line);
        if prose {
            out.push_str(first_sentence(&line));
        } else {
            out.push_str(&line);
        }
        out.push('\n');
    }
    out.trim().to_string() + "\n"
}

/// `line` without its ` (ADR-035)`s: why it's so is for the people who work
/// on Twila.
fn without_decisions(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find(" (ADR-") {
        out.push_str(&rest[..i]);
        match rest[i..].find(')') {
            Some(end) => rest = &rest[i + end + 1..],
            None => {
                rest = &rest[i..];
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `text` up to the end of its first sentence: a `.` outside backticks
/// followed by a space.
fn first_sentence(text: &str) -> &str {
    let mut code = false;
    let b = text.as_bytes();
    for (i, c) in b.iter().enumerate() {
        match c {
            b'`' => code = !code,
            b'.' if !code && b.get(i + 1) == Some(&b' ') => return &text[..=i],
            _ => {}
        }
    }
    text
}

/// std/core.twl without its comment lines and blank lines: the signatures,
/// indented one space a level. An empty `interface X {}` whose statics are `extern module x` is left
/// out too: the header says where `X.f` lives, and the empty block says
/// nothing more.
fn std_surface() -> String {
    let src = twila_types::STD_SOURCE;
    let lines: Vec<&str> = src
        .lines()
        .filter(|l| !l.trim().starts_with("//"))
        .collect();
    let mut out = String::new();
    let mut views = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let t = line.trim();
        if line.starts_with("extern module ") {
            views = line.starts_with("extern module views ");
        }
        if let Some(name) = t
            .strip_prefix("interface ")
            .and_then(|r| r.strip_suffix(" {"))
            && lines.get(i).map(|l| l.trim()) == Some("}")
            && src.contains(&format!("\nextern module {} {{", name.to_lowercase()))
        {
            i += 1;
            continue;
        }
        // A line that starts at the edge says a declaration begins.
        if t.is_empty() {
            continue;
        }
        // Every built-in view's function gives a `View`, and the header says
        // what `T?` is when left out.
        let t = if views {
            t.strip_suffix(" -> View").unwrap_or(t)
        } else {
            t
        };
        let t = t.replace("? = none", "?");
        // One space for each level of nesting, not two: the same shape
        // for fewer tokens.
        let indent = line.len() - line.trim_start().len();
        out.push_str(&" ".repeat(indent / 2));
        out.push_str(&t);
        out.push('\n');
    }
    out
}

/// Help text without the spaces that line its descriptions up in a
/// terminal: a command and what it does are two spaces apart, and a line
/// that goes on is indented four. The budget is better spent on words.
fn unpadded(help: &str) -> String {
    let mut out = String::new();
    for line in help.lines() {
        let indent = line.len() - line.trim_start().len();
        let body = line.trim();
        let mut words = String::new();
        let mut spaces = 0;
        for c in body.chars() {
            if c == ' ' {
                spaces += 1;
                continue;
            }
            if spaces > 0 {
                words.push_str(if spaces > 1 { "  " } else { " " });
            }
            spaces = 0;
            words.push(c);
        }
        if !body.is_empty() {
            out.push_str(&" ".repeat(indent.min(4)));
        }
        out.push_str(&words);
        out.push('\n');
    }
    out
}

/// llms.txt (llmstxt.org): what Twila is, and where the full reference is.
pub fn index(full: &str) -> String {
    let mut out = String::from(
        "# Twila\n\n\
         > One language for native iOS and Android apps. Typed, reactive views that are real native controls; \
         a headless host and a driver so agents can run and use the app.\n\n\
         The full reference is one file, made for agents: the language, the standard library, the CLI and the error codes. \
         Run `twila check --json` after every edit and fix every error before going on.\n\n\
         ## Reference\n\n",
    );
    out.push_str(&format!(
        "- [Complete reference](llms-full.txt): everything below in one file, about {} tokens\n",
        tokens(full)
    ));
    let mut fenced = false;
    for line in full.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && let Some(h) = line.strip_prefix("# ") {
            out.push_str(&format!("- {h}\n"));
        }
    }
    out.push_str(
        "\n## Optional\n\n\
         - `twila mcp`: an MCP server with `check`, `fix`, `run`, `drive_*`, `docs_search`, `explain` and `screenshot`\n\
         - `twila explain <code>`: the long explanation of an error code\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_fits_the_budget() {
        let text = reference();
        let n = tokens(&text);
        assert!(
            n <= BUDGET,
            "the reference is about {n} tokens, over {BUDGET}"
        );
        // It has every part.
        for part in [
            "# Language",
            "# Standard library",
            "extern module views",
            "# CLI",
            "twila drive [--port N] <command>",
            "# Error codes",
            "- E0204: ",
            "## Common mistakes",
        ] {
            assert!(text.contains(part), "{part}");
        }
        assert!(!text.contains("Open questions"));
        // No heading above the file's own.
        assert!(!text.lines().any(|l| l.starts_with("# 02")));
    }

    /// Every code block in docs/02 is closed: one left open swallows the
    /// headings after it, and the reference with them.
    #[test]
    fn the_language_doc_closes_every_code_block() {
        let fences = LANGUAGE
            .lines()
            .filter(|l| l.trim_start().starts_with("```"))
            .count();
        assert_eq!(fences % 2, 0, "docs/02 has a code block left open");
    }

    /// Every Twila sample in the reference is real syntax: whole programs
    /// as they are, and the excerpts inside the function, view or
    /// declaration they come from. (Excerpts use names declared elsewhere,
    /// so they can't all type-check alone; docs/02's own samples are
    /// checked against the examples.)
    #[test]
    fn every_sample_parses() {
        let text = reference();
        let mut bad = Vec::new();
        let mut n = 0;
        let mut rest = text.as_str();
        while let Some(start) = rest.find("\n```twl\n") {
            let body = &rest[start + 7..];
            let end = body.find("\n```").expect("a code block is closed");
            let sample = &body[..end + 1];
            rest = &body[end..];
            n += 1;
            // `{ ... }` stands for code left out.
            let sample = sample.replace("...", "");
            for part in parts(&sample) {
                if !parses(&part) {
                    let first = twila_syntax::parse(&part);
                    bad.push(format!("{part}\n  -> {}", first.errors()[0].message));
                }
            }
        }
        assert!(n >= 20, "only {n} samples");
        assert!(
            bad.is_empty(),
            "samples that don't parse:\n{}",
            bad.join("\n\n")
        );
    }

    /// A sample split where a line starts at the margin, other than a
    /// closing brace: declarations and the statements that use them.
    fn parts(sample: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for line in sample.lines() {
            let starts = !line.starts_with([' ', '}', ')', ']', '.']) && !line.trim().is_empty();
            match out.last_mut() {
                Some(last) if !starts => {
                    last.push_str(line);
                    last.push('\n');
                }
                _ => out.push(format!("{line}\n")),
            }
        }
        // A whole sample that parses stays whole.
        if parses(sample) {
            return vec![sample.to_string()];
        }
        out
    }

    /// `code` parses as it is, or inside the function, view or declaration
    /// an excerpt comes from.
    fn parses(code: &str) -> bool {
        [
            code.to_string(),
            format!("fn sample() async {{\n{code}}}\n"),
            format!("component Sample {{\n  view {{\n{code}  }}\n}}\n"),
            format!("app Sample {{\n{code}}}\n"),
        ]
        .iter()
        .any(|w| twila_syntax::parse(w).errors().is_empty())
    }

    #[test]
    fn llms_txt_lists_the_parts() {
        let text = reference();
        let idx = index(&text);
        assert!(idx.starts_with("# Twila\n\n> "));
        assert!(idx.contains("](llms-full.txt)"));
        assert!(idx.contains("- Standard library\n"));
    }
}
