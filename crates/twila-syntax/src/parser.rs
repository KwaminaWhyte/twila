//! Parser machinery: a token cursor, events and markers (the grammar itself
//! is in `grammar.rs`). The parser never fails: it records errors, wraps what
//! it can't parse in ERROR nodes, and keeps going.

use std::cell::Cell;
use std::collections::HashSet;

use twila_diagnostics::{Diagnostic, LineIndex, Span};

use crate::SyntaxKind::{self, *};

pub(crate) enum Event {
    Start {
        kind: SyntaxKind,
        forward_parent: Option<u32>,
    },
    Finish,
    Token,
    Tombstone,
}

/// A `{` that hasn't been closed yet, for "a `}` to close the `view` on line 4".
pub(crate) struct OpenBlock {
    pub span: Span,
    pub what: String,
}

pub(crate) struct Parser<'t> {
    pub text: &'t str,
    /// Significant tokens, then EOF.
    kinds: Vec<SyntaxKind>,
    spans: Vec<Span>,
    pos: usize,
    pub events: Vec<Event>,
    pub errors: Vec<Diagnostic>,
    lines: LineIndex<'t>,
    error_lines: HashSet<usize>,
    fuel: Cell<u32>,
    /// Nodes started and not yet finished: each one may look at the
    /// current token again while unwinding, so the fuel allows for them.
    open: u32,
    /// E0130 was reported and the rest of the file skipped: no more errors.
    gave_up: bool,
    pub blocks: Vec<OpenBlock>,
    pub eof_reported: bool,
    /// Directly inside a `match` arm list: a line starting with `.` is the
    /// next arm, not a continued chain (rule D7).
    pub in_arms: bool,
    /// What each `{` opens ("`view`", "the `Column` block"), by its offset.
    pub block_names: std::collections::HashMap<u32, String>,
    /// The last name consumed, for naming trailing blocks after it.
    pub last_name: &'t str,
    /// Keywords a `let` took as its name anyway (E0126, reported there):
    /// `screen.tap(...)` after `let screen = ...` reads as that name, so
    /// one mistake gives one error.
    pub keyword_names: Vec<String>,
}

/// `game`, `screen` and `component` begin a declaration at the edge of a
/// file, and nothing else. Inside braces or parentheses they're names like any other
/// (ADR-065): `let game = launch(Dodge())`, `for game in games`. One that
/// starts a line with a capitalised name after it stays a keyword: that's
/// a declaration in an `extern` block, or after a `}` that's missing.
fn declaration_words(text: &str, mut kinds: Vec<SyntaxKind>, spans: &[Span]) -> Vec<SyntaxKind> {
    let mut depth = 0usize;
    for i in 0..kinds.len() {
        match kinds[i] {
            L_BRACE | L_PAREN => depth += 1,
            R_BRACE | R_PAREN => depth = depth.saturating_sub(1),
            GAME_KW | SCREEN_KW | COMPONENT_KW if depth > 0 => {
                let starts = i == 0 || matches!(kinds[i - 1], NEWLINE | L_BRACE | R_BRACE | PUB_KW);
                let names = kinds.get(i + 1) == Some(&IDENT)
                    && text[spans[i + 1].start as usize..].starts_with(char::is_uppercase);
                if !(starts && names) {
                    kinds[i] = IDENT;
                }
            }
            _ => {}
        }
    }
    kinds
}

const FUEL: u32 = 256;
/// Unfinished nodes allowed before E0130 (about 60 levels of brackets).
const MAX_OPEN: u32 = 256;

