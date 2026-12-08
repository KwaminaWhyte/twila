//! Lexer and error-recovering parser producing a lossless concrete syntax tree.
//!
//! ```
//! let parse = twila_syntax::parse("app Counter {\n  state count = 0\n}\n");
//! assert!(parse.errors().is_empty());
//! assert_eq!(parse.syntax().to_string(), "app Counter {\n  state count = 0\n}\n");
//! ```

mod grammar;
mod kind;
mod lexer;
mod newlines;
mod parser;

use rowan::{GreenNode, GreenNodeBuilder};
use twila_diagnostics::{Diagnostic, Span};

pub mod fmt;
pub use kind::{SyntaxKind, TwilaLang};
pub use lexer::{Lexed, Token, lex};

pub type SyntaxNode = rowan::SyntaxNode<TwilaLang>;
pub type SyntaxToken = rowan::SyntaxToken<TwilaLang>;
pub type SyntaxElement = rowan::SyntaxElement<TwilaLang>;

/// The result of parsing one file: always a tree, plus any errors.
#[derive(Clone, PartialEq, Eq)]
pub struct Parse {
    green: GreenNode,
    errors: Vec<Diagnostic>,
}

impl Parse {
    pub fn syntax(&self) -> SyntaxNode {
        SyntaxNode::new_root(self.green.clone())
    }

    /// Lexer and parser errors, in source order.
    pub fn errors(&self) -> &[Diagnostic] {
        &self.errors
    }

    /// The tree as indented text, for tests and debugging.
    pub fn debug_tree(&self) -> String {
        let mut out = String::new();
        for event in self.syntax().preorder_with_tokens() {
            match event {
                rowan::WalkEvent::Enter(element) => {
                    let depth =
                        element.ancestors().count() - usize::from(element.as_node().is_some());
                    let indent = "  ".repeat(depth);
                    match element {
                        rowan::NodeOrToken::Node(n) => {
                            out.push_str(&format!("{indent}{:?}\n", n.kind()));
                        }
                        rowan::NodeOrToken::Token(t) => {
                            if !matches!(t.kind(), SyntaxKind::WHITESPACE) {
                                out.push_str(&format!("{indent}{:?} {:?}\n", t.kind(), t.text()));
                            }
                        }
                    }
                }
                rowan::WalkEvent::Leave(_) => {}
            }
        }
        out
    }
}

pub fn parse(text: &str) -> Parse {
    let lexed = lex(text);
    let significant = newlines::significant(&lexed.tokens, &lexed.resets);

    // The tokens the parser sees, and where each sits among all tokens.
    let mut kinds = Vec::new();
    let mut spans = Vec::new();
    let mut raw_index = Vec::new();
    let mut offset = 0u32;
    for (i, tok) in lexed.tokens.iter().enumerate() {
        let span = Span::new(offset, offset + tok.len);
        offset += tok.len;
        let seen = if tok.kind == SyntaxKind::NEWLINE {
            significant[i]
        } else {
            !tok.kind.is_trivia()
        };
        if seen {
            kinds.push(tok.kind);
            spans.push(span);
            raw_index.push(i);
        }
    }

    let mut p = parser::Parser::new(text, kinds, spans, &lexed.errors);
    grammar::source_file(&mut p);
    let events = std::mem::take(&mut p.events);
    let mut errors = lexed.errors;
    errors.append(&mut p.errors);
    errors.sort_by_key(|d| (d.span.start, d.span.end));

    let green = build(text, &lexed.tokens, &raw_index, events);
    Parse { green, errors }
}

fn build(
    text: &str,
    tokens: &[Token],
    raw_index: &[usize],
    mut events: Vec<parser::Event>,
) -> GreenNode {
    use parser::Event;

    let mut builder = GreenNodeBuilder::new();
    // Byte offset of every raw token.
    let mut offsets = Vec::with_capacity(tokens.len() + 1);
    let mut off = 0usize;
    for t in tokens {
        offsets.push(off);
        off += t.len as usize;
    }
    offsets.push(off);

    let mut raw = 0usize; // next raw token to add
    let mut next_sig = 0usize; // next parser token
    let mut depth = 0usize;

    let add_raw = |builder: &mut GreenNodeBuilder, raw: &mut usize, upto: usize| {
        while *raw < upto {
            let t = tokens[*raw];
            builder.token(t.kind.into(), &text[offsets[*raw]..offsets[*raw + 1]]);
            *raw += 1;
        }
    };

    for i in 0..events.len() {
        match std::mem::replace(&mut events[i], Event::Tombstone) {
            Event::Start {
                kind,
                forward_parent,
            } => {
                let mut kinds = vec![kind];
                let mut idx = i;
                let mut fp = forward_parent;
                while let Some(distance) = fp {
                    idx += distance as usize;
                    fp = match std::mem::replace(&mut events[idx], Event::Tombstone) {
                        Event::Start {
                            kind,
                            forward_parent,
                        } => {
                            kinds.push(kind);
                            forward_parent
                        }
                        _ => unreachable!("forward parent must be a Start event"),
                    };
                }
                for kind in kinds.into_iter().rev() {
                    if depth > 0 {
                        // Leading trivia belongs to the enclosing node.
                        let upto = raw_index.get(next_sig).copied().unwrap_or(tokens.len());
                        add_raw(&mut builder, &mut raw, upto);
                    }
                    builder.start_node(kind.into());
                    depth += 1;
                }
            }
            Event::Finish => {
                if depth == 1 {
                    add_raw(&mut builder, &mut raw, tokens.len());
                }
                builder.finish_node();
                depth -= 1;
            }
            Event::Token => {
                let at = raw_index[next_sig];
                add_raw(&mut builder, &mut raw, at + 1);
                next_sig += 1;
            }
            Event::Tombstone => {}
        }
    }
    builder.finish()
}

#[cfg(test)]
mod tests;
