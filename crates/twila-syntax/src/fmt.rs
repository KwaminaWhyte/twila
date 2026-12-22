//! `twila fmt`: one layout, no options (ADR-012).
//!
//! The formatter keeps every line break where you put it (newlines are part
//! of the grammar) and normalizes the rest:
//! - indentation: two spaces per open bracket, plus one level for a line
//!   that continues an expression (`.map { ... }` on its own line, or the
//!   right side of `+` after a line break)
//! - spaces inside a line: `a + b`, `f(x, y)`, `name: Type`, `List<Int>`,
//!   `0..10`, `{ go Home }`
//! - at most one blank line in a row, none at the start or end of a block
//! - trailing comments keep their spacing, so aligned comments stay aligned
//!
//! Strings, including their `{interpolations}`, are left exactly as written.
//! Code with syntax errors isn't formatted: [`format`] gives `None`.

use crate::{SyntaxKind, SyntaxKind::*, SyntaxNode, lex, parse};

/// The formatted text, or `None` if `text` has syntax errors.
pub fn format(text: &str) -> Option<String> {
    let parse = parse(text);
    if !parse.errors().is_empty() {
        return None;
    }
    let mut pieces = Vec::new();
    collect(&parse.syntax(), &mut pieces);
    let lines = split_lines(pieces);
    Some(layout(&lines))
}

/// Do `a` and `b` have the same tokens, ignoring spaces and blank lines?
/// `twila fmt` must never change more than that.
pub fn same_tokens(a: &str, b: &str) -> bool {
    tokens(a) == tokens(b)
}

fn tokens(text: &str) -> Vec<(SyntaxKind, &str)> {
    let mut out: Vec<(SyntaxKind, &str)> = Vec::new();
    let mut offset = 0usize;
    for t in lex(text).tokens {
        let s = &text[offset..offset + t.len as usize];
        offset += t.len as usize;
        match t.kind {
            WHITESPACE => {}
            NEWLINE => {
                if out.last().is_some_and(|(k, _)| *k != NEWLINE) {
                    out.push((NEWLINE, "\n"));
                }
            }
            _ => out.push((t.kind, s.trim_end())),
        }
    }
    while out.last().is_some_and(|(k, _)| *k == NEWLINE) {
        out.pop();
    }
    out
}

// ------------------------------------------------------------------ pieces

struct Piece {
    kind: SyntaxKind,
    text: String,
    /// The kind of node the token sits in.
    parent: SyntaxKind,
    /// For a NEWLINE: the next line continues an expression.
    continues: bool,
}

/// Every token in order, with each string as one piece.
fn collect(node: &SyntaxNode, out: &mut Vec<Piece>) {
    for child in node.children_with_tokens() {
        match child {
            rowan::NodeOrToken::Node(n) if n.kind() == STRING => out.push(Piece {
                kind: STRING,
                text: n.text().to_string(),
                parent: node.kind(),
                continues: false,
            }),
            rowan::NodeOrToken::Node(n) => collect(&n, out),
            rowan::NodeOrToken::Token(t) => {
                // A line break inside an expression node (not between the
                // items of a block, a list or arguments) continues it.
                let continues = t.kind() == NEWLINE
                    && node.kind() != SOURCE_FILE
                    && !node.children_with_tokens().any(|c| {
                        matches!(
                            c.kind(),
                            L_BRACE | L_PAREN | L_BRACK | R_BRACE | R_PAREN | R_BRACK
                        )
                    });
                out.push(Piece {
                    kind: t.kind(),
                    text: t.text().to_string(),
                    parent: node.kind(),
                    continues,
                });
            }
        }
    }
}

struct Line {
    /// Tokens with the whitespace written before each.
    tokens: Vec<(Piece, String)>,
    /// This line continues an expression from the line before.
    continues: bool,
}

fn split_lines(pieces: Vec<Piece>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut current = Line {
        tokens: Vec::new(),
        continues: false,
    };
    let mut space = String::new();
    for p in pieces {
        match p.kind {
            WHITESPACE => space.push_str(&p.text),
            NEWLINE => {
                let next = Line {
                    tokens: Vec::new(),
                    continues: p.continues,
                };
                lines.push(std::mem::replace(&mut current, next));
                space.clear();
            }
            _ => current.tokens.push((p, std::mem::take(&mut space))),
        }
    }
    lines.push(current);
    lines
}

// ------------------------------------------------------------------ layout

fn is_open(k: SyntaxKind) -> bool {
    matches!(k, L_BRACE | L_PAREN | L_BRACK)
}

fn is_close(k: SyntaxKind) -> bool {
    matches!(k, R_BRACE | R_PAREN | R_BRACK)
}

