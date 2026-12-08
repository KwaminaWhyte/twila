use std::path::{Path, PathBuf};

use crate::{SyntaxKind, parse};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn examples() -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir(repo().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect()
}

fn render_errors(text: &str) -> String {
    parse(text)
        .errors()
        .iter()
        .map(|d| twila_diagnostics::render(d, "test.twl", text, Default::default()))
        .collect()
}

#[test]
fn every_example_parses_without_errors() {
    let examples = examples();
    assert!(examples.len() >= 4);
    for (name, text) in examples {
        let errors = render_errors(&text);
        assert!(errors.is_empty(), "{name} has errors:\n{errors}");
    }
}

#[test]
fn trees_are_lossless() {
    for (name, text) in examples() {
        assert_eq!(parse(&text).syntax().to_string(), text, "{name}");
    }
}

#[test]
fn examples_have_no_error_nodes() {
    for (name, text) in examples() {
        let tree = parse(&text).syntax();
        let bad: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::ERROR)
            .map(|n| n.text().to_string())
            .collect();
        assert!(bad.is_empty(), "{name} has ERROR nodes: {bad:?}");
    }
}

#[test]
fn the_tour_parses_without_errors() {
    let text =
        std::fs::read_to_string(repo().join("crates/twila-syntax/test_data/tour.twl")).unwrap();
    let errors = render_errors(&text);
    assert!(errors.is_empty(), "tour.twl has errors:\n{errors}");
    let parse = parse(&text);
    assert_eq!(parse.syntax().to_string(), text);
    let bad: Vec<_> = parse
        .syntax()
        .descendants()
        .filter(|n| n.kind() == SyntaxKind::ERROR)
        .map(|n| n.text().to_string())
        .collect();
    assert!(bad.is_empty(), "ERROR nodes: {bad:?}");
}

/// The first expression of `let x = <expr>` with operators parenthesized.
fn shape(expr: &str) -> String {
    use crate::SyntaxNode;
    fn go(n: &SyntaxNode) -> String {
        let kids: Vec<SyntaxNode> = n.children().collect();
        match n.kind() {
            SyntaxKind::BIN_EXPR | SyntaxKind::RANGE_EXPR => {
                let op = n
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia() && t.kind() != SyntaxKind::NEWLINE)
                    .map(|t| t.text().to_string())
                    .unwrap_or_default();
                format!("({} {op} {})", go(&kids[0]), go(&kids[1]))
            }
            SyntaxKind::PREFIX_EXPR => {
                let op = n.first_token().unwrap().text().to_string();
                format!("({op} {})", go(&kids[0]))
            }
            SyntaxKind::CATCH_EXPR => format!("({} catch)", go(&kids[0])),
            _ => n.text().to_string().trim().to_string(),
        }
    }
    let p = parse(&format!("let x = {expr}\n"));
    assert!(p.errors().is_empty(), "{expr}: {:?}", p.errors());
    let let_decl = p.syntax().first_child().unwrap();
    go(&let_decl.children().last().unwrap())
}

#[test]
fn precedence_follows_grammar_8_1() {
    assert_eq!(shape("a + b * c"), "(a + (b * c))");
    assert_eq!(shape("a - b - c"), "((a - b) - c)");
    assert_eq!(
        shape("i % 2 == 0 && i != 4 || i >= 9"),
        "((((i % 2) == 0) && (i != 4)) || (i >= 9))"
    );
    assert_eq!(shape("a ?? b ?? c"), "(a ?? (b ?? c))");
    assert_eq!(shape("a ?? b == c"), "((a ?? b) == c)");
    assert_eq!(shape("1..n + 1"), "(1 .. (n + 1))");
    assert_eq!(shape("0..<count"), "(0 ..< count)");
    assert_eq!(shape("-a * b"), "((- a) * b)");
    assert_eq!(shape("!draft.trim().isEmpty"), "(! draft.trim().isEmpty)");
    assert_eq!(shape("try a() + try b()"), "((try a()) + (try b()))");
    assert_eq!(shape("await f() catch { 0 }"), "((await f()) catch)");
    assert_eq!(shape("a ?? f() catch e { 0 }"), "((a ?? f()) catch)");
}

#[test]
fn d2_less_than_versus_type_arguments() {
    assert_eq!(shape("a < b"), "(a < b)");
    assert_eq!(shape("res.json<Receipt>()"), "res.json<Receipt>()");
    assert_eq!(shape("a < b && c > d"), "((a < b) && (c > d))");
}

#[test]
fn chained_comparisons_are_an_error() {
    let p = parse("let x = a < b < c\n");
    assert_eq!(p.errors().len(), 1);
    assert_eq!(p.errors()[0].message, "comparisons can't be chained");
}

#[test]
fn d6_points_and_grouping() {
    let tree = parse("let p = (180, 560)\nlet g = (1)\n").debug_tree();
    assert!(tree.contains("POINT_LIT"));
    assert!(tree.contains("PAREN_EXPR"));
}

#[test]
fn newlines_inside_brackets_and_before_else_are_ignored() {
    let text = "fn f() {\n  let xs = [\n    1,\n    2,\n  ]\n  if a {\n    b()\n  }\n  else {\n    c(\n      d,\n    )\n  }\n}\n";
    let p = parse(text);
    assert!(p.errors().is_empty(), "{}", render_errors(text));
}

/// Deleting any one character from an example must never crash the parser
/// or lose text. A cheap stand-in until the cargo-fuzz targets exist.
#[test]
fn survives_every_single_character_deletion() {
    for (name, text) in examples() {
        for (i, ch) in text.char_indices() {
            let mut broken = text.clone();
            broken.replace_range(i..i + ch.len_utf8(), "");
            let p = parse(&broken);
            assert_eq!(p.syntax().to_string(), broken, "{name} without byte {i}");
        }
    }
}

/// Truncating an example anywhere must never crash either.
#[test]
fn survives_every_truncation() {
    for (name, text) in examples() {
        for (i, _) in text.char_indices() {
            let cut = &text[..i];
            assert_eq!(parse(cut).syntax().to_string(), cut, "{name} cut at {i}");
        }
    }
}

/// Found by the fuzzer: deep nesting used up the parser's stuck-guard
/// while unwinding, and must not overflow the stack either.
#[test]
fn deep_nesting_parses() {
    for open in ["{", "(", "[", "if x {", "f(", "-"] {
        for n in [150, 2000] {
            let text = format!(
                "screen Home {{\n  on tick(dt{} {}\n}}\n",
                open.repeat(n),
                "}".repeat(3)
            );
            crate::parse(&text);
        }
    }
}

/// Inputs the fuzzer once crashed on (`test_data/fuzz/`): parsing and
/// formatting them must not panic.
#[test]
fn fuzz_finds_stay_fixed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("test_data/fuzz");
    for e in std::fs::read_dir(dir).unwrap() {
        let bytes = std::fs::read(e.unwrap().path()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        crate::parse(&text);
        crate::fmt::format(&text);
    }
}