impl<'t> Parser<'t> {
    pub fn new(
        text: &'t str,
        kinds: Vec<SyntaxKind>,
        spans: Vec<Span>,
        earlier: &[Diagnostic],
    ) -> Parser<'t> {
        let kinds = declaration_words(text, kinds, &spans);
        let lines = LineIndex::new(text);
        let error_lines = earlier.iter().map(|d| lines.line(d.span.start)).collect();
        Parser {
            text,
            kinds,
            spans,
            pos: 0,
            events: Vec::new(),
            errors: Vec::new(),
            lines,
            error_lines,
            fuel: Cell::new(FUEL),
            open: 0,
            gave_up: false,
            blocks: Vec::new(),
            eof_reported: false,
            in_arms: false,
            block_names: std::collections::HashMap::new(),
            last_name: "",
            keyword_names: Vec::new(),
        }
    }

    // ---- looking at tokens ----

    pub fn nth(&self, n: usize) -> SyntaxKind {
        let fuel = self.fuel.get();
        assert!(fuel > 0, "the parser is stuck at token {}", self.pos);
        self.fuel.set(fuel - 1);
        self.kinds.get(self.pos + n).copied().unwrap_or(EOF)
    }

    /// [`Parser::nth`] for a scan along the line, which may be long. It
    /// uses no fuel, so the scan itself must stop at EOF.
    pub fn peek(&self, n: usize) -> SyntaxKind {
        self.kinds.get(self.pos + n).copied().unwrap_or(EOF)
    }

    pub fn current(&self) -> SyntaxKind {
        self.nth(0)
    }

    pub fn at(&self, kind: SyntaxKind) -> bool {
        self.current() == kind
    }

    pub fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    pub fn nth_text(&self, n: usize) -> &'t str {
        match self.spans.get(self.pos + n) {
            Some(s) => &self.text[s.start as usize..s.end as usize],
            None => "",
        }
    }

    /// The source from `start` to `end`; empty when nothing was read, and
    /// what was skipped (a newline, say) puts `end` before `start`.
    pub fn between(&self, start: u32, end: u32) -> &'t str {
        self.text.get(start as usize..end as usize).unwrap_or("")
    }

    /// At a contextual word like `start` or `draw`.
    pub fn at_word(&self, word: &str) -> bool {
        self.at(IDENT) && self.nth_text(0) == word
    }

    pub fn span_at_index(&self, i: usize) -> Span {
        self.spans
            .get(i)
            .copied()
            .unwrap_or_else(|| Span::at(self.text.len() as u32))
    }

    /// Parse the current word as `kind` from here on. Used after reporting a
    /// misspelled keyword, so the rest of the line parses normally. The tree
    /// keeps the token as written.
    pub fn read_as(&mut self, kind: SyntaxKind) {
        if let Some(k) = self.kinds.get_mut(self.pos) {
            *k = kind;
        }
    }

    /// [`Parser::read_as`] for the token at index `i`, ahead of the current one.
    pub fn read_as_at(&mut self, i: usize, kind: SyntaxKind) {
        if let Some(k) = self.kinds.get_mut(i) {
            *k = kind;
        }
    }

    pub fn kind_at_index(&self, i: usize) -> SyntaxKind {
        self.kinds.get(i).copied().unwrap_or(EOF)
    }

    pub fn index(&self) -> usize {
        self.pos
    }

    pub fn current_span(&self) -> Span {
        self.spans
            .get(self.pos)
            .copied()
            .unwrap_or_else(|| Span::at(self.text.len() as u32))
    }

    /// End of the last token consumed: where a missing token would go.
    pub fn prev_end(&self) -> u32 {
        if self.pos == 0 {
            0
        } else {
            self.spans[self.pos - 1].end
        }
    }

    /// Where an error about the current token should point: the token, or
    /// the end of the previous one if we're at a line end.
    pub fn here(&self) -> Span {
        if matches!(self.current(), NEWLINE | EOF) || self.newline_before() {
            Span::at(self.prev_end())
        } else {
            self.current_span()
        }
    }

    /// True if a line break (significant or not) comes before the current token.
    pub fn newline_before(&self) -> bool {
        if self.pos == 0 {
            return false;
        }
        let start = self.prev_end() as usize;
        let end = self.current_span().start as usize;
        self.text[start..end.max(start)].contains('\n')
    }

    /// A line break comes between the current token and the `n`th after it.
    pub fn newline_before_nth(&self, n: usize) -> bool {
        let start = self.current_span().end as usize;
        let end = self.span_at_index(self.pos + n).start as usize;
        self.text[start.min(end)..end].contains('\n')
    }

    /// The current token is the first thing on its line, with no indentation.
    pub fn at_line_start_column_zero(&self) -> bool {
        let start = self.current_span().start as usize;
        start == 0 || self.text.as_bytes()[start - 1] == b'\n'
    }

    pub fn line_of(&self, offset: u32) -> usize {
        self.lines.line(offset)
    }

    /// Leading spaces of the line containing `offset`.
    pub fn indent_of(&self, offset: u32) -> &'t str {
        let line = self.lines.line_text(self.lines.line(offset));
        &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
    }

    // ---- consuming tokens ----

    pub fn bump(&mut self) {
        if self.at(EOF) {
            return;
        }
        if self.at(IDENT) {
            self.last_name = self.nth_text(0);
        }
        self.fuel.set(FUEL + 16 * self.open);
        self.pos += 1;
        self.events.push(Event::Token);
    }

    pub fn eat(&mut self, kind: SyntaxKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub fn eat_newlines(&mut self) {
        while self.at(NEWLINE) {
            self.bump();
        }
    }

    /// E0130: past [`MAX_OPEN`] unfinished nodes the rest of the file
    /// becomes one error node, so deeply nested input can't overflow the
    /// stack. Callers return right away when this is true.
    pub fn too_deep(&mut self) -> bool {
        if self.open < MAX_OPEN {
            return false;
        }
        if !self.at(EOF) {
            let span = self.current_span();
            self.report(
                Diagnostic::error("E0130", "this is nested too deeply", span)
                    .with_label("Twila stops reading the file here")
                    .with_note("split the inner part into a `let`, a `fn` or a `component`"),
            );
            self.gave_up = true;
            let m = self.start();
            while !self.at(EOF) {
                self.bump();
            }
            m.complete(self, ERROR);
        }
        true
    }

    // ---- errors ----

    /// Records an error unless its line already has one (one root cause, one error).
    pub fn report(&mut self, d: Diagnostic) {
        let line = self.lines.line(d.span.start);
        if !self.gave_up && self.error_lines.insert(line) {
            self.errors.push(d);
        }
    }

    /// Whether an error was reported on the current token's line.
    pub fn error_on_this_line(&self) -> bool {
        self.error_lines
            .contains(&self.lines.line(self.current_span().start))
    }

    /// E0126 at the current token: "expected ...".
    pub fn expected(&mut self, message: impl Into<String>) {
        let span = self.here();
        let label = match self.current() {
            EOF => "the file ends here".to_string(),
            NEWLINE => "the line ends here".to_string(),
            _ if self.newline_before() => "the line ends here".to_string(),
            _ => "found this instead".to_string(),
        };
        self.report(Diagnostic::error("E0126", message, span).with_label(label));
    }

    /// If at `kind`, eat it; otherwise report "expected ..." and don't move.
    pub fn expect(&mut self, kind: SyntaxKind, message: &str) -> bool {
        if self.eat(kind) {
            true
        } else {
            self.expected(message);
            false
        }
    }

    /// Wraps everything up to the end of the line (keeping brackets
    /// balanced) in an ERROR node.
    pub fn skip_line(&mut self) {
        if matches!(self.current(), NEWLINE | EOF | R_BRACE) {
            return;
        }
        let m = self.start();
        let mut depth = 0usize;
        loop {
            match self.current() {
                EOF => break,
                NEWLINE | R_BRACE | R_PAREN | R_BRACK if depth == 0 => break,
                L_BRACE | L_PAREN | L_BRACK => depth += 1,
                R_BRACE | R_PAREN | R_BRACK => depth -= 1,
                _ => {}
            }
            self.bump();
        }
        m.complete(self, ERROR);
    }

    /// Wraps the current token in an ERROR node.
    pub fn bump_error(&mut self) {
        let m = self.start();
        self.bump();
        m.complete(self, ERROR);
    }

    // ---- markers ----

    pub fn start(&mut self) -> Marker {
        let pos = self.events.len() as u32;
        self.events.push(Event::Tombstone);
        self.open += 1;
        self.fuel.set(self.fuel.get() + 16);
        Marker { pos }
    }

    /// Index of the `}` matching the `{` at token index `open`, if any.
    pub fn matching_brace(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..self.kinds.len() {
            match self.kinds[i] {
                L_BRACE => depth += 1,
                R_BRACE => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

pub(crate) struct Marker {
    pos: u32,
}

impl Marker {
    pub fn complete(self, p: &mut Parser, kind: SyntaxKind) -> CompletedMarker {
        p.events[self.pos as usize] = Event::Start {
            kind,
            forward_parent: None,
        };
        p.events.push(Event::Finish);
        p.open = p.open.saturating_sub(1);
        CompletedMarker { pos: self.pos }
    }

    pub fn abandon(self, p: &mut Parser) {
        p.open = p.open.saturating_sub(1);
        if self.pos as usize == p.events.len() - 1 {
            p.events.pop();
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CompletedMarker {
    pos: u32,
}

impl CompletedMarker {
    /// Starts a node that will wrap this one (for `a + b`, `f(x)`, ...).
    pub fn precede(self, p: &mut Parser) -> Marker {
        let m = p.start();
        if let Event::Start { forward_parent, .. } = &mut p.events[self.pos as usize] {
            *forward_parent = Some(m.pos - self.pos);
        }
        m
    }
}