fn layout(lines: &[Line]) -> String {
    // The indentation of the line each open bracket is on.
    let mut open: Vec<usize> = Vec::new();
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut blank_before = false;
    for line in lines {
        if line.tokens.is_empty() {
            blank_before = true;
            continue;
        }
        let first = line.tokens[0].0.kind;
        let indent = if is_close(first) {
            open.last().copied().unwrap_or(0)
        } else {
            open.last().map_or(0, |i| i + 1) + usize::from(line.continues)
        };
        // At most one blank line, and none just inside a bracket.
        let after_open = out
            .last()
            .is_some_and(|(_, l): &(usize, String)| l.ends_with(['{', '(', '[']));
        if blank_before && !out.is_empty() && !after_open && !is_close(first) {
            out.push((0, String::new()));
        }
        blank_before = false;

        let mut text = String::new();
        let mut prev: Option<&Piece> = None;
        for (p, space) in &line.tokens {
            if let Some(q) = prev {
                text.push_str(spacing(q, p, space));
            }
            text.push_str(&p.text);
            prev = Some(p);
            if is_open(p.kind) {
                open.push(indent);
            } else if is_close(p.kind) {
                open.pop();
            }
        }
        out.push((indent, text.trim_end().to_string()));
    }
    let mut s = String::new();
    for (indent, text) in out {
        if !text.is_empty() {
            s.push_str(&"  ".repeat(indent));
            s.push_str(&text);
        }
        s.push('\n');
    }
    s
}

fn is_generic(p: &Piece) -> bool {
    matches!(p.parent, GENERIC_ARGS | GENERIC_PARAMS)
}

fn is_binary_op(p: &Piece) -> bool {
    match p.kind {
        PLUS | STAR | SLASH | PERCENT | EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ | EQ2
        | BANG_EQ | LT_EQ | GT_EQ | AMP2 | PIPE2 | QUESTION2 | THIN_ARROW | FAT_ARROW => true,
        MINUS | BANG => p.parent != PREFIX_EXPR,
        LT | GT => !is_generic(p),
        _ => false,
    }
}

