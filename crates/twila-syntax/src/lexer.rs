//! Turns source text into tokens. Lossless: the tokens' text, joined, is the
//! source. Code is lexed by `logos`; strings are scanned by hand because they
//! switch back to code for `{interpolation}`.

use logos::Logos;
use twila_diagnostics::{Diagnostic, Fix, Span};

use crate::SyntaxKind::{self, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: SyntaxKind,
    pub len: u32,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub errors: Vec<Diagnostic>,
    /// Indices of NEWLINE tokens that end a line where a string or
    /// interpolation was left open. Brackets opened on that line are
    /// treated as closed there, so one missing quote gives one error.
    pub resets: Vec<usize>,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Raw {
    #[regex(r"[ \t]+")]
    Whitespace,
    #[regex(r"\r?\n")]
    Newline,
    #[regex(r"//[^\r\n]*", allow_greedy = true)]
    Comment,
    #[regex(r"///[^\r\n]*", priority = 10, allow_greedy = true)]
    DocComment,
    #[regex(r"[\p{XID_Start}_][\p{XID_Continue}]*")]
    Word,
    #[regex(r"[0-9][0-9_]*")]
    Int,
    #[regex(r"[0-9][0-9_]*\.[0-9][0-9_]*")]
    Float,
    #[regex(r"#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]([0-9A-Fa-f][0-9A-Fa-f])?")]
    Color,
    #[token("\"")]
    Quote,
    #[token("\"\"\"")]
    TripleQuote,
    #[token(";")]
    Semicolon,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("!")]
    Bang,
    #[token("?")]
    Question,
    #[token("??")]
    Question2,
    #[token("?.")]
    QuestionDot,
    #[token(".")]
    Dot,
    #[token("..")]
    Dot2,
    #[token("..<")]
    Dot2Lt,
    #[token("=")]
    Eq,
    #[token("+=")]
    PlusEq,
    #[token("-=")]
    MinusEq,
    #[token("*=")]
    StarEq,
    #[token("/=")]
    SlashEq,
    #[token("==")]
    Eq2,
    #[token("!=")]
    BangEq,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("<=")]
    LtEq,
    #[token(">=")]
    GtEq,
    #[token("&&")]
    Amp2,
    #[token("||")]
    Pipe2,
    #[token("->")]
    ThinArrow,
    #[token("=>")]
    FatArrow,
    #[token(",")]
    Comma,
    #[token(":")]
    Colon,
    #[token("$")]
    Dollar,
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("[")]
    LBrack,
    #[token("]")]
    RBrack,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
}

fn kind_of(raw: Raw, text: &str) -> SyntaxKind {
    match raw {
        Raw::Whitespace => WHITESPACE,
        Raw::Newline => NEWLINE,
        Raw::Comment => COMMENT,
        Raw::DocComment => DOC_COMMENT,
        Raw::Word if text == "_" => UNDERSCORE,
        Raw::Word => SyntaxKind::from_keyword(text).unwrap_or(IDENT),
        Raw::Int => INT,
        Raw::Float => FLOAT,
        Raw::Color => COLOR,
        Raw::Quote | Raw::TripleQuote => STRING_START,
        Raw::Semicolon => SEMICOLON,
        Raw::Plus => PLUS,
        Raw::Minus => MINUS,
        Raw::Star => STAR,
        Raw::Slash => SLASH,
        Raw::Percent => PERCENT,
        Raw::Bang => BANG,
        Raw::Question => QUESTION,
        Raw::Question2 => QUESTION2,
        Raw::QuestionDot => QUESTION_DOT,
        Raw::Dot => DOT,
        Raw::Dot2 => DOT2,
        Raw::Dot2Lt => DOT2_LT,
        Raw::Eq => EQ,
        Raw::PlusEq => PLUS_EQ,
        Raw::MinusEq => MINUS_EQ,
        Raw::StarEq => STAR_EQ,
        Raw::SlashEq => SLASH_EQ,
        Raw::Eq2 => EQ2,
        Raw::BangEq => BANG_EQ,
        Raw::Lt => LT,
        Raw::Gt => GT,
        Raw::LtEq => LT_EQ,
        Raw::GtEq => GT_EQ,
        Raw::Amp2 => AMP2,
        Raw::Pipe2 => PIPE2,
        Raw::ThinArrow => THIN_ARROW,
        Raw::FatArrow => FAT_ARROW,
        Raw::Comma => COMMA,
        Raw::Colon => COLON,
        Raw::Dollar => DOLLAR,
        Raw::LParen => L_PAREN,
        Raw::RParen => R_PAREN,
        Raw::LBrack => L_BRACK,
        Raw::RBrack => R_BRACK,
        Raw::LBrace => L_BRACE,
        Raw::RBrace => R_BRACE,
    }
}

