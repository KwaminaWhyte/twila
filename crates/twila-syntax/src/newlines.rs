//! Decides which line breaks end a statement (docs/spec/grammar.md §3).
//! The rest are treated like spaces.

use crate::SyntaxKind::{self, *};
use crate::lexer::Token;

/// For each token, whether it is a line break that ends a statement.
pub fn significant(tokens: &[Token], resets: &[usize]) -> Vec<bool> {
    let mut out = vec![false; tokens.len()];
    // Open brackets, with the line each was opened on.
    let mut stack: Vec<(SyntaxKind, usize)> = Vec::new();
    let mut line = 0usize;
    let mut prev: Option<SyntaxKind> = None;
    let mut after_break = false;
    let mut reset_iter = resets.iter().peekable();

    for (i, tok) in tokens.iter().enumerate() {
        let kind = tok.kind;
        if kind.is_trivia() {
            continue;
        }
        if kind == NEWLINE {
            while reset_iter.peek().is_some_and(|&&r| r < i) {
                reset_iter.next();
            }
            if reset_iter.peek() == Some(&&i) {
                // A string was left open on this line: brackets opened on
                // it would otherwise swallow the following lines.
                while stack.last().is_some_and(|&(k, l)| {
                    l == line && matches!(k, L_PAREN | L_BRACK | INTERP_START)
                }) {
                    stack.pop();
                }
            }
            let inside_parens = stack
                .last()
                .is_some_and(|&(k, _)| matches!(k, L_PAREN | L_BRACK | INTERP_START));
            let next = tokens[i + 1..]
                .iter()
                .map(|t| t.kind)
                .find(|k| !k.is_trivia() && *k != NEWLINE);
            let sig = !after_break
                && !inside_parens
                && prev.is_some_and(|p| !continues(p))
                && !next
                    .is_some_and(|n| matches!(n, ELSE_KW | CATCH_KW | R_BRACE | R_PAREN | R_BRACK));
            out[i] = sig;
            if sig {
                after_break = true;
            }
            line += 1;
            continue;
        }
        match kind {
            L_PAREN | L_BRACK | L_BRACE | INTERP_START => stack.push((kind, line)),
            R_PAREN | R_BRACK | R_BRACE | INTERP_END => {
                let opener = match kind {
                    R_PAREN => L_PAREN,
                    R_BRACK => L_BRACK,
                    R_BRACE => L_BRACE,
                    _ => INTERP_START,
                };
                if let Some(pos) = stack.iter().rposition(|&(k, _)| k == opener) {
                    stack.truncate(pos);
                }
            }
            _ => {}
        }
        // Text inside a string never counts as the end of a line.
        if kind != STRING_TEXT {
            prev = Some(kind);
        }
        after_break = false;
    }
    out
}

/// Tokens after which a line break doesn't end the statement. `<` and `>`
/// are left out because `>` also closes generic arguments (`items: List<Id>`).
fn continues(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        PLUS | MINUS
            | STAR
            | SLASH
            | PERCENT
            | EQ2
            | BANG_EQ
            | LT_EQ
            | GT_EQ
            | AMP2
            | PIPE2
            | QUESTION2
            | DOT2
            | DOT2_LT
            | EQ
            | PLUS_EQ
            | MINUS_EQ
            | STAR_EQ
            | SLASH_EQ
            | COMMA
            | DOT
            | QUESTION_DOT
            | L_PAREN
            | L_BRACK
            | L_BRACE
            | INTERP_START
            | THIN_ARROW
            | FAT_ARROW
            | COLON
            | IN_KW
            | BANG
            | TRY_KW
            | AWAIT_KW
            | CATCH_KW
    )
}