/// What goes between two tokens on the same line. `written` is what was
/// there before.
fn spacing<'a>(prev: &Piece, cur: &Piece, written: &'a str) -> &'a str {
    const NONE: &str = "";
    const ONE: &str = " ";
    let keep = if written.is_empty() { NONE } else { ONE };
    let (p, c) = (prev.kind, cur.kind);

    if matches!(c, COMMENT | DOC_COMMENT) {
        return if written.is_empty() { ONE } else { written };
    }
    if matches!(
        p,
        L_PAREN | L_BRACK | DOLLAR | DOT | QUESTION_DOT | DOT2 | DOT2_LT
    ) {
        return NONE;
    }
    if matches!(p, MINUS | BANG) && prev.parent == PREFIX_EXPR {
        return NONE;
    }
    if matches!(
        c,
        R_PAREN | R_BRACK | COMMA | COLON | QUESTION | QUESTION_DOT | DOT2 | DOT2_LT
    ) {
        return NONE;
    }
    if c == DOT && cur.parent == IMPLICIT_MEMBER && p == IDENT {
        // `go Pay() as .sheet`.
        return ONE;
    }
    if c == DOT {
        // `user.name` and `$todo.done`, but `= .idle` and `(.price)`.
        let after_value = matches!(
            p,
            IDENT
                | R_PAREN
                | R_BRACK
                | R_BRACE
                | STRING
                | INT
                | FLOAT
                | SELF_KW
                | IT_KW
                | APP_KW
                | QUESTION
        ) || p == GT && is_generic(prev);
        return if after_value { NONE } else { ONE };
    }
    if matches!(c, LT | GT) && is_generic(cur) || p == LT && is_generic(prev) {
        return NONE;
    }
    if c == L_PAREN {
        let call = matches!(
            p,
            IDENT | R_PAREN | R_BRACK | FAIL_KW | FN_KW | SELF_KW | IT_KW
        ) || p == GT && is_generic(prev)
            // `page.type(...)`: a keyword after a dot is a name.
            || p.is_keyword() && matches!(prev.parent, FIELD_EXPR | NAME_REF);
        return if call { NONE } else { ONE };
    }
    if c == L_BRACK && matches!(p, IDENT | R_PAREN | R_BRACK | SELF_KW | IT_KW) {
        return NONE;
    }
    // An empty block is `{}`.
    if p == L_BRACE && c == R_BRACE {
        return NONE;
    }
    if matches!(p, COMMA | COLON | L_BRACE) || matches!(c, L_BRACE | R_BRACE | L_BRACK) {
        return ONE;
    }
    if is_binary_op(prev) || is_binary_op(cur) {
        return ONE;
    }
    if p.is_keyword() || c.is_keyword() {
        return ONE;
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn corpus() -> Vec<(PathBuf, String)> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        for dir in [
            "examples",
            "tests/diagnostics",
            "crates/twila-syntax/test_data",
        ] {
            for e in std::fs::read_dir(root.join(dir)).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|e| e == "twl") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    files.push((p, text));
                }
            }
        }
        files.push((
            root.join("crates/twila-types/std/core.twl"),
            std::fs::read_to_string(root.join("crates/twila-types/std/core.twl")).unwrap(),
        ));
        files
    }

    /// Wrong indentation, and one space between every two tokens outside strings.
    fn scramble(text: &str) -> String {
        let mut out = String::new();
        let mut offset = 0usize;
        let mut in_string = 0usize;
        let mut line_start = true;
        let all = lex(text).tokens;
        for (i, t) in all.iter().enumerate() {
            let s = &text[offset..offset + t.len as usize];
            offset += t.len as usize;
            let outside = in_string == 0;
            match t.kind {
                STRING_START => in_string += 1,
                STRING_END => in_string -= 1,
                _ => {}
            }
            if t.kind == WHITESPACE && line_start {
                // Wrong but nonzero: column 0 means a new declaration to the
                // parser's missing-`}` recovery.
                out.push_str(&" ".repeat(s.len() * 3 % 7 + 1));
                continue;
            }
            // Space before a trailing comment is kept, to keep alignment.
            let before_comment = all.get(i + 1).is_some_and(|n| n.kind == COMMENT);
            if t.kind == WHITESPACE && outside && !before_comment {
                continue;
            }
            if t.kind == WHITESPACE && before_comment {
                out.push_str(s);
                continue;
            }
            if t.kind == NEWLINE {
                out.push_str(s);
                line_start = true;
                continue;
            }
            if !line_start && outside && t.kind != COMMENT {
                out.push(' ');
            }
            out.push_str(s);
            line_start = false;
        }
        out
    }

    #[test]
    fn the_corpus_is_formatted() {
        for (path, text) in corpus() {
            if let Some(out) = format(&text) {
                assert_eq!(out, text, "{} isn't formatted", path.display());
            }
        }
    }

    #[test]
    fn formatting_undoes_any_spacing_and_indentation() {
        for (path, text) in corpus() {
            if format(&text).is_none() {
                continue;
            }
            let messy = scramble(&text);
            let out = format(&messy).unwrap_or_else(|| {
                let errors: Vec<String> = parse(&messy)
                    .errors()
                    .iter()
                    .map(|d| {
                        format!(
                            "{} at {}: {}",
                            d.code,
                            d.span.start,
                            &messy[d.span.start as usize..]
                        )
                    })
                    .map(|s| s.lines().next().unwrap_or("").to_string())
                    .collect();
                panic!(
                    "{}: scrambled version doesn't parse: {errors:#?}",
                    path.display()
                )
            });
            assert_eq!(out, text, "{}", path.display());
        }
    }

    #[test]
    fn idempotent_and_keeps_tokens() {
        let cases = [
            "fn f( a:Int ,b : Int)->Int{\n\n\n  a+b\n\n}\n",
            "let x = [ 1,2 ]   // a list\n",
            "screen S {\n    view {\n        Text( \"a {b}\" , style:.title )\n    }\n}\n",
            "fn f(xs: List<Int>) -> Int {\n  xs\n  .filter { it > 1 }\n  .count\n}\n",
            "fn f() -> Int {\n  1 +\n  2\n}\n",
            "screen A {\n  fn f() {\n    go B() as .sheet\n  }\n}\n",
            "screen P(x: Int) returns String {\n  fn f() {\n    back with \"a\"\n  }\n}\n",
            "screen A {\n  fn f() async {\n    let p = await go P(x: 1) as .sheet\n  }\n}\n",
        ];
        for text in cases {
            let once = format(text).unwrap();
            assert_eq!(format(&once).unwrap(), once, "not idempotent:\n{once}");
            assert!(same_tokens(text, &once), "changed tokens:\n{once}");
        }
        assert_eq!(
            format("fn f( a:Int ,b : Int)->Int{\n\n\n  a+b\n\n}\n").unwrap(),
            "fn f(a: Int, b: Int) -> Int {\n  a + b\n}\n"
        );
        assert_eq!(
            format("fn f(xs: List<Int>) -> Int {\n  xs\n  .filter { it > 1 }\n  .count\n}\n")
                .unwrap(),
            "fn f(xs: List<Int>) -> Int {\n  xs\n    .filter { it > 1 }\n    .count\n}\n"
        );
    }

    #[test]
    fn broken_code_is_not_formatted() {
        assert!(format("fn f( {\n").is_none());
    }
}