/// Why code lexing stopped.
enum Stop {
    Eof,
    /// The `}` that closes an interpolation (already pushed).
    InterpEnd,
    /// A line break inside a one-line string's interpolation (not pushed).
    LineEnd,
    /// A `"` inside an interpolation with no partner on the line: the
    /// interpolation is missing its `}` and this quote ends the string.
    OuterQuote,
}

struct Lexer<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    errors: Vec<Diagnostic>,
    resets: Vec<usize>,
}

/// `int i = 0; i < n; i++` as `i in 0..<n`, when it's that plain.
fn c_for_range(head: &str) -> Option<String> {
    let parts: Vec<&str> = head.split(';').map(str::trim).collect();
    let [init, test, step] = parts[..] else {
        return None;
    };
    let init = ["var ", "let ", "int ", "const ", "auto ", "val "]
        .iter()
        .find_map(|k| init.strip_prefix(k))
        .unwrap_or(init);
    let (name, from) = init.split_once('=')?;
    let (name, from) = (name.trim(), from.trim());
    let name = name.split_once(':').map_or(name, |(n, _)| n.trim());
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let to = test.strip_prefix(name)?.trim_start();
    let (op, to) = match to.strip_prefix("<=") {
        Some(t) => ("..", t.trim()),
        None => ("..<", to.strip_prefix('<')?.trim()),
    };
    let steps = [
        format!("{name}++"),
        format!("++{name}"),
        format!("{name} += 1"),
        format!("{name}+=1"),
    ];
    if !steps.iter().any(|s| s == step) || from.is_empty() || to.is_empty() {
        return None;
    }
    Some(format!("{name} in {from}{op}{to}"))
}

pub fn lex(src: &str) -> Lexed {
    let mut l = Lexer {
        src,
        tokens: Vec::new(),
        errors: Vec::new(),
        resets: Vec::new(),
    };
    l.code(0, false, false);
    Lexed {
        tokens: l.tokens,
        errors: l.errors,
        resets: l.resets,
    }
}

impl<'a> Lexer<'a> {
    fn push(&mut self, kind: SyntaxKind, len: usize) {
        if len > 0 {
            self.tokens.push(Token {
                kind,
                len: len as u32,
            });
        }
    }

    /// The fix for a `;` at `start..end`: remove it at the end of a line;
    /// between two statements, start the second on a line of its own, as
    /// two on one line is an error too (E0127).
    fn semicolon_fix(&self, start: usize, end: usize) -> Fix {
        let rest = &self.src[end..self.line_end(end)];
        let next = rest.trim_start();
        if next.is_empty()
            || next.starts_with("//")
            || next.starts_with('}')
            || next.starts_with(';')
        {
            return Fix::remove("remove the `;`", Span::new(start as u32, end as u32));
        }
        let line = self.src[..start].rfind('\n').map_or(0, |i| i + 1);
        let indent: String = self.src[line..start]
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        Fix {
            title: "put the next statement on its own line".into(),
            confidence: twila_diagnostics::Confidence::High,
            edits: vec![twila_diagnostics::Edit {
                span: Span::new(start as u32, (end + rest.len() - next.len()) as u32),
                insert: format!("\n{indent}"),
            }],
        }
    }

    /// E0134, once per line: a `;` in `for (int i = 0; i < n; i++)`.
    /// Twila loops over a range: `for i in 0..<n`. True when the `;` is in
    /// one, so it isn't reported on its own.
    fn c_style_for(&mut self, at: usize) -> bool {
        let line_start = self.src[..at].rfind('\n').map_or(0, |i| i + 1);
        let line = &self.src[line_start..self.line_end(at)];
        let indent = line.len() - line.trim_start().len();
        let Some(rest) = line.trim_start().strip_prefix("for") else {
            return false;
        };
        let Some(inner) = rest.trim_start().strip_prefix('(') else {
            return false;
        };
        let for_start = (line_start + indent) as u32;
        if self
            .errors
            .last()
            .is_some_and(|d| d.code == "E0134" && d.span.start == for_start)
        {
            return true;
        }
        let mut depth = 0usize;
        let close = inner.char_indices().find_map(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return Some(i),
                ')' => depth -= 1,
                _ => {}
            }
            None
        });
        let head = close.map_or(inner, |c| &inner[..c]);
        let mut d = Diagnostic::error(
            "E0134",
            "Twila's `for` goes over a range, not `(start; test; step)`",
            Span::new(for_start, for_start + 3),
        )
        .with_label("this is a C-style loop")
        .with_note("`0..<n` counts from 0 up to n - 1; `1..n` includes n");
        if let (Some(c), Some(range)) = (close, c_for_range(head)) {
            let paren_end = line_start + line.len() - inner.len() + c + 1;
            d = d.with_fix(Fix {
                title: "loop over a range".into(),
                confidence: twila_diagnostics::Confidence::High,
                edits: vec![twila_diagnostics::Edit {
                    span: Span::new(for_start, paren_end as u32),
                    insert: format!("for {range}"),
                }],
            });
        }
        self.errors.push(d);
        true
    }

    fn line_end(&self, from: usize) -> usize {
        let rest = &self.src[from..];
        let end = rest.find('\n').map_or(self.src.len(), |i| from + i);
        if end > from && self.src.as_bytes()[end - 1] == b'\r' {
            end - 1
        } else {
            end
        }
    }

    /// Lexes code from `pos`. In an interpolation, stops at its closing `}`.
    fn code(&mut self, mut pos: usize, interp: bool, one_line: bool) -> (usize, Stop) {
        let mut depth = 0usize;
        'restart: loop {
            let mut lx = Raw::lexer(&self.src[pos..]);
            while let Some(result) = lx.next() {
                let span = lx.span();
                let start = pos + span.start;
                let end = pos + span.end;
                let text = &self.src[start..end];
                match result {
                    Ok(Raw::Quote) | Ok(Raw::TripleQuote) => {
                        let triple = result == Ok(Raw::TripleQuote);
                        if interp && one_line && !triple && !self.has_quote_later(end) {
                            self.missing_interp_close(start);
                            return (start, Stop::OuterQuote);
                        }
                        pos = self.string(start, triple);
                        continue 'restart;
                    }
                    Ok(Raw::LBrace) => {
                        depth += 1;
                        self.push(L_BRACE, 1);
                    }
                    Ok(Raw::RBrace) if interp && depth == 0 => {
                        self.push(INTERP_END, 1);
                        return (end, Stop::InterpEnd);
                    }
                    Ok(Raw::RBrace) => {
                        depth = depth.saturating_sub(1);
                        self.push(R_BRACE, 1);
                    }
                    Ok(Raw::Newline) if interp && one_line => return (start, Stop::LineEnd),
                    Ok(Raw::Semicolon) => {
                        self.push(SEMICOLON, 1);
                        if self.c_style_for(start) {
                            continue;
                        }
                        let fix = self.semicolon_fix(start, end);
                        self.errors.push(
                            Diagnostic::error(
                                "E0123",
                                "Twila doesn't use semicolons",
                                Span::new(start as u32, end as u32),
                            )
                            .with_label("a line break ends a statement")
                            .with_fix(fix),
                        );
                    }
                    Ok(raw) => self.push(kind_of(raw, text), end - start),
                    Err(()) => {
                        let resume = self.unknown_char(start, end);
                        if resume != end {
                            pos = resume;
                            continue 'restart;
                        }
                    }
                }
            }
            return (self.src.len(), Stop::Eof);
        }
    }

    fn has_quote_later(&self, from: usize) -> bool {
        self.src[from..self.line_end(from)].contains('"')
    }

    /// Reports a character Twila doesn't use. Returns where lexing resumes.
    fn unknown_char(&mut self, start: usize, end: usize) -> usize {
        let ch = self.src[start..].chars().next().unwrap_or(' ');
        let span = Span::new(start as u32, end as u32);
        // 'text' or “text”: one error with a fix for the whole thing.
        let close = match ch {
            '\'' => Some('\''),
            '“' => Some('”'),
            '‘' => Some('’'),
            // A JavaScript template: `count ${n}` is "count {n}".
            '`' => Some('`'),
            _ => None,
        };
        if let Some(close) = close {
            let line_end = self.line_end(end);
            if let Some(i) = self.src[end..line_end].find(close) {
                let stop = end + i + close.len_utf8();
                let inner = self.src[end..end + i].replace("${", "{");
                self.push(ERROR_TOKEN, stop - start);
                self.errors.push(
                    Diagnostic::error(
                        "E0123",
                        "text goes in straight double quotes",
                        Span::new(start as u32, stop as u32),
                    )
                    .with_label(if ch == '`' {
                        "a backtick isn't a quote in Twila".to_string()
                    } else {
                        format!("`{ch}` isn't a quote in Twila")
                    })
                    .with_fix(Fix {
                        title: "use double quotes".into(),
                        confidence: twila_diagnostics::Confidence::High,
                        edits: vec![twila_diagnostics::Edit {
                            span: Span::new(start as u32, stop as u32),
                            insert: format!("\"{inner}\""),
                        }],
                    }),
                );
                return stop;
            }
        }
        // Join runs of unknown characters into one error.
        if let Some(last) = self.tokens.last_mut()
            && last.kind == ERROR_TOKEN
            && self
                .errors
                .last()
                .is_some_and(|d| d.span.end as usize == start)
        {
            last.len += (end - start) as u32;
            if let Some(d) = self.errors.last_mut() {
                d.span.end = end as u32;
            }
            return end;
        }
        self.push(ERROR_TOKEN, end - start);
        let mut d = Diagnostic::error("E0123", format!("Twila doesn't use `{ch}`"), span);
        match ch {
            '&' => {
                d = d
                    .with_label("did you mean `&&` (and)?")
                    .with_fix(Fix::insert("write `&&` for \"and\"", end as u32, "&").medium());
            }
            '|' => {
                d = d
                    .with_label("did you mean `||` (or)?")
                    .with_fix(Fix::insert("write `||` for \"or\"", end as u32, "|").medium());
            }
            _ => {
                d = d.with_label("this character has no meaning here");
            }
        }
        self.errors.push(d);
        end
    }

    /// Scans a string starting at its opening quote. Returns where code resumes.
    fn string(&mut self, start: usize, triple: bool) -> usize {
        let quote_len = if triple { 3 } else { 1 };
        self.push(STRING_START, quote_len);
        let bytes = self.src.as_bytes();
        let mut pos = start + quote_len;
        let mut text_start = pos;
        // Reported as JSON written in text: its braces are text from here.
        let mut braces_as_text = false;
        loop {
            let Some(ch) = self.src[pos..].chars().next() else {
                self.push(STRING_TEXT, pos - text_start);
                self.unterminated(start, triple);
                return pos;
            };
            match ch {
                '\n' | '\r' if !triple && (ch == '\n' || bytes.get(pos + 1) == Some(&b'\n')) => {
                    self.push(STRING_TEXT, pos - text_start);
                    self.unterminated(start, triple);
                    self.resets.push(self.tokens.len());
                    return pos;
                }
                '"' if !triple || self.src[pos..].starts_with("\"\"\"") => {
                    self.push(STRING_TEXT, pos - text_start);
                    self.push(STRING_END, quote_len);
                    return pos + quote_len;
                }
                '\\' => pos = self.escape(pos),
                '{' | '}' if braces_as_text => pos += 1,
                // `"{\"name\": 1}"`: JSON in text. Its braces need `\`.
                '{' if json_key(&self.src[pos + 1..], triple) => {
                    braces_as_text = true;
                    let end = self.text_end(pos, triple);
                    let mut edits = Vec::new();
                    let mut escaped = false;
                    for (i, c) in self.src[pos..end].char_indices() {
                        match c {
                            '\\' => escaped = !escaped,
                            '{' | '}' if !escaped => edits.push(twila_diagnostics::Edit {
                                span: Span::at((pos + i) as u32),
                                insert: "\\".into(),
                            }),
                            _ => escaped = false,
                        }
                    }
                    self.errors.push(
                        Diagnostic::error(
                            "E0122",
                            "a `{` in text starts a value, but this looks like JSON",
                            Span::new(pos as u32, pos as u32 + 1),
                        )
                        .with_label("a brace in text is written `\\{`")
                        .with_note("`{name}` puts a value in text; `\\{` and `\\}` are braces")
                        .with_fix(Fix {
                            title: "write the braces as `\\{` and `\\}`".into(),
                            confidence: twila_diagnostics::Confidence::High,
                            edits,
                        }),
                    );
                    pos += 1;
                }
                '{' => {
                    self.push(STRING_TEXT, pos - text_start);
                    self.push(INTERP_START, 1);
                    let (after, stop) = self.code(pos + 1, true, !triple);
                    match stop {
                        Stop::InterpEnd => pos = after,
                        Stop::OuterQuote => {
                            self.push(STRING_END, 1);
                            return after + 1;
                        }
                        Stop::LineEnd => {
                            self.missing_interp_close_at_line_end(pos, after);
                            self.resets.push(self.tokens.len());
                            return after;
                        }
                        Stop::Eof => {
                            self.missing_interp_close_at_line_end(pos, after);
                            return after;
                        }
                    }
                    text_start = pos;
                }
                '}' => {
                    let at = pos as u32;
                    self.errors.push(
                        Diagnostic::error(
                            "E0122",
                            "a `}` in text needs a backslash before it",
                            Span::new(at, at + 1),
                        )
                        .with_label("`{` and `}` in text are for inserting values")
                        .with_fix(Fix::insert(
                            "write `\\}` for a brace",
                            at,
                            "\\",
                        )),
                    );
                    pos += 1;
                }
                _ => pos += ch.len_utf8(),
            }
        }
    }

    /// Checks one escape starting at the backslash. Returns the position after it.
    fn escape(&mut self, at: usize) -> usize {
        let next = self.src[at + 1..].chars().next();
        match next {
            Some('"' | '\\' | 'n' | 't' | 'r' | '{' | '}') => at + 2,
            Some('u') if self.src[at + 2..].starts_with('{') => {
                let body_start = at + 3;
                let close = self.src[body_start..]
                    .find('}')
                    .map(|i| body_start + i)
                    .filter(|&c| c <= self.line_end(at));
                let valid = close.is_some_and(|c| {
                    let hex = &self.src[body_start..c];
                    (1..=6).contains(&hex.len())
                        && u32::from_str_radix(hex, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .is_some()
                });
                let end = close.map_or(body_start, |c| c + 1);
                if !valid {
                    self.errors.push(
                        Diagnostic::error(
                            "E0122",
                            "this `\\u{...}` isn't a valid character code",
                            Span::new(at as u32, end as u32),
                        )
                        .with_label("expected 1 to 6 hex digits, like `\\u{1F600}`"),
                    );
                }
                end
            }
            // `\(count)` is Swift's way to put a value in text.
            Some('(') => {
                let mut depth = 0usize;
                let mut close = None;
                for (i, ch) in self.src[at + 1..self.line_end(at)].char_indices() {
                    match ch {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                close = Some(at + 1 + i);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let mut d = Diagnostic::error(
                    "E0122",
                    "Twila puts a value in text with `{ }`, not `\\( )`",
                    Span::new(at as u32, at as u32 + 2),
                )
                .with_label("this is Swift's way")
                .with_note("write the value in braces: \"Hello, {name}\"");
                if let Some(close) = close {
                    d = d.with_fix(Fix {
                        title: "use `{ }`".into(),
                        confidence: twila_diagnostics::Confidence::High,
                        edits: vec![
                            twila_diagnostics::Edit {
                                span: Span::new(at as u32, at as u32 + 2),
                                insert: "{".into(),
                            },
                            twila_diagnostics::Edit {
                                span: Span::new(close as u32, close as u32 + 1),
                                insert: "}".into(),
                            },
                        ],
                    });
                }
                self.errors.push(d);
                at + 2
            }
            Some(c) if c != '\n' && c != '\r' => {
                let end = at + 1 + c.len_utf8();
                self.errors.push(
                    Diagnostic::error(
                        "E0122",
                        format!("`\\{c}` isn't an escape Twila knows"),
                        Span::new(at as u32, end as u32),
                    )
                    .with_label("escapes are \\n \\t \\r \\\" \\\\ \\{ \\} and \\u{...}")
                    .with_fix(
                        Fix::insert("write `\\\\` for a backslash", at as u32, "\\").medium(),
                    ),
                );
                end
            }
            _ => at + 1,
        }
    }

    fn unterminated(&mut self, start: usize, triple: bool) {
        let at = start as u32;
        let quote = if triple { "\"\"\"" } else { "\"" };
        let mut d = Diagnostic::error(
            "E0120",
            "this text never ends",
            Span::new(at, at + quote.len() as u32),
        )
        .with_label(format!("this `{quote}` has no closing `{quote}`"));
        let fix_at = if triple {
            self.src.len()
        } else {
            self.guess_string_end(start + 1)
        };
        let insert = if triple && !self.src.ends_with('\n') {
            format!("\n{quote}")
        } else {
            quote.to_string()
        };
        d = d.with_fix(Fix::insert("close the text", fix_at as u32, insert).medium());
        self.errors.push(d);
    }

    /// Where the text that has `from` in it ends: its closing quote, or
    /// the end of the line (the end of the file for `"""`).
    fn text_end(&self, from: usize, triple: bool) -> usize {
        let limit = if triple {
            self.src.len()
        } else {
            self.line_end(from)
        };
        let mut escaped = false;
        for (i, c) in self.src[from..limit].char_indices() {
            match c {
                '\\' => escaped = !escaped,
                '"' if !escaped && (!triple || self.src[from + i..].starts_with("\"\"\"")) => {
                    return from + i;
                }
                _ => escaped = false,
            }
        }
        limit
    }

    /// Where the missing `"` probably goes: before the first `)` or `]` on
    /// the line that isn't inside `{...}`, or else at the end of the line.
    fn guess_string_end(&self, from: usize) -> usize {
        let line_end = self.line_end(from);
        let mut depth = 0i32;
        for (i, ch) in self.src[from..line_end].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                ')' | ']' if depth <= 0 => return from + i,
                _ => {}
            }
        }
        from + self.src[from..line_end].trim_end().len()
    }

    fn missing_interp_close(&mut self, quote_at: usize) {
        let open = self.last_interp_start();
        let at = quote_at as u32;
        self.errors.push(
            Diagnostic::error(
                "E0121",
                "this `{` in the text is never closed",
                Span::new(open, open + 1),
            )
            .with_label("the value inside `{ }` needs a `}`")
            .with_fix(Fix::insert("close it before the quote", at, "}")),
        );
    }

    fn missing_interp_close_at_line_end(&mut self, open: usize, line_end: usize) {
        let at = (open + self.src[open..line_end].trim_end().len()) as u32;
        let o = open as u32;
        self.errors.push(
            Diagnostic::error(
                "E0121",
                "this `{` in the text is never closed",
                Span::new(o, o + 1),
            )
            .with_label("the value inside `{ }` needs a `}`, and the text a closing `\"`")
            .with_fix(Fix::insert("close both", at, "}\"").medium()),
        );
    }

    fn last_interp_start(&self) -> u32 {
        let mut offset: u32 = self.tokens.iter().map(|t| t.len).sum();
        for t in self.tokens.iter().rev() {
            offset -= t.len;
            if t.kind == INTERP_START {
                return offset;
            }
        }
        0
    }
}

/// Whether text after a `{` reads as a JSON key, `"name":` (`\"name\":`
/// in one-line text), not a value put in the text (which may be a quoted
/// string itself: `{"Hello".urlEncoded()}`).
fn json_key(rest: &str, triple: bool) -> bool {
    let rest = rest.trim_start_matches([' ', '\n', '\r', '\t']);
    let quote = if triple { "\"" } else { "\\\"" };
    let Some(key) = rest.strip_prefix(quote) else {
        return false;
    };
    match key.find(quote) {
        Some(i) => {
            key[..i]
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                && key[i + quote.len()..].trim_start().starts_with(':')
        }
        None => false,
    }
}
