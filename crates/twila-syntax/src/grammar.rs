//! The grammar of docs/spec/grammar.md, as a recursive-descent parser.
//! Section numbers in comments refer to that file.

use twila_diagnostics::{Diagnostic, Edit, Fix, Span};

use crate::SyntaxKind::{self, *};
use crate::parser::{CompletedMarker, OpenBlock, Parser};

// ---------------------------------------------------------------- §4 files

pub(crate) fn source_file(p: &mut Parser) {
    let m = p.start();
    loop {
        p.eat_newlines();
        match p.current() {
            EOF => break,
            R_BRACE | R_PAREN | R_BRACK => stray_closer(p),
            _ => item(p),
        }
        end_of_line(p);
    }
    m.complete(p, SOURCE_FILE);
}

/// E0109: a word that's one typo away from a keyword, where only that
/// keyword would make sense (`mtch status {`, `scren Menu {`). Reports it and
/// reads it as the keyword, so the rest of the line parses normally.
fn misspelled_keyword(p: &mut Parser, keywords: &[(&str, SyntaxKind)], then_name: bool) -> bool {
    if !p.at(IDENT) || p.newline_before_nth(1) {
        return false;
    }
    let next = p.nth(1);
    let fits = if then_name {
        next == IDENT
    } else {
        matches!(
            next,
            IDENT
                | INT
                | FLOAT
                | STRING_START
                | BANG
                | DOLLAR
                | SELF_KW
                | APP_KW
                | IT_KW
                | TRUE_KW
                | FALSE_KW
                | NONE_KW
        )
    };
    if !fits {
        return false;
    }
    let word = p.nth_text(0).to_string();
    let Some(guess) = twila_diagnostics::closest(&word, keywords.iter().map(|(k, _)| *k)) else {
        return false;
    };
    let kind = keywords.iter().find(|(k, _)| *k == guess).unwrap().1;
    let span = p.current_span();
    p.report(
        Diagnostic::error("E0109", format!("`{word}` isn't a keyword"), span)
            .with_label(format!("did you mean `{guess}`?"))
            .with_fix(Fix {
                title: format!("use `{guess}`"),
                confidence: twila_diagnostics::Confidence::Medium,
                edits: vec![Edit {
                    span,
                    insert: guess.to_string(),
                }],
            }),
    );
    p.read_as(kind);
    true
}

/// E0134: a keyword from another language before a name, where Twila has
/// its own (`func save()`, `const x = 1`). Reports it with the rename and
/// reads it as Twila's keyword, so the rest parses normally (ADR-051).
fn foreign_keyword(p: &mut Parser) -> bool {
    if !p.at(IDENT) || p.newline_before_nth(1) || !p.nth_at(1, IDENT) {
        return false;
    }
    let word = p.nth_text(0).to_string();
    let (twila, kind, from) = match word.as_str() {
        "func" => ("fn", FN_KW, "Swift's"),
        "function" => ("fn", FN_KW, "JavaScript's"),
        "fun" => ("fn", FN_KW, "Kotlin's"),
        "def" => ("fn", FN_KW, "Python's"),
        "const" => ("let", LET_KW, "JavaScript's"),
        "val" => ("let", LET_KW, "Kotlin's"),
        "class" => ("type", TYPE_KW, "how other languages start one"),
        "struct" => ("type", TYPE_KW, "Swift's and Rust's"),
        "import" => ("use", USE_KW, "JavaScript's, Swift's and Python's"),
        _ => return false,
    };
    let span = p.current_span();
    p.report(
        Diagnostic::error(
            "E0134",
            format!("Twila writes `{twila}`, not `{word}`"),
            span,
        )
        .with_label(format!("`{word}` is {from}"))
        .with_note(match twila {
            "fn" => "a function is `fn name(param: Type) -> Result { ... }`",
            "type" => "a `type` holds values: `type User { name: String }`; an `entity` is one that's shared and changes",
            "use" => "`use http` brings in a module; `use \"./models\" { User }` takes names from a file",
            _ => "`let` names a value that doesn't change; `var` one that does",
        })
        .with_fix(Fix {
            title: format!("use `{twila}`"),
            confidence: twila_diagnostics::Confidence::High,
            edits: vec![Edit {
                span,
                insert: twila.to_string(),
            }],
        }),
    );
    p.read_as(kind);
    true
}

/// E0134 for a statement another language has and Twila says differently
/// (`switch`, `guard`): one error, and the statement is skipped.
fn foreign_statement(p: &mut Parser) -> bool {
    if !p.at(IDENT) || p.newline_before_nth(1) {
        return false;
    }
    let word = p.nth_text(0).to_string();
    let (message, note) = match word.as_str() {
        "switch" | "when"
            if line_has_brace(p) && !matches!(p.nth(1), EQ | DOT | PLUS_EQ | MINUS_EQ) =>
        {
            (
                "Twila writes `match`, not `switch`".replace("switch", &word),
                "write `match value { ... }` with one arm per line, like `0 => \"none\"`, and `_ => ...` for the rest",
            )
        }
        "guard" if p.nth_at(1, LET_KW) || line_has_brace(p) => (
            "Twila has no `guard`".to_string(),
            "use `if let x = value { ... }`, or leave early with `if value == none { return }`; `value ?? fallback` gives a default",
        ),
        _ => return false,
    };
    let span = p.current_span();
    p.report(
        Diagnostic::error("E0134", message, span)
            .with_label(format!("`{word}` isn't a Twila keyword"))
            .with_note(note),
    );
    p.skip_line();
    true
}

/// Whether `word` comes later on this line.
fn line_has_word(p: &Parser, word: &str) -> bool {
    let mut i = 1;
    loop {
        match p.peek(i) {
            NEWLINE | EOF => return false,
            IDENT if p.nth_text(i) == word => return true,
            _ => i += 1,
        }
    }
}

/// Whether a `{` comes later on this line.
fn line_has_brace(p: &Parser) -> bool {
    let mut i = 1;
    loop {
        match p.peek(i) {
            L_BRACE => return true,
            NEWLINE | EOF => return false,
            _ => i += 1,
        }
    }
}

const ITEM_KEYWORDS: &[(&str, SyntaxKind)] = &[
    ("use", USE_KW),
    ("let", LET_KW),
    ("fn", FN_KW),
    ("type", TYPE_KW),
    ("entity", ENTITY_KW),
    ("enum", ENUM_KW),
    ("interface", INTERFACE_KW),
    ("extern", EXTERN_KW),
    ("app", APP_KW),
    ("screen", SCREEN_KW),
    ("component", COMPONENT_KW),
    ("game", GAME_KW),
    ("theme", THEME_KW),
    ("test", TEST_KW),
    ("pub", PUB_KW),
];

const MEMBER_KEYWORDS: &[(&str, SyntaxKind)] = &[
    ("state", STATE_KW),
    ("stored", STORED_KW),
    ("derived", DERIVED_KW),
    ("view", VIEW_KW),
    ("on", ON_KW),
    ("fn", FN_KW),
    ("let", LET_KW),
];

/// Statement keywords followed by a value.
const STMT_KEYWORDS: &[(&str, SyntaxKind)] = &[
    ("match", MATCH_KW),
    ("if", IF_KW),
    ("while", WHILE_KW),
    ("return", RETURN_KW),
    ("await", AWAIT_KW),
    ("try", TRY_KW),
];

/// Statement keywords followed by a name.
const STMT_NAME_KEYWORDS: &[(&str, SyntaxKind)] = &[
    ("let", LET_KW),
    ("var", VAR_KW),
    ("for", FOR_KW),
    ("go", GO_KW),
    ("replace", REPLACE_KW),
];

fn item(p: &mut Parser) {
    let m = p.start();
    if !foreign_keyword(p) {
        misspelled_keyword(p, ITEM_KEYWORDS, true);
    }
    p.eat(PUB_KW);
    let kind = match p.current() {
        USE_KW => use_decl(p),
        LET_KW => binding_decl(p, LET_DECL),
        VAR_KW => {
            let span = p.current_span();
            p.report(
                Diagnostic::error("E0126", "there are no global variables in Twila", span)
                    .with_label("`var` can't be used outside a `fn`, `screen` or `app`")
                    .with_note("a constant is fine; for values that change, use `state` in an `app` or `screen`")
                    .with_fix(Fix {
                        title: "make it a constant".into(),
                        confidence: twila_diagnostics::Confidence::Medium,
                        edits: vec![Edit {
                            span,
                            insert: "let".into(),
                        }],
                    }),
            );
            binding_decl(p, VAR_DECL)
        }
        FN_KW => fn_decl(p, true),
        TYPE_KW => adt(p, TYPE_DECL),
        ENTITY_KW => adt(p, ENTITY_DECL),
        // `stored entity Payee { ... }`: its records are kept on the phone.
        STORED_KW if p.nth_at(1, ENTITY_KW) => {
            p.bump();
            adt(p, ENTITY_DECL)
        }
        STORED_KW => {
            p.expected("expected `entity` after `stored` here; `stored state` goes in an `app` or `screen`");
            p.skip_line();
            ERROR
        }
        ENUM_KW => adt(p, ENUM_DECL),
        INTERFACE_KW => interface_decl(p),
        EXTERN_KW => extern_decl(p),
        APP_KW | SCREEN_KW | COMPONENT_KW | GAME_KW => ui_decl(p),
        // `widget DataLeft(plan: Plan) { view { ... } }`: a home screen
        // widget (ADR-045). A contextual word, so `widget` stays a name.
        IDENT if p.at_word("widget") && p.nth_at(1, IDENT) => ui_decl(p),
        THEME_KW => theme_decl(p),
        TEST_KW => test_decl(p),
        _ => {
            p.expected("expected a declaration here, like `app`, `screen`, `type` or `fn`");
            p.skip_line();
            ERROR
        }
    };
    m.complete(p, kind);
}

fn use_decl(p: &mut Parser) -> SyntaxKind {
    p.bump();
    if p.at(STRING_START) {
        string(p);
        if p.at(L_BRACE) {
            let m = p.start();
            p.bump();
            loop {
                if p.at(IDENT) {
                    name_ref(p);
                } else {
                    p.expected("expected a name to import");
                    break;
                }
                if !p.eat(COMMA) || p.at(R_BRACE) {
                    break;
                }
            }
            p.expect(R_BRACE, "expected a `}` to close the import list");
            m.complete(p, IMPORT_LIST);
        }
    } else if p.at(IDENT) {
        name_ref(p);
        while p.at(DOT) && p.nth_at(1, IDENT) {
            p.bump();
            name_ref(p);
        }
    } else {
        p.expected("expected a module after `use`, like `use http` or `use \"./models\"`");
    }
    USE_DECL
}

/// `let x: T = value` / `var x = value`.
fn binding_decl(p: &mut Parser, mut kind: SyntaxKind) -> SyntaxKind {
    let mut keyword = p.nth_text(0);
    let keyword_span = p.current_span();
    p.bump();
    // `let mut x = 1`: Rust's way to say `var`.
    if keyword == "let" && p.at_word("mut") && p.nth_at(1, IDENT) && !p.newline_before() {
        let span = Span::new(keyword_span.start, p.current_span().end);
        p.report(
            Diagnostic::error("E0134", "Twila writes `var`, not `let mut`", span)
                .with_label("`let mut` is Rust's")
                .with_note("`let` names a value that doesn't change; `var` one that does")
                .with_fix(Fix::replace("use `var`", span, "var")),
        );
        p.bump_error();
        kind = VAR_DECL;
        keyword = "var";
    }
    // `let [count, setCount] = useState(0)`, `let { name } = user`.
    if matches!(p.current(), L_BRACK | L_BRACE | L_PAREN) && !p.newline_before() {
        let mut span = p.current_span();
        let mut depth = 0usize;
        for i in 0.. {
            match p.peek(i) {
                L_BRACK | L_BRACE | L_PAREN => depth += 1,
                R_BRACK | R_BRACE | R_PAREN => {
                    depth -= 1;
                    if depth == 0 {
                        span.end = p.span_at_index(p.index() + i).end;
                        break;
                    }
                }
                NEWLINE | EOF => break,
                _ => {}
            }
        }
        let react = line_has_word(p, "useState");
        p.report(
            Diagnostic::error("E0134", "Twila can't unpack a value into several names", span)
                .with_label("this takes it apart in another language's way")
                .with_note(if react {
                    "for state, declare `state count = 0` beside `view` and change it in a handler: `count += 1`"
                } else {
                    "give each part its own line: `let first = pair[0]`, `let name = user.name`"
                }),
        );
        p.skip_line();
        return kind;
    }
    let name_text = p.nth_text(0);
    if p.current().is_keyword()
        && !matches!(p.current(), APP_KW | SELF_KW | IT_KW)
        && matches!(p.nth(1), EQ | COLON)
    {
        keyword_local(p);
    } else if !name(p, &format!("`{keyword}`")) {
        p.skip_line();
        return kind;
    }
    if p.eat(COLON) {
        ty(p);
    }
    if p.at(EQ) {
        p.bump();
        expr(p);
    } else {
        p.expected(format!(
            "expected `=` and a value for `{keyword} {name_text}`"
        ));
    }
    kind
}

fn name(p: &mut Parser, after: &str) -> bool {
    if p.at(IDENT) {
        let m = p.start();
        p.bump();
        m.complete(p, NAME);
        true
    } else if p.current().is_keyword() {
        let word = p.nth_text(0);
        let span = p.current_span();
        let mut d = Diagnostic::error(
            "E0126",
            format!("`{word}` is a keyword, so it can't be a name"),
            span,
        )
        .with_label("pick another name here");
        // A parameter keeps its caller's label with a `_`: `type_` is
        // given as `type:`.
        if after == "`(`" {
            d = d
                .with_note(format!(
                    "a `_` after a keyword makes it a name: `{word}_`, still given as `{word}:`"
                ))
                .with_fix(Fix {
                    title: format!("use `{word}_`"),
                    confidence: twila_diagnostics::Confidence::Medium,
                    edits: vec![Edit {
                        span,
                        insert: format!("{word}_"),
                    }],
                });
        } else {
            d = d.with_note("`twila explain E0126` lists the keywords");
        }
        p.report(d);
        false
    } else {
        p.expected(format!("expected a name after {after}"));
        false
    }
}

/// `let screen = launch(Home())`: a keyword as a local's name. One error,
/// with a fix that renames it and every `screen.` after it in the block;
/// the name still binds, so its uses don't each fail too.
fn keyword_local(p: &mut Parser) {
    let word = p.nth_text(0).to_string();
    let kind = p.current();
    let span = p.current_span();
    let new = match word.as_str() {
        "view" => "page".to_string(),
        "state" => "saved".to_string(),
        "test" => "check".to_string(),
        "type" => "kind".to_string(),
        "match" => "found".to_string(),
        _ => format!("{word}_"),
    };
    let mut edits = vec![Edit {
        span,
        insert: new.clone(),
    }];
    let mut i = p.index() + 1;
    let mut depth = 0i32;
    loop {
        match p.kind_at_index(i) {
            EOF => break,
            L_BRACE => depth += 1,
            R_BRACE => {
                depth -= 1;
                if depth < 0 {
                    break;
                }
            }
            k if k == kind && matches!(p.kind_at_index(i + 1), DOT | QUESTION_DOT) => {
                edits.push(Edit {
                    span: p.span_at_index(i),
                    insert: new.clone(),
                });
            }
            _ => {}
        }
        i += 1;
    }
    p.report(
        Diagnostic::error(
            "E0126",
            format!("`{word}` is a keyword, so it can't be a name"),
            span,
        )
        .with_label("pick another name here")
        .with_note("`twila explain E0126` lists the keywords")
        .with_fix(Fix {
            title: format!("call it `{new}`"),
            confidence: twila_diagnostics::Confidence::High,
            edits,
        }),
    );
    p.keyword_names.push(word);
    let m = p.start();
    p.bump();
    m.complete(p, NAME);
}

fn name_ref(p: &mut Parser) {
    let m = p.start();
    p.bump();
    m.complete(p, NAME_REF);
}

/// Any word after `.` or before `:` in an argument: names and keywords.
fn is_name_like(kind: SyntaxKind) -> bool {
    kind == IDENT || kind.is_keyword()
}

fn fn_decl(p: &mut Parser, with_body: bool) -> SyntaxKind {
    p.bump();
    let fn_name = p.nth_text(0);
    if !name(p, "`fn`") {
        p.skip_line();
        return FN_DECL;
    }
    if p.at(LT) {
        generic_params(p);
    }
    if p.at(L_PAREN) {
        param_list(p);
    } else {
        p.expected(format!(
            "expected `(` after `fn {fn_name}`, even with no parameters"
        ));
    }
    // `fn greet(name: String): String`: TypeScript's and Kotlin's `:`.
    if p.at(COLON) && !p.newline_before() {
        let span = p.current_span();
        p.report(
            Diagnostic::error("E0134", "a function's result type goes after `->`", span)
                .with_label("`:` here is TypeScript's and Kotlin's")
                .with_note("a function is `fn name(param: Type) -> Result { ... }`")
                .with_fix(Fix::replace(
                    "use `->`",
                    Span::new(p.prev_end(), span.end),
                    " ->",
                )),
        );
        p.read_as(THIN_ARROW);
    }
    // `fn load() throws -> User`: Swift's way to say it can fail.
    if matches!(p.nth_text(0), "throws" | "throw" | "rethrows") && p.at(IDENT) {
        let span = p.current_span();
        p.report(
            Diagnostic::error("E0134", "Twila writes what can fail after `!`", span)
                .with_label("`throws` is Swift's")
                .with_note("name the error after the result: `fn load() -> User ! HttpError`, or `fn save() ! StorageError` with no result")
                .with_fix(Fix::remove("remove `throws`", Span::new(p.prev_end(), span.end)).medium()),
        );
        p.bump_error();
    }
    fn_sig(p);
    if with_body {
        if p.at(L_BRACE) {
            block(p, &format!("`fn {fn_name}`"));
        } else {
            p.expected(format!("expected `{{` to start the body of `fn {fn_name}`"));
        }
    }
    FN_DECL
}

fn generic_params(p: &mut Parser) {
    let m = p.start();
    p.bump();
    loop {
        let g = p.start();
        if !name(p, "`<`") {
            g.abandon(p);
            break;
        }
        if p.eat(COLON) {
            type_path(p);
            while p.eat(PLUS) {
                type_path(p);
            }
        }
        g.complete(p, GENERIC_PARAM);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT, "expected a `>` to close the type parameters");
    m.complete(p, GENERIC_PARAMS);
}

fn param_list(p: &mut Parser) {
    let m = p.start();
    let open = p.current_span();
    p.bump();
    let saved = std::mem::replace(&mut p.in_arms, false);
    while !p.at(R_PAREN) && !p.at(EOF) && !p.at(L_BRACE) && !p.at(NEWLINE) {
        let param = p.start();
        if p.at_word("bind") && p.nth_at(1, IDENT) {
            p.bump();
        }
        let pname = p.nth_text(0);
        if !name(p, "`(`") {
            param.abandon(p);
            p.skip_line();
            break;
        }
        if p.eat(COLON) {
            ty(p);
        } else {
            p.expected(format!(
                "expected a type for `{pname}`, like `{pname}: Int`"
            ));
        }
        if p.eat(EQ) {
            expr(p);
        }
        param.complete(p, PARAM);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.in_arms = saved;
    close(p, R_PAREN, open);
    m.complete(p, PARAM_LIST);
}

/// `async`? (`->` T)? (`!` E)?
/// `0xFF`, `0b101`: the `0` is read, and the rest is a word against it.
fn other_base(p: &mut Parser) {
    let zero = p.span_at_index(p.index().saturating_sub(1));
    let rest = p.current_span();
    if !p.at(IDENT) || p.between(zero.start, zero.end) != "0" || rest.start != zero.end {
        return;
    }
    let word = p.nth_text(0);
    let base = match word.chars().next() {
        Some('x' | 'X') => 16,
        Some('b' | 'B') => 2,
        Some('o' | 'O') => 8,
        _ => return,
    };
    let Ok(n) = i64::from_str_radix(&word[1..].replace('_', ""), base) else {
        return;
    };
    let span = Span::new(zero.start, rest.end);
    p.report(
        Diagnostic::error("E0134", "Twila writes numbers in tens", span)
            .with_label(format!("this is {n}"))
            .with_note(
                "a color is `Color.rgb(red: 255, green: 0, blue: 0)`, or named in `theme { }`",
            )
            .with_fix(Fix::replace(format!("write `{n}`"), span, n.to_string())),
    );
    p.bump();
}

/// At the `(` of `(Int, String) -> Bool`: an arrow after its `)`.
fn arrow_type(p: &Parser) -> bool {
    let mut depth = 0;
    let mut i = 0;
    loop {
        match p.peek(i) {
            L_PAREN => depth += 1,
            R_PAREN => {
                depth -= 1;
                if depth == 0 {
                    return p.peek(i + 1) == THIN_ARROW;
                }
            }
            EOF | NEWLINE | L_BRACE | R_BRACE => return false,
            _ => {}
        }
        i += 1;
    }
}

fn fn_sig(p: &mut Parser) {
    if !matches!(p.current(), ASYNC_KW | THIN_ARROW | BANG) {
        return;
    }
    let m = p.start();
    p.eat(ASYNC_KW);
    if p.at(THIN_ARROW) {
        let r = p.start();
        p.bump();
        ty(p);
        r.complete(p, RET_TYPE);
    }
    if p.at(BANG) {
        let e = p.start();
        p.bump();
        ty(p);
        e.complete(p, ERR_TYPE);
    }
    if p.at(ASYNC_KW) {
        let span = p.current_span();
        p.report(
            Diagnostic::error("E0126", "`async` goes before `->`", span)
                .with_label("the order is always `async -> Result ! Error`"),
        );
        p.bump_error();
    }
    m.complete(p, FN_SIG);
}

/// `type`, `entity` and `enum`.
fn adt(p: &mut Parser, kind: SyntaxKind) -> SyntaxKind {
    let keyword = p.nth_text(0);
    p.bump();
    let type_name = p.nth_text(0);
    if !name(p, &format!("`{keyword}`")) {
        p.skip_line();
        return kind;
    }
    if p.at(LT) {
        generic_params(p);
    }
    // `type Dog implements Named`, `extends`, `conforms`.
    let word = p.nth_text(0);
    let foreign =
        p.at(IDENT) && matches!(word, "implements" | "extends" | "conforms") && p.nth_at(1, IDENT);
    if foreign {
        let before = Span::new(p.prev_end(), p.current_span().end);
        let mut d = Diagnostic::error("E0134", format!("Twila has no `{word}`"), p.current_span())
            .with_label("an interface goes after a `:`")
            .with_fix(Fix::replace("use `:`", before, ":"));
        if word == "extends" {
            d = d.with_note("types don't inherit from each other: only an `interface` goes there");
        }
        p.report(d);
    }
    if foreign || p.at(COLON) {
        let c = p.start();
        p.bump();
        type_path(p);
        while p.eat(COMMA) {
            type_path(p);
        }
        c.complete(p, CONFORMANCE);
    }
    braced(p, BODY, &format!("`{keyword} {type_name}`"), body_member);
    kind
}

fn body_member(p: &mut Parser) {
    one_body_member(p);
    // `idle, loading, done` or `name: String, age: Int`: one per line.
    if p.at(COMMA) && !p.newline_before() {
        let line_start = p.index();
        let indent = {
            let first = (0..line_start)
                .rev()
                .take_while(|&i| p.kind_at_index(i) != NEWLINE && p.kind_at_index(i) != L_BRACE)
                .last()
                .unwrap_or(line_start);
            let at = p.span_at_index(first).start;
            let line_indent = p.indent_of(at).to_string();
            // After a `{` on the same line, the members go one level in.
            if first > 0
                && p.kind_at_index(first - 1) == L_BRACE
                && p.line_of(p.span_at_index(first - 1).start) == p.line_of(at)
            {
                format!("{line_indent}  ")
            } else {
                line_indent
            }
        };
        let mut edits = Vec::new();
        let mut depth = 0usize;
        let mut i = 0;
        loop {
            match p.peek(i) {
                L_PAREN | L_BRACK | L_BRACE => depth += 1,
                R_PAREN | R_BRACK => depth = depth.saturating_sub(1),
                R_BRACE if depth == 0 => break,
                R_BRACE => depth -= 1,
                NEWLINE | EOF => break,
                COMMA if depth == 0 => {
                    let comma = p.span_at_index(p.index() + i);
                    let next = p.peek(i + 1);
                    let end = p.span_at_index(p.index() + i + 1).start;
                    let last = matches!(next, NEWLINE | EOF | R_BRACE);
                    edits.push(Edit {
                        span: Span::new(comma.start, if last { comma.end } else { end }),
                        insert: if last {
                            String::new()
                        } else {
                            format!("\n{indent}")
                        },
                    });
                }
                _ => {}
            }
            i += 1;
        }
        let span = p.current_span();
        p.report(
            Diagnostic::error("E0134", "each case or field goes on its own line", span)
                .with_label("Twila doesn't separate them with commas")
                .with_note("write one per line, with no `,` between them")
                .with_fix(Fix {
                    title: "put each on its own line".into(),
                    confidence: twila_diagnostics::Confidence::High,
                    edits,
                }),
        );
        while p.at(COMMA) {
            p.bump_error();
            if matches!(p.current(), NEWLINE | EOF | R_BRACE) {
                break;
            }
            one_body_member(p);
        }
    }
}

fn one_body_member(p: &mut Parser) {
    let m = p.start();
    p.eat(PUB_KW);
    foreign_keyword(p);
    // `case idle` in an `enum`: Swift's way.
    if p.at_word("case") && p.nth_at(1, IDENT) && !p.newline_before_nth(1) {
        let span = p.current_span();
        let next = p.span_at_index(p.index() + 1).start;
        p.report(
            Diagnostic::error("E0134", "an enum case doesn't start with `case`", span)
                .with_label("`case` is Swift's")
                .with_note(
                    "write each case's name on its own line: `idle`, or `failed(message: String)`",
                )
                .with_fix(Fix::remove("remove `case`", Span::new(span.start, next))),
        );
        p.bump_error();
    }
    // `indexed name: String` in a `stored entity`: queries on it are fast.
    // A contextual word, so `indexed` stays usable as a name.
    if p.at_word("indexed")
        && !p.newline_before_nth(1)
        && (matches!(p.nth(1), VAR_KW | LET_KW) || (p.nth_at(1, IDENT) && p.nth_at(2, COLON)))
    {
        p.bump();
    }
    let kind = match p.current() {
        FN_KW => fn_decl(p, true),
        VAR_KW | LET_KW => {
            p.bump();
            field_rest(p);
            ENTITY_FIELD
        }
        IDENT if p.nth_at(1, COLON) => {
            field_rest(p);
            FIELD
        }
        // `type: String`: a keyword before `:` is a field's name (ADR-051).
        kind if kind.is_keyword() && p.nth_at(1, COLON) && !p.newline_before_nth(1) => {
            field_rest(p);
            FIELD
        }
        IDENT => {
            name(p, "");
            if p.at(L_PAREN) {
                let open = p.current_span();
                p.bump();
                while p.at(IDENT) {
                    let f = p.start();
                    name(p, "");
                    p.expect(COLON, "expected `:` and a type for this case's value");
                    ty(p);
                    f.complete(p, CASE_FIELD);
                    if !p.eat(COMMA) {
                        break;
                    }
                }
                close(p, R_PAREN, open);
            }
            ENUM_CASE
        }
        _ => {
            p.expected("expected a field like `name: String`, a case, or a `fn`");
            p.skip_line();
            ERROR
        }
    };
    m.complete(p, kind);
}

/// `name: Type (= default)?`. A field may take a keyword's name:
/// `type: String`, read as `card.type` (ADR-051).
fn field_rest(p: &mut Parser) {
    let fname = p.nth_text(0);
    if p.current().is_keyword() && p.nth_at(1, COLON) {
        let m = p.start();
        p.bump();
        m.complete(p, NAME);
    } else if !name(p, "the field") {
        p.skip_line();
        return;
    }
    if p.eat(COLON) {
        ty(p);
    } else {
        p.expected(format!(
            "expected a type for `{fname}`, like `{fname}: String`"
        ));
    }
    if p.eat(EQ) {
        expr(p);
    }
    // `name: String was fullName`: a `stored entity` field renamed.
    if p.at_word("was") && !p.newline_before() && p.nth_at(1, IDENT) {
        p.bump();
        name(p, "`was`");
    }
}

fn interface_decl(p: &mut Parser) -> SyntaxKind {
    p.bump();
    let iname = p.nth_text(0);
    name(p, "`interface`");
    if p.at(LT) {
        generic_params(p);
    }
    braced(p, BODY, &format!("`interface {iname}`"), |p| {
        let m = p.start();
        let kind = if p.at(FN_KW) {
            fn_decl(p, false)
        } else {
            field_rest(p);
            FIELD
        };
        m.complete(p, kind);
    });
    INTERFACE_DECL
}

fn extern_decl(p: &mut Parser) -> SyntaxKind {
    p.bump();
    if p.at_word("module") || p.at(COMPONENT_KW) {
        p.bump();
    } else {
        p.expected("expected `module` or `component` after `extern`");
    }
    let ename = p.nth_text(0);
    name(p, "`extern`");
    braced(p, BODY, &format!("`extern {ename}`"), |p| {
        let m = p.start();
        if p.at(FN_KW) {
            fn_decl(p, false);
            m.complete(p, FN_DECL);
        } else {
            p.expected("expected a `fn` signature");
            p.skip_line();
            m.complete(p, ERROR);
        }
    });
    EXTERN_DECL
}

fn theme_decl(p: &mut Parser) -> SyntaxKind {
    p.bump();
    braced(p, BODY, "the `theme`", |p| {
        let m = p.start();
        if !p.at(IDENT) {
            p.expected("expected a theme entry like `color primary = #0B6E4F`");
            p.skip_line();
            m.complete(p, ERROR);
            return;
        }
        p.bump(); // color / text / radius / space
        // Tokens are used as `.name`, where keywords are fine: `background`
        // is one of the colors that restyle the built-in controls.
        if p.current().is_keyword() {
            let n = p.start();
            p.bump();
            n.complete(p, NAME);
        } else {
            name(p, "the token kind");
        }
        p.expect(EQ, "expected `=` and a value for this theme token");
        while matches!(p.current(), COLOR | SLASH | INT | FLOAT | IDENT) {
            p.bump();
        }
        m.complete(p, THEME_ENTRY);
    });
    THEME_DECL
}

fn test_decl(p: &mut Parser) -> SyntaxKind {
    p.bump();
    if p.at(STRING_START) {
        string(p);
    } else {
        p.expected("expected the test's name in quotes, like `test \"adds a todo\"`");
    }
    block(p, "the `test`");
    TEST_DECL
}

// ---------------------------------------------------------------- §5 UI

/// `go Target(args)` and, maybe, `as .sheet`: shown another way than the
/// screen says.
fn go_rest(p: &mut Parser) {
    p.bump();
    screen_target(p, "`go`");
    if p.at_word("as") {
        p.bump();
        if matches!(p.current(), NEWLINE | R_BRACE | EOF) {
            p.expected(
                "expected how to show it after `as`: `.push`, `.modal`, `.fullScreen` or `.sheet`",
            );
        } else {
            expr(p);
        }
    }
}

fn ui_decl(p: &mut Parser) -> SyntaxKind {
    let kind = match p.current() {
        APP_KW => APP_DECL,
        SCREEN_KW => SCREEN_DECL,
        COMPONENT_KW => COMPONENT_DECL,
        GAME_KW => GAME_DECL,
        _ => WIDGET_DECL,
    };
    let keyword = p.nth_text(0);
    p.bump();
    let decl_name = p.nth_text(0);
    if !name(p, &format!("`{keyword}`")) {
        p.skip_line();
        return kind;
    }
    if p.at(L_PAREN) {
        param_list(p);
    }
    // `screen PickPayee returns Payee`: what it hands back.
    if kind == SCREEN_DECL && p.at_word("returns") {
        let r = p.start();
        p.bump();
        ty(p);
        r.complete(p, RET_TYPE);
    }
    braced(p, MEMBER_BLOCK, &format!("`{keyword} {decl_name}`"), member);
    kind
}

fn member(p: &mut Parser) {
    let m = p.start();
    // `secure stored state`: kept in the Keychain / Keystore. A contextual
    // word, so `secure` stays usable as a name.
    if p.at_word("secure") && !p.newline_before_nth(1) && matches!(p.nth(1), STORED_KW | STATE_KW) {
        let span = p.current_span();
        p.bump();
        if p.at(STATE_KW) {
            p.report(
                Diagnostic::error("E0133", "`secure` state must also be `stored`", span)
                    .with_label("only stored state is kept, so only stored state can be kept safe")
                    .with_fix(Fix::insert(
                        "write `secure stored state`",
                        span.end,
                        " stored",
                    )),
            );
        }
    }
    if !(p.at_word("start") || p.at_word("canvas")) && !foreign_keyword(p) {
        misspelled_keyword(p, MEMBER_KEYWORDS, true);
    }
    let kind = match p.current() {
        // `var name = ""` in a screen: a value that changes and redraws is
        // `state`. Read as one, so its uses don't fail too.
        VAR_KW if p.nth_at(1, IDENT) => {
            let span = p.current_span();
            p.report(
                Diagnostic::error(
                    "E0126",
                    "a screen's changing value is `state`, not `var`",
                    span,
                )
                .with_label("write `state` here")
                .with_note("the view redraws when a `state` changes")
                .with_fix(Fix {
                    title: "use `state`".into(),
                    confidence: twila_diagnostics::Confidence::High,
                    edits: vec![Edit {
                        span,
                        insert: "state".into(),
                    }],
                }),
            );
            p.bump();
            binding_rest(p, "state");
            STATE_DECL
        }
        STORED_KW | STATE_KW => {
            if p.eat(STORED_KW) && !p.at(STATE_KW) {
                p.expected("expected `state` after `stored`");
            }
            p.eat(STATE_KW);
            binding_rest(p, "state");
            STATE_DECL
        }
        DERIVED_KW => {
            p.bump();
            binding_rest(p, "derived");
            DERIVED_DECL
        }
        VIEW_KW => {
            p.bump();
            block(p, "the `view`");
            VIEW_DECL
        }
        ON_KW => {
            p.bump();
            let event = p.nth_text(0);
            if p.at(IDENT) || p.at(BACKGROUND_KW) {
                let n = p.start();
                p.bump();
                n.complete(p, NAME);
            } else {
                p.expected("expected an event after `on`, like `on appear` or `on tick(dt)`");
            }
            // `on change(query, app.filter)`: what it watches, as values.
            if p.at(L_PAREN) && event == "change" {
                arg_list(p);
            } else if p.at(L_PAREN) {
                let e = p.start();
                let open = p.current_span();
                p.bump();
                while p.at(IDENT) {
                    name(p, "");
                    if !p.eat(COMMA) {
                        break;
                    }
                }
                close(p, R_PAREN, open);
                e.complete(p, EVENT_PARAMS);
            }
            block(p, &format!("`on {event}`"));
            ON_DECL
        }
        FN_KW => fn_decl(p, true),
        LET_KW => binding_decl(p, LET_DECL),
        IDENT if p.at_word("start") && p.nth_at(1, IDENT) => {
            p.bump();
            screen_target(p, "`start`");
            START_DECL
        }
        IDENT if p.at_word("canvas") && p.nth_at(1, L_PAREN) => {
            p.bump();
            arg_list(p);
            CANVAS_DECL
        }
        _ => {
            // The word that's wrong, not the end of the line before it.
            let span = if matches!(p.current(), NEWLINE | EOF) {
                p.here()
            } else {
                p.current_span()
            };
            let mut d = Diagnostic::error(
                "E0126",
                "expected `state`, `derived`, `view`, `on` or `fn` here",
                span,
            )
            .with_label("found this instead");
            if p.at(TEST_KW) {
                d = Diagnostic::error("E0126", "a `test` goes outside, not in here", span)
                    .with_label("this is still inside the `{ }`")
                    .with_note("put tests at the bottom of the file, after the last `}`");
            } else if starts_expr(p.current()) {
                d = d.with_note(
                    "code that runs goes inside `on appear { }`, a `fn`, or a button's `{ }`",
                );
            }
            p.report(d);
            p.skip_line();
            ERROR
        }
    };
    m.complete(p, kind);
}

/// After `state` or `derived`: `name (: Type)? = value`.
fn binding_rest(p: &mut Parser, keyword: &str) {
    let n = p.nth_text(0);
    if !name(p, &format!("`{keyword}`")) {
        p.skip_line();
        return;
    }
    if p.eat(COLON) {
        ty(p);
    }
    if p.eat(EQ) {
        expr(p);
    } else {
        p.expected(format!(
            "expected `=` and a starting value for `{keyword} {n}`"
        ));
    }
}

fn screen_target(p: &mut Parser, after: &str) {
    let m = p.start();
    if p.at(IDENT) {
        type_path(p);
        if p.at(L_PAREN) {
            arg_list(p);
        }
    } else {
        p.expected(format!("expected the name of a screen after {after}"));
    }
    m.complete(p, SCREEN_TARGET);
}

// ---------------------------------------------------------------- §6 types

pub(crate) fn ty(p: &mut Parser) {
    if p.too_deep() {
        return;
    }
    let type_start = p.index();
    let lhs = match p.current() {
        FN_KW => {
            let m = p.start();
            p.bump();
            let open = p.current_span();
            if p.expect(
                L_PAREN,
                "expected `(` after `fn` in a function type, like `fn(Int) -> Bool`",
            ) {
                while !p.at(R_PAREN) && starts_type(p.current()) {
                    ty(p);
                    if !p.eat(COMMA) {
                        break;
                    }
                }
                close(p, R_PAREN, open);
            }
            fn_sig(p);
            m.complete(p, FN_TYPE)
        }
        // `(Int) -> Bool`, `() -> Int`: Swift's and Kotlin's function type.
        L_PAREN if arrow_type(p) => {
            let m = p.start();
            let open = p.current_span();
            p.report(
                Diagnostic::error("E0134", "a function's type starts with `fn`", open)
                    .with_label("`(...) -> ...` is a function type in Swift and Kotlin")
                    .with_note(
                        "in Twila it's `fn(Int) -> Bool`, or `fn()` for one that gives nothing",
                    )
                    .with_fix(Fix::insert("add `fn`", open.start, "fn")),
            );
            p.bump();
            while !p.at(R_PAREN) && starts_type(p.current()) {
                ty(p);
                if !p.eat(COMMA) {
                    break;
                }
            }
            close(p, R_PAREN, open);
            fn_sig(p);
            m.complete(p, FN_TYPE)
        }
        L_PAREN => {
            let m = p.start();
            let open = p.current_span();
            p.bump();
            ty(p);
            if p.at(COMMA) {
                let span = Span::new(open.start, p.current_span().end);
                p.report(
                    Diagnostic::error("E0128", "Twila has no tuple types", span)
                        .with_label("a type in `( )` can only hold one type")
                        .with_note("for a pair of numbers use `Point`; for anything else, a `type` with named fields"),
                );
                while p.eat(COMMA) {
                    ty(p);
                }
            }
            close(p, R_PAREN, open);
            m.complete(p, PAREN_TYPE)
        }
        IDENT => type_path(p),
        // `[Int]`, `[String: Int]`: Swift's list and map types.
        L_BRACK => {
            let m = p.start();
            let open = p.current_span();
            p.bump();
            let a = p.current_span().start;
            ty(p);
            let a = twila_type_name(p.between(a, p.prev_end()).trim());
            let b = if p.eat(COLON) {
                let b = p.current_span().start;
                ty(p);
                Some(twila_type_name(p.between(b, p.prev_end()).trim()))
            } else {
                None
            };
            let end = if p.at(R_BRACK) {
                p.current_span().end
            } else {
                p.prev_end()
            };
            p.eat(R_BRACK);
            let span = Span::new(open.start, end);
            let (message, twila) = match b {
                Some(b) => (
                    "Twila writes a map type as `Map<K, V>`",
                    format!("Map<{a}, {b}>"),
                ),
                None => (
                    "Twila writes a list type as `List<T>`",
                    format!("List<{a}>"),
                ),
            };
            p.report(
                Diagnostic::error("E0134", message, span)
                    .with_label("this is Swift's way")
                    .with_note("`[1, 2]` makes a list and `[\"a\": 1]` a map, but their types are `List<Int>` and `Map<String, Int>`")
                    .with_fix(Fix::replace(format!("use `{twila}`"), span, twila)),
            );
            m.complete(p, ERROR)
        }
        _ => {
            p.expected("expected a type here, like `Int` or `List<String>`");
            return;
        }
    };
    // `string[]`, `Int[]`: TypeScript's and Java's list type.
    let lhs = if p.at(L_BRACK) && p.nth_at(1, R_BRACK) && p.prev_end() == p.current_span().start {
        let start = p.span_at_index(type_start).start;
        let inner = twila_type_name(p.between(start, p.prev_end()));
        let span = Span::new(start, p.span_at_index(p.index() + 1).end);
        p.report(
            Diagnostic::error("E0134", "Twila writes a list type as `List<T>`", span)
                .with_label("`[]` after a type is TypeScript's and Java's")
                .with_fix(Fix::replace(
                    format!("use `List<{inner}>`"),
                    span,
                    format!("List<{inner}>"),
                )),
        );
        let m = lhs.precede(p);
        p.bump();
        p.bump();
        m.complete(p, ERROR)
    } else {
        lhs
    };
    if p.at(QUESTION) {
        let m = lhs.precede(p);
        p.bump();
        m.complete(p, OPTIONAL_TYPE);
    }
}

/// A type name as written in another language, in Twila's spelling where
/// it's plain which one is meant (`string` is `String`).
fn twila_type_name(name: &str) -> String {
    match name {
        "string" | "str" => "String",
        "boolean" | "bool" => "Bool",
        "int" | "Integer" | "Long" => "Int",
        "Double" | "double" | "float" => "Float",
        other => other,
    }
    .to_string()
}

fn starts_type(kind: SyntaxKind) -> bool {
    matches!(kind, IDENT | FN_KW | L_PAREN)
}

fn type_path(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    if p.at(IDENT) {
        name_ref(p);
        while p.at(DOT) && p.nth_at(1, IDENT) {
            p.bump();
            name_ref(p);
        }
    } else {
        p.expected("expected a type name");
    }
    if p.at(LT) {
        generic_args(p);
    }
    m.complete(p, PATH_TYPE)
}

fn generic_args(p: &mut Parser) {
    let m = p.start();
    p.bump();
    loop {
        ty(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT, "expected a `>` to close the type arguments");
    m.complete(p, GENERIC_ARGS);
}

// ---------------------------------------------------------------- §7 statements

/// `{ ... }` holding statements.
pub(crate) fn block(p: &mut Parser, what: &str) {
    braced(p, BLOCK, what, stmt);
}

/// A `{ ... }` node whose lines are parsed by `item`.
fn braced(p: &mut Parser, node: SyntaxKind, what: &str, item: impl FnMut(&mut Parser)) {
    let m = p.start();
    if !p.at(L_BRACE) {
        let at = p.prev_end();
        let line_ends = p.at(NEWLINE) || p.newline_before();
        if line_ends {
            // Probably just the `{` missing: report it, then read the
            // indented lines below as the block so they don't cascade.
            p.report(
                Diagnostic::error(
                    "E0126",
                    format!("expected `{{` to start {what}"),
                    Span::at(at),
                )
                .with_label("the `{` should go here")
                .with_fix(Fix::insert("add the `{`", at, " {").medium()),
            );
            p.eat(NEWLINE);
            lines_until_close(p, Span::at(at), what, false, item);
        } else {
            p.expected(format!("expected `{{` to start {what}"));
        }
        m.complete(p, node);
        return;
    }
    let open = p.current_span();
    p.bump();
    lines_until_close(p, open, what, false, item);
    m.complete(p, node);
}

/// The lines of a `{ ... }` after its `{`, up to and including the `}`.
fn lines_until_close(
    p: &mut Parser,
    open: Span,
    what: &str,
    arms: bool,
    mut item: impl FnMut(&mut Parser),
) {
    let saved = std::mem::replace(&mut p.in_arms, arms);
    p.block_names.insert(open.start, what.to_string());
    p.blocks.push(OpenBlock {
        span: open,
        what: what.to_string(),
    });
    loop {
        p.eat_newlines();
        match p.current() {
            R_BRACE => {
                p.bump();
                break;
            }
            EOF => {
                missing_close_at_eof(p);
                break;
            }
            kind if starts_declaration(kind) && p.at_line_start_column_zero() => {
                missing_close_before(p, what, open);
                break;
            }
            _ => {}
        }
        let before = p.index();
        item(p);
        if p.index() == before {
            // Nothing was consumed: skip the token so we always make progress.
            p.bump_error();
        }
        end_of_line(p);
    }
    p.blocks.pop();
    p.in_arms = saved;
}

/// E0124 at the end of the file, reported once. Brackets only say *that* a
/// `}` is missing; indentation says *where*. If some `}` is less indented
/// than the line that opened its block, it probably belongs to an outer
/// block, and the block it closed is the one missing its `}`.
fn missing_close_at_eof(p: &mut Parser) {
    if p.eof_reported {
        return;
    }
    p.eof_reported = true;
    if let Some(d) = misindented_close(p) {
        p.report(d);
        return;
    }
    let Some(inner) = p.blocks.last() else {
        return;
    };
    let line = p.line_of(inner.span.start) + 1;
    let mut insert = String::new();
    if !p.text.ends_with('\n') && !p.text.is_empty() {
        insert.push('\n');
    }
    for b in p.blocks.iter().rev() {
        insert.push_str(p.indent_of(b.span.start));
        insert.push_str("}\n");
    }
    let closers = p.blocks.len();
    let title = if closers == 1 {
        "add the `}`".to_string()
    } else {
        format!("add the {closers} missing `}}`s")
    };
    let d = Diagnostic::error(
        "E0124",
        format!(
            "expected a `}}` to close {} that starts on line {line}",
            inner.what
        ),
        inner.span,
    )
    .with_label("this `{` is never closed")
    .with_fix(Fix::insert(title, p.text.len() as u32, insert).medium());
    p.report(d);
}

/// A declaration at the start of a line ends any block left open above it.
fn missing_close_before(p: &mut Parser, what: &str, open: Span) {
    let at = p.current_span().start;
    let line = p.line_of(open.start) + 1;
    let indent = p.indent_of(open.start).to_string();
    p.report(
        Diagnostic::error(
            "E0124",
            format!("expected a `}}` to close {what} that starts on line {line}"),
            open,
        )
        .with_label("this `{` is never closed")
        .with_secondary(p.current_span(), "this starts a new declaration")
        .with_fix(Fix::insert("add the `}`", at, format!("{indent}}}\n\n")).medium()),
    );
}

fn starts_declaration(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        USE_KW
            | TYPE_KW
            | ENUM_KW
            | ENTITY_KW
            | INTERFACE_KW
            | EXTERN_KW
            | APP_KW
            | SCREEN_KW
            | COMPONENT_KW
            | GAME_KW
            | THEME_KW
            | TEST_KW
            | FN_KW
            | PUB_KW
    )
}

fn misindented_close(p: &Parser) -> Option<Diagnostic> {
    let mut stack: Vec<usize> = Vec::new();
    let mut i = 0;
    loop {
        match p.kind_at_index(i) {
            EOF => return None,
            L_BRACE => stack.push(i),
            R_BRACE => {
                let open = stack.pop()?;
                let open_span = p.span_at_index(open);
                let close_span = p.span_at_index(i);
                let open_indent = p.indent_of(open_span.start);
                let close_indent = p.indent_of(close_span.start);
                let close_line_start = p.text[..close_span.start as usize]
                    .rfind('\n')
                    .map_or(0, |i| i + 1);
                let first_on_line = p.text[close_line_start..close_span.start as usize]
                    .trim()
                    .is_empty();
                if first_on_line && close_indent.len() < open_indent.len() {
                    let what = p
                        .block_names
                        .get(&open_span.start)
                        .cloned()
                        .unwrap_or_else(|| "this block".to_string());
                    let line = p.line_of(open_span.start) + 1;
                    return Some(
                        Diagnostic::error(
                            "E0124",
                            format!("expected a `}}` to close {what} that starts on line {line}"),
                            open_span,
                        )
                        .with_label("this `{` is never closed")
                        .with_secondary(close_span, "this `}` is indented for an outer block")
                        .with_fix(
                            Fix::insert(
                                "add the `}`",
                                close_line_start as u32,
                                format!("{open_indent}}}\n"),
                            )
                            .medium(),
                        ),
                    );
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// After a statement, member or item: the line must end here.
fn end_of_line(p: &mut Parser) {
    match p.current() {
        NEWLINE | R_BRACE | EOF => {}
        _ if p.newline_before() => {}
        kind if starts_expr(kind) || starts_stmt_keyword(kind) => {
            let start = p.current_span().start;
            // `sheet Rates()`, `push Rates()`: how a screen comes up is the
            // screen's own to say.
            let before = p.span_at_index(p.index().saturating_sub(1));
            let word = p.between(before.start, before.end);
            if matches!(
                word,
                "sheet" | "modal" | "present" | "push" | "show" | "navigate"
            ) && kind == IDENT
                && p.nth_at(1, L_PAREN)
                && p.nth_text(0).starts_with(char::is_uppercase)
            {
                p.report(
                    Diagnostic::error("E0134", format!("Twila has no `{word}`: `go` opens every screen"), before)
                        .with_label("write `go`")
                        .with_note(
                            "the screen says how it comes up: `Screen(title: \"Rates\", presentation: .sheet)`, `.modal` or `.fullScreen`",
                        )
                        .with_fix(Fix::replace("use `go`", before, "go")),
                );
                return;
            }
            let gap = Span::new(p.prev_end(), start);
            let indent = p.indent_of(start).to_string();
            p.report(
                Diagnostic::error(
                    "E0127",
                    "two statements on one line",
                    Span::new(start, p.current_span().end),
                )
                .with_label("this starts a new statement")
                .with_note("Twila has no semicolons: each statement goes on its own line")
                .with_fix(Fix {
                    title: "move it to its own line".into(),
                    confidence: twila_diagnostics::Confidence::High,
                    edits: vec![Edit {
                        span: gap,
                        insert: format!("\n{indent}"),
                    }],
                }),
            );
        }
        _ => {
            p.expected("expected the end of the line");
            p.skip_line();
        }
    }
}

/// `throw .notFound`: a function fails with its own error. `throw` is a
/// contextual word, so it stays a name everywhere else (`throw = 3`,
/// `throw.speed`, `throw(ball)`).
fn at_throw(p: &Parser) -> bool {
    if !matches!(p.nth_text(0), "throw" | "raise") || p.newline_before_nth(1) {
        return false;
    }
    let next = p.nth(1);
    let touching = p.span_at_index(p.index() + 1).start == p.current_span().end;
    starts_expr(next) && next != MINUS && !(touching && matches!(next, DOT | L_PAREN | L_BRACK))
}

/// A `for` loop's name: `_` when the loop doesn't use it.
fn loop_name(p: &mut Parser) {
    if p.at(UNDERSCORE) {
        let m = p.start();
        p.bump();
        m.complete(p, NAME);
    } else {
        name(p, "`for`");
    }
}

fn starts_stmt_keyword(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        LET_KW
            | VAR_KW
            | FOR_KW
            | WHILE_KW
            | BREAK_KW
            | CONTINUE_KW
            | RETURN_KW
            | GO_KW
            | REPLACE_KW
            | BACK_KW
            | STATE_KW
            | STORED_KW
            | DERIVED_KW
            | VIEW_KW
            | ON_KW
            | FN_KW
    )
}

fn stray_closer(p: &mut Parser) {
    let span = p.current_span();
    let ch = p.nth_text(0).to_string();
    p.report(
        Diagnostic::error("E0125", format!("this `{ch}` doesn't close anything"), span)
            .with_label("there's no open bracket for it to close")
            .with_fix(Fix::remove(format!("remove the `{ch}`"), span).medium()),
    );
    p.bump_error();
}

pub(crate) fn stmt(p: &mut Parser) {
    if p.too_deep() {
        return;
    }
    let m = p.start();
    if foreign_statement(p) {
        m.complete(p, ERROR);
        return;
    }
    if !p.at_word("draw") && !foreign_keyword(p) && !misspelled_keyword(p, STMT_NAME_KEYWORDS, true)
    {
        misspelled_keyword(p, STMT_KEYWORDS, false);
    }
    let kind = match p.current() {
        IDENT if at_throw(p) => {
            // `raise` is Python's and Ruby's word for it.
            if p.nth_text(0) == "raise" {
                let span = p.current_span();
                p.report(
                    Diagnostic::error("E0134", "Twila writes `throw`, not `raise`", span)
                        .with_label("`raise` is Python's and Ruby's")
                        .with_fix(Fix::replace("use `throw`", span, "throw")),
                );
            }
            p.bump();
            expr(p);
            THROW_STMT
        }
        LET_KW => binding_decl(p, LET_DECL),
        VAR_KW => binding_decl(p, VAR_DECL),
        // `state x = 1` inside a `fn` or handler: a `var` lives there.
        STATE_KW if p.nth_at(1, IDENT) => {
            let span = p.current_span();
            p.report(
                Diagnostic::error("E0126", "`state` goes at the top of a screen or component, not in here", span)
                    .with_label("this is inside a block of code")
                    .with_note("a `var` keeps a value until the block ends; a `state` beside `view` keeps it while the screen shows")
                    .with_fix(Fix {
                        title: "use `var`".into(),
                        confidence: twila_diagnostics::Confidence::Medium,
                        edits: vec![Edit {
                            span,
                            insert: "var".into(),
                        }],
                    }),
            );
            p.read_as(VAR_KW);
            binding_decl(p, VAR_DECL)
        }
        FOR_KW => {
            p.bump();
            // `for (i, x) in items`: the names go without `( )`.
            let paren = p.at(L_PAREN).then(|| p.current_span());
            if let Some(open) = paren {
                let close = (1..8)
                    .map(|k| p.nth(k))
                    .position(|k| k == R_PAREN)
                    .map(|k| p.span_at_index(p.index() + k + 1));
                let mut d = Diagnostic::error(
                    "E0134",
                    "a `for` with two names writes them without `( )`",
                    open,
                )
                .with_label("`( )` here is Swift's and Rust's")
                .with_note("`for i, item in items` gives each place and item; `for key, value in map` each key and value");
                if let Some(close) = close {
                    d = d.with_fix(Fix {
                        title: "remove the `( )`".into(),
                        confidence: twila_diagnostics::Confidence::High,
                        edits: vec![
                            Edit {
                                span: open,
                                insert: String::new(),
                            },
                            Edit {
                                span: close,
                                insert: String::new(),
                            },
                        ],
                    });
                }
                p.report(d);
                p.bump_error();
            }
            loop_name(p);
            if p.at(COMMA) {
                p.bump();
                loop_name(p);
            }
            if paren.is_some() && p.at(R_PAREN) {
                p.bump_error();
            }
            p.expect(
                IN_KW,
                "expected `in` after the loop variable, like `for item in items`",
            );
            cond_expr(p);
            block(p, "the `for` loop");
            FOR_STMT
        }
        WHILE_KW => {
            p.bump();
            cond_expr(p);
            block(p, "the `while` loop");
            WHILE_STMT
        }
        BREAK_KW => {
            p.bump();
            BREAK_STMT
        }
        CONTINUE_KW => {
            p.bump();
            CONTINUE_STMT
        }
        RETURN_KW => {
            p.bump();
            if !matches!(p.current(), NEWLINE | R_BRACE | EOF) {
                expr(p);
            }
            RETURN_STMT
        }
        GO_KW => {
            go_rest(p);
            GO_STMT
        }
        REPLACE_KW => {
            p.bump();
            screen_target(p, "`replace`");
            REPLACE_STMT
        }
        BACK_KW => {
            p.bump();
            if p.at_word("to") {
                p.bump();
                type_path(p);
            } else if p.at_word("with") {
                // `back with payee`: the value the screen hands back.
                p.bump();
                if matches!(p.current(), NEWLINE | R_BRACE | EOF) {
                    p.expected("expected the value to hand back after `with`");
                } else {
                    expr(p);
                }
            }
            BACK_STMT
        }
        IDENT if p.at_word("draw") && matches!(p.nth(1), IDENT | SELF_KW | IT_KW | APP_KW) => {
            p.bump();
            expr(p);
            DRAW_STMT
        }
        // `try { ... } catch (e) { ... }`: Twila puts `catch` on the call.
        TRY_KW if p.nth_at(1, L_BRACE) => {
            let span = p.current_span();
            p.report(
                Diagnostic::error("E0134", "Twila has no `try { } catch` block", span)
                    .with_label("this wraps a block the way JavaScript, Kotlin and Dart do")
                    .with_note("put `catch` on the call that can fail: `let res = await api.get(url) catch e { ... }`; or write `try` before the call to pass the failure up"),
            );
            p.bump();
            block(p, "the `try`");
            if p.at(CATCH_KW) {
                p.bump();
                while !matches!(p.current(), L_BRACE | NEWLINE | EOF) {
                    p.bump();
                }
                if p.at(L_BRACE) {
                    block(p, "the `catch`");
                }
            }
            ERROR
        }
        R_PAREN | R_BRACK => {
            m.abandon(p);
            stray_closer(p);
            return;
        }
        L_BRACE => {
            let span = p.current_span();
            p.report(
                Diagnostic::error("E0126", "a `{ }` block can't stand on its own here", span)
                    .with_label("this block isn't attached to anything")
                    .with_note("blocks go after `if`, `for`, `on ...`, or a call like `Button(\"Save\") { ... }`"),
            );
            closure(p);
            ERROR
        }
        _ => {
            let start = p.current_span().start;
            let Some(_) = expr(p) else {
                m.abandon(p);
                p.skip_line();
                return;
            };
            if matches!(p.current(), EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ) {
                p.bump();
                expr(p);
                ASSIGN_STMT
            } else if p.at(PERCENT) && p.nth_at(1, EQ) {
                // `n %= 3`.
                let to = p.between(start, p.prev_end()).to_string();
                let op = Span::new(p.current_span().start, p.span_at_index(p.index() + 1).end);
                p.report(
                    Diagnostic::error("E0134", "Twila has no `%=`", op)
                        .with_label(format!("write `{to} = {to} % ...`"))
                        .with_fix(Fix::replace(
                            format!("use `= {to} %`"),
                            op,
                            format!("= {to} %"),
                        )),
                );
                p.bump();
                p.bump();
                expr(p);
                ASSIGN_STMT
            } else {
                EXPR_STMT
            }
        }
    };
    m.complete(p, kind);
}

// ---------------------------------------------------------------- §8 expressions

#[derive(Clone, Copy, Default)]
struct Restrictions {
    /// In an `if`/`while`/`for`/`match` head: `{` starts the body (rule D1).
    cond: bool,
}

pub(crate) fn expr(p: &mut Parser) -> Option<CompletedMarker> {
    expr_r(p, Restrictions::default())
}

fn cond_expr(p: &mut Parser) -> Option<CompletedMarker> {
    expr_r(p, Restrictions { cond: true })
}

fn expr_r(p: &mut Parser, r: Restrictions) -> Option<CompletedMarker> {
    if p.too_deep() {
        return None;
    }
    let start = p.current_span().start;
    let lhs = binary(p, 0, r)?;
    if p.at(QUESTION) && !p.newline_before() {
        return Some(ternary(p, lhs, start, r));
    }
    if p.at(CATCH_KW) {
        let m = lhs.precede(p);
        p.bump();
        // `catch (e) {`: the name goes without `( )`.
        if p.at(L_PAREN) && p.nth_at(1, IDENT) && p.nth_at(2, R_PAREN) {
            let open = p.current_span();
            let close = p.span_at_index(p.index() + 2);
            let e = p.nth_text(1);
            p.report(
                Diagnostic::error("E0134", "the name after `catch` goes without `( )`", open)
                    .with_label("`( )` here is JavaScript's and Dart's")
                    .with_note(
                        "`catch e { ... }`, or just `catch { ... }` when the block doesn't need it",
                    )
                    .with_fix(Fix::replace(
                        format!("write `catch {e}`"),
                        Span::new(open.start, close.end),
                        e,
                    )),
            );
            p.bump_error();
            name(p, "");
            p.bump_error();
        } else if p.at(IDENT) {
            name(p, "");
        }
        block(p, "the `catch`");
        return Some(m.complete(p, CATCH_EXPR));
    }
    Some(lhs)
}

/// E0134: `cond ? a : b`. Twila's `if` is a value: `if cond { a } else { b }`.
fn ternary(p: &mut Parser, lhs: CompletedMarker, start: u32, r: Restrictions) -> CompletedMarker {
    let text = p.text;
    let cond_end = p.prev_end();
    let q = p.current_span();
    let m = lhs.precede(p);
    p.bump();
    let a_start = p.current_span().start;
    binary(p, 0, r);
    let a_end = p.prev_end();
    let mut fix = None;
    if p.at(COLON) {
        p.bump();
        let b_start = p.current_span().start;
        binary(p, 0, r);
        let b_end = p.prev_end();
        // A missing part ends before it starts: nothing was read there.
        let part = |a: u32, b: u32| {
            text.get(a as usize..b as usize)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let (c, x, y) = (
            part(start, cond_end),
            part(a_start, a_end),
            part(b_start, b_end),
        );
        if !c.is_empty() && !x.is_empty() && !y.is_empty() {
            fix = Some(Fix {
                title: "write it as an `if`".into(),
                confidence: twila_diagnostics::Confidence::High,
                edits: vec![Edit {
                    span: Span::new(start, b_end),
                    insert: format!("if {c} {{ {x} }} else {{ {y} }}"),
                }],
            });
        }
    }
    let mut d = Diagnostic::error("E0134", "Twila has no `? :`", q)
        .with_label("this asks a question in another language's way")
        .with_note("`if` gives a value: `if count > 0 { \"some\" } else { \"none\" }`");
    if let Some(f) = fix {
        d = d.with_fix(f);
    }
    p.report(d);
    m.complete(p, ERROR)
}

/// Binding powers (left, right). Higher binds tighter.
fn infix_power(kind: SyntaxKind) -> Option<(u8, u8)> {
    Some(match kind {
        PIPE2 => (2, 3),
        AMP2 => (4, 5),
        EQ2 | BANG_EQ | LT | GT | LT_EQ | GT_EQ => (6, 7),
        QUESTION2 => (9, 8),
        DOT2 | DOT2_LT => (10, 11),
        PLUS | MINUS => (12, 13),
        STAR | SLASH | PERCENT => (14, 15),
        _ => return None,
    })
}

/// E0134: Python's `and` and `or` between two values. Reports it and reads
/// it as `&&` or `||`, so the rest is checked as usual.
fn word_operator(p: &mut Parser) {
    if !p.at(IDENT) || p.newline_before() || p.newline_before_nth(1) {
        return;
    }
    let word = p.nth_text(0);
    let (twila, kind) = match word {
        "and" => ("&&", AMP2),
        "or" => ("||", PIPE2),
        _ => return,
    };
    if !starts_operand(p, 1) {
        return;
    }
    let span = p.current_span();
    p.report(
        Diagnostic::error(
            "E0134",
            format!("Twila writes `{twila}`, not `{word}`"),
            span,
        )
        .with_label(format!("`{word}` is Python's"))
        .with_note("`&&` is and, `||` is or, `!` is not")
        .with_fix(Fix::replace(format!("use `{twila}`"), span, twila)),
    );
    p.read_as(kind);
}

/// The `n`th token starts a value: a name, a literal or `!`. Leaves out
/// what could also continue the value before it (`.`, `-`, `(`).
fn starts_operand(p: &Parser, n: usize) -> bool {
    matches!(
        p.nth(n),
        IDENT
            | INT
            | FLOAT
            | STRING_START
            | TRUE_KW
            | FALSE_KW
            | NONE_KW
            | SELF_KW
            | IT_KW
            | APP_KW
            | BANG
    )
}

fn is_comparison(kind: SyntaxKind) -> bool {
    matches!(kind, EQ2 | BANG_EQ | LT | GT | LT_EQ | GT_EQ)
}

fn binary(p: &mut Parser, min: u8, r: Restrictions) -> Option<CompletedMarker> {
    let mut lhs = prefix(p, r)?;
    let mut last_op: Option<SyntaxKind> = None;
    loop {
        word_operator(p);
        let op = p.current();
        // `a === b`, `a !== b`: `==` already compares values.
        if matches!(op, EQ2 | BANG_EQ)
            && p.nth_at(1, EQ)
            && p.current_span().end == p.span_at_index(p.index() + 1).start
        {
            let extra = p.span_at_index(p.index() + 1);
            let both = Span::new(p.current_span().start, extra.end);
            let (js, twila) = if op == EQ2 {
                ("===", "==")
            } else {
                ("!==", "!=")
            };
            p.report(
                Diagnostic::error("E0134", format!("Twila writes `{twila}`, not `{js}`"), both)
                    .with_label(format!("`{js}` is JavaScript's"))
                    .with_note(format!(
                        "`{twila}` compares values, and both sides must be the same type"
                    ))
                    .with_fix(Fix::replace(format!("use `{twila}`"), both, twila)),
            );
            let m = lhs.precede(p);
            p.bump();
            p.bump_error();
            let (_, rp) = infix_power(op).unwrap();
            binary(p, rp, r);
            lhs = m.complete(p, BIN_EXPR);
            last_op = Some(op);
            continue;
        }
        // `n %= 3`: the statement says what Twila writes.
        if op == PERCENT && p.nth_at(1, EQ) {
            break;
        }
        // `count++`: Twila adds with `+= 1`.
        if matches!(op, PLUS | MINUS)
            && p.nth_at(1, op)
            && matches!(p.nth(2), NEWLINE | R_BRACE | EOF)
            && p.current_span().end == p.span_at_index(p.index() + 1).start
        {
            let span = Span::new(p.current_span().start, p.span_at_index(p.index() + 1).end);
            let sign = if op == PLUS { "+" } else { "-" };
            p.report(
                Diagnostic::error("E0134", format!("Twila has no `{sign}{sign}`"), span)
                    .with_label(format!("write `{sign}= 1`"))
                    .with_fix(Fix {
                        title: format!("use `{sign}= 1`"),
                        confidence: twila_diagnostics::Confidence::High,
                        edits: vec![Edit {
                            span: Span::new(p.prev_end(), span.end),
                            insert: format!(" {sign}= 1"),
                        }],
                    }),
            );
            let e = lhs.precede(p);
            p.bump();
            p.bump();
            lhs = e.complete(p, ERROR);
            break;
        }
        let Some((l, rp)) = infix_power(op) else {
            break;
        };
        if l < min {
            break;
        }
        // Comparisons and ranges don't chain.
        if let Some(prev) = last_op {
            let both_cmp = is_comparison(prev) && is_comparison(op);
            let both_range = matches!(prev, DOT2 | DOT2_LT) && matches!(op, DOT2 | DOT2_LT);
            if both_cmp || both_range {
                let span = p.current_span();
                p.report(
                    Diagnostic::error(
                        "E0126",
                        if both_cmp {
                            "comparisons can't be chained"
                        } else {
                            "ranges can't be chained"
                        },
                        span,
                    )
                    .with_label("this compares the result of the comparison before it")
                    .with_note("join two comparisons with `&&`, like `0 < x && x < 10`"),
                );
            }
        }
        let kind = if matches!(op, DOT2 | DOT2_LT) {
            RANGE_EXPR
        } else {
            BIN_EXPR
        };
        let m = lhs.precede(p);
        p.bump();
        if binary(p, rp, r).is_none() {
            // `prefix` reported the missing operand.
        }
        lhs = m.complete(p, kind);
        last_op = Some(op);
    }
    Some(lhs)
}

fn prefix(p: &mut Parser, r: Restrictions) -> Option<CompletedMarker> {
    if p.too_deep() {
        return None;
    }
    // `not done`: Python's `!`.
    if p.at_word("not") && !p.newline_before_nth(1) && starts_operand(p, 1) {
        let span = p.current_span();
        let next = p.span_at_index(p.index() + 1).start;
        p.report(
            Diagnostic::error("E0134", "Twila writes `!`, not `not`", span)
                .with_label("`not` is Python's")
                .with_note("`&&` is and, `||` is or, `!` is not")
                .with_fix(Fix::replace("use `!`", Span::new(span.start, next), "!")),
        );
        p.read_as(BANG);
    }
    if matches!(p.current(), BANG | MINUS | TRY_KW | AWAIT_KW) {
        let m = p.start();
        let waits = p.at(AWAIT_KW);
        p.bump();
        if waits && p.at(GO_KW) {
            // `await go PickPayee()`: what the screen hands back.
            let g = p.start();
            go_rest(p);
            g.complete(p, GO_STMT);
        } else {
            prefix(p, r);
        }
        return Some(m.complete(p, PREFIX_EXPR));
    }
    postfix(p, r)
}

fn postfix(p: &mut Parser, r: Restrictions) -> Option<CompletedMarker> {
    let mut lhs = primary(p)?;
    loop {
        lhs = match p.current() {
            DOT | QUESTION_DOT if is_name_like(p.nth(1)) => {
                let m = lhs.precede(p);
                p.bump();
                name_ref(p);
                m.complete(p, FIELD_EXPR)
            }
            L_PAREN => {
                let m = lhs.precede(p);
                let callee = p.last_name;
                arg_list(p);
                if p.at(L_BRACE) && trailing_allowed(p, r) {
                    p.last_name = callee;
                    closure(p);
                }
                m.complete(p, CALL_EXPR)
            }
            LT if looks_like_generic_call(p) => {
                let m = lhs.precede(p);
                generic_args(p);
                arg_list(p);
                if p.at(L_BRACE) && trailing_allowed(p, r) {
                    closure(p);
                }
                m.complete(p, CALL_EXPR)
            }
            L_BRACK => {
                let m = lhs.precede(p);
                let open = p.current_span();
                p.bump();
                let saved = std::mem::replace(&mut p.in_arms, false);
                expr(p);
                p.in_arms = saved;
                close(p, R_BRACK, open);
                m.complete(p, INDEX_EXPR)
            }
            L_BRACE if trailing_allowed(p, r) => {
                let m = lhs.precede(p);
                closure(p);
                m.complete(p, CALL_EXPR)
            }
            // `name!`: Swift and Kotlin force a value out of an optional.
            BANG if p.prev_end() == p.current_span().start && !matches!(p.nth(1), EQ) => {
                let span = p.current_span();
                p.report(
                    Diagnostic::error("E0134", "Twila has no `!` after a value", span)
                        .with_label("this would force a value out of an optional")
                        .with_note("an optional is checked, not forced: `if let x = value { ... }`, or `value ?? fallback`"),
                );
                let m = lhs.precede(p);
                p.bump();
                m.complete(p, ERROR)
            }
            // D7: a line starting with `.name` continues the chain.
            NEWLINE
                if !p.in_arms
                    && !r.cond
                    && matches!(p.nth(1), DOT | QUESTION_DOT)
                    && is_name_like(p.nth(2)) =>
            {
                p.bump();
                continue;
            }
            _ => break,
        };
    }
    Some(lhs)
}

/// D1: in a condition, `{` is the body unless another `{` follows its `}`.
fn trailing_allowed(p: &Parser, r: Restrictions) -> bool {
    if !r.cond {
        return true;
    }
    match p.matching_brace(p.index()) {
        Some(close) => p.kind_at_index(close + 1) == L_BRACE,
        None => false,
    }
}

/// D2: `<` starts type arguments only if `< types >` is followed by `(`.
fn looks_like_generic_call(p: &Parser) -> bool {
    let mut i = p.index() + 1;
    let mut depth = 1usize;
    loop {
        match p.kind_at_index(i) {
            LT => depth += 1,
            GT => {
                depth -= 1;
                if depth == 0 {
                    return p.kind_at_index(i + 1) == L_PAREN;
                }
            }
            IDENT | DOT | COMMA | QUESTION | FN_KW | L_PAREN | R_PAREN | THIN_ARROW | BANG
            | ASYNC_KW => {}
            _ => return false,
        }
        i += 1;
    }
}

fn primary(p: &mut Parser) -> Option<CompletedMarker> {
    if let Some(done) = foreign_primary(p) {
        return done;
    }
    let m = p.start();
    let kind = match p.current() {
        INT | FLOAT | TRUE_KW | FALSE_KW | NONE_KW => {
            p.bump();
            other_base(p);
            LITERAL
        }
        STRING_START => {
            m.abandon(p);
            return Some(string(p));
        }
        IDENT | SELF_KW | APP_KW | IT_KW => {
            p.bump();
            NAME_REF
        }
        DOT if is_name_like(p.nth(1)) => {
            p.bump();
            name_ref(p);
            IMPLICIT_MEMBER
        }
        DOT if p.nth_at(1, INT) => {
            let at = p.current_span().start;
            let digits = p.nth_text(1).to_string();
            p.report(
                Diagnostic::error(
                    "E0129",
                    "a number needs a digit before the `.`",
                    Span::new(at, at + 1 + digits.len() as u32),
                )
                .with_label(format!("write this as `0.{digits}`"))
                .with_fix(Fix::insert("add the leading zero", at, "0")),
            );
            p.bump();
            p.bump();
            LITERAL
        }
        DOLLAR => {
            p.bump();
            if matches!(p.current(), IDENT | APP_KW | SELF_KW) {
                // A place: `$draft`, `$todo.done`, `$app.cards[i].frozen`.
                let mut lhs = {
                    let n = p.start();
                    p.bump();
                    n.complete(p, NAME_REF)
                };
                loop {
                    lhs = match p.current() {
                        DOT if is_name_like(p.nth(1)) => {
                            let f = lhs.precede(p);
                            p.bump();
                            name_ref(p);
                            f.complete(p, FIELD_EXPR)
                        }
                        L_BRACK => {
                            let ix = lhs.precede(p);
                            let open = p.current_span();
                            p.bump();
                            let saved = std::mem::replace(&mut p.in_arms, false);
                            expr(p);
                            p.in_arms = saved;
                            close(p, R_BRACK, open);
                            ix.complete(p, INDEX_EXPR)
                        }
                        _ => break,
                    };
                }
            } else {
                p.expected("expected a name after `$`, like `$draft`");
            }
            BINDING
        }
        // `color: #FF0000`: colors are the theme's, so dark mode can change them.
        COLOR => {
            let span = p.current_span();
            let hex = p.nth_text(0).to_string();
            let mut d = Diagnostic::error("E0134", "colors are named in the theme", span)
                .with_label("a color can't be written here")
                .with_note(format!(
                    "add `color brand = {hex}` (or `{hex} / #lighter` for dark mode) to `theme {{ }}`, then write `.brand`"
                ));
            if let Some([r, g, b]) = rgb(&hex) {
                let made = format!("Color.rgb(red: {r}, green: {g}, blue: {b})");
                d = d.with_fix(
                    Fix::replace(format!("use `{made}`, the same in dark mode"), span, made)
                        .medium(),
                );
            }
            p.report(d);
            p.bump();
            ERROR
        }
        L_PAREN => paren_or_point(p),
        L_BRACK => list_or_map(p),
        IF_KW => if_expr(p),
        MATCH_KW => match_expr(p),
        BACKGROUND_KW => {
            p.bump();
            block(p, "the `background` block");
            BACKGROUND_EXPR
        }
        FAIL_KW => {
            p.bump();
            if p.at(L_PAREN) {
                arg_list(p);
            } else {
                p.expected("expected `(` and a reason after `fail`, like `fail(\"no items\")`");
            }
            FAIL_EXPR
        }
        L_BRACE => {
            m.abandon(p);
            return Some(closure(p));
        }
        // `screen.tap(...)` after `let screen = ...`, already reported.
        k if k.is_keyword()
            && matches!(p.nth(1), DOT | QUESTION_DOT)
            && p.keyword_names.iter().any(|w| w == p.nth_text(0)) =>
        {
            p.bump();
            NAME_REF
        }
        _ => {
            m.abandon(p);
            let message = match p.current() {
                NEWLINE | EOF => "expected a value before the end of the line",
                _ => "expected a value here",
            };
            p.expected(message);
            return None;
        }
    };
    Some(m.complete(p, kind))
}

/// E0134 for a value written another language's way: `new User(...)`,
/// `f"..."`, `$0`, `(x) => x * 2` and `x => x * 2`. `Some` when this
/// parsed it (`None` inside when nothing was left to read).
fn foreign_primary(p: &mut Parser) -> Option<Option<CompletedMarker>> {
    let adjacent = |p: &Parser| p.current_span().end == p.span_at_index(p.index() + 1).start;
    let span = p.current_span();
    let next_start = p.span_at_index(p.index() + 1).start;
    // `new User(name: "Ama")`: a type is called like a function.
    if p.at_word("new")
        && p.nth_at(1, IDENT)
        && !p.newline_before_nth(1)
        && p.nth_text(1).starts_with(|c: char| c.is_uppercase())
    {
        p.report(
            Diagnostic::error("E0134", "Twila has no `new`", span)
                .with_label("`new` is how other languages make a value")
                .with_note("call the type like a function: `User(name: \"Ama\")`")
                .with_fix(Fix::remove(
                    "remove `new`",
                    Span::new(span.start, next_start),
                )),
        );
        p.bump_error();
        return Some(primary(p));
    }
    // `f"Hi {name}"`: every Twila string can hold `{ }`.
    if p.at(IDENT) && matches!(p.nth_text(0), "f" | "s") && p.nth_at(1, STRING_START) && adjacent(p)
    {
        let word = p.nth_text(0);
        p.report(
            Diagnostic::error(
                "E0134",
                format!("Twila text needs no `{word}` in front"),
                span,
            )
            .with_label("every string can hold values in `{ }`")
            .with_note("write `\"Hi {name}\"`")
            .with_fix(Fix::remove(format!("remove `{word}`"), span)),
        );
        p.bump_error();
        return Some(primary(p));
    }
    // `$0`: Swift's first closure parameter.
    if p.at(DOLLAR) && p.nth_at(1, INT) && adjacent(p) {
        let digits = p.nth_text(1);
        let both = Span::new(span.start, p.span_at_index(p.index() + 1).end);
        let mut d = Diagnostic::error("E0134", format!("Twila has no `${digits}`"), both);
        d = if digits == "0" {
            d.with_label("`$0` is Swift's")
                .with_note("a block with one parameter calls it `it`: `items.filter { it > 1 }`")
                .with_fix(Fix::replace("use `it`", both, "it"))
        } else {
            d.with_label("`$1` is Swift's")
                .with_note("name a block's parameters before `in`: `{ a, b in a + b }`")
        };
        p.report(d);
        let m = p.start();
        p.bump();
        p.bump();
        return Some(Some(m.complete(p, ERROR)));
    }
    // `(x) => x * 2`, `() => save()`, `x => x * 2`: a block in Twila.
    if !p.in_arms {
        let params = arrow_params(p)?;
        let names: Vec<&str> = params.iter().map(|&i| p.nth_text(i)).collect();
        let names = names.join(", ");
        let arrow = (0..).find(|&i| p.nth_at(i, FAT_ARROW)).unwrap_or_default();
        let start_index = p.index();
        let m = p.start();
        for _ in 0..=arrow {
            p.bump();
        }
        let head = if names.is_empty() {
            String::new()
        } else {
            format!(" {names} in")
        };
        let mut d = Diagnostic::error("E0134", "Twila writes a function as a `{ }` block", span)
            .with_label("`=>` makes a function in JavaScript")
            .with_note("a block takes its parameters before `in`: `{ x in x * 2 }`, or `it` for one: `{ it * 2 }`");
        if p.at(L_BRACE) {
            let open = p.current_span();
            d = d.with_fix(Fix::replace(
                "write it as a block",
                Span::new(span.start, open.end),
                format!("{{{head}"),
            ));
            p.report(d);
            closure(p);
        } else {
            let body_start = p.current_span().start;
            binary(p, 0, Restrictions::default());
            let body_end = p.prev_end();
            let body = p.between(body_start, body_end).to_string();
            // `items.map((x) => x * 2)`: the only argument, so it goes
            // after the call: `items.map { x in x * 2 }`.
            let before = start_index.checked_sub(1).map(|i| p.kind_at_index(i));
            let only_arg = before == Some(L_PAREN)
                && start_index >= 2
                && p.kind_at_index(start_index - 2) == IDENT
                && p.at(R_PAREN);
            if !body.is_empty() && only_arg {
                let open = p.span_at_index(start_index - 1);
                d = d.with_fix(Fix::replace(
                    "write it as a block after the call",
                    Span::new(open.start, p.current_span().end),
                    format!(" {{{head} {body} }}"),
                ));
            } else if !body.is_empty() {
                d = d.with_fix(Fix::replace(
                    "write it as a block",
                    Span::new(span.start, body_end),
                    format!("{{{head} {body} }}"),
                ));
            }
            p.report(d);
        }
        return Some(Some(m.complete(p, ERROR)));
    }
    None
}

/// At `(a, b) =>` or `a =>`: the token offsets of the parameter names.
fn arrow_params(p: &Parser) -> Option<Vec<usize>> {
    if p.at(IDENT) && p.nth_at(1, FAT_ARROW) {
        return Some(vec![0]);
    }
    if !p.at(L_PAREN) {
        return None;
    }
    let mut names = Vec::new();
    let mut i = 1;
    loop {
        match p.peek(i) {
            IDENT => names.push(i),
            // `(x: Int) =>`: skip the type.
            COLON => {
                i += 1;
                while !matches!(p.peek(i), COMMA | R_PAREN | NEWLINE | EOF) {
                    i += 1;
                }
                continue;
            }
            COMMA => {}
            R_PAREN => break,
            _ => return None,
        }
        i += 1;
    }
    p.nth_at(i + 1, FAT_ARROW).then_some(names)
}

fn string(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump(); // STRING_START
    loop {
        match p.current() {
            STRING_TEXT => p.bump(),
            INTERP_START => {
                let i = p.start();
                p.bump();
                let saved = std::mem::replace(&mut p.in_arms, false);
                if !p.at(INTERP_END) {
                    expr(p);
                }
                p.in_arms = saved;
                if !p.eat(INTERP_END) && !matches!(p.current(), STRING_END | NEWLINE | EOF) {
                    p.expected("expected a `}` to end the value inside the text");
                    let e = p.start();
                    while !matches!(p.current(), INTERP_END | STRING_END | NEWLINE | EOF) {
                        p.bump();
                    }
                    e.complete(p, ERROR);
                    p.eat(INTERP_END);
                }
                i.complete(p, INTERP);
            }
            STRING_END => {
                p.bump();
                break;
            }
            // Unterminated: the lexer already reported it.
            _ => break,
        }
    }
    m.complete(p, STRING)
}

/// `(e)`, a point `(x, y)`, or a tuple (E0128).
fn paren_or_point(p: &mut Parser) -> SyntaxKind {
    let open = p.current_span();
    p.bump();
    let saved = std::mem::replace(&mut p.in_arms, false);
    expr(p);
    let mut count = 1;
    while p.at(COMMA) {
        p.bump();
        if p.at(R_PAREN) {
            count += 1; // a trailing comma makes it tuple-like
            break;
        }
        expr(p);
        count += 1;
    }
    p.in_arms = saved;
    if count > 2 {
        let span = Span::new(open.start, p.current_span().end);
        p.report(
            Diagnostic::error("E0128", "Twila has no tuples", span)
                .with_label(format!("this groups {count} values"))
                .with_note(
                    "`(x, y)` makes a `Point`; for more values, use a `type` with named fields",
                ),
        );
    }
    close(p, R_PAREN, open);
    if count == 1 { PAREN_EXPR } else { POINT_LIT }
}

fn list_or_map(p: &mut Parser) -> SyntaxKind {
    let open = p.current_span();
    p.bump();
    let saved = std::mem::replace(&mut p.in_arms, false);
    let kind = if p.at(COLON) && p.nth_at(1, R_BRACK) {
        p.bump();
        MAP_LIT
    } else if p.at(R_BRACK) {
        LIST_LIT
    } else {
        let first = expr(p);
        if p.at(COLON) {
            if let Some(first) = first {
                let e = first.precede(p);
                p.bump();
                expr(p);
                e.complete(p, MAP_ENTRY);
            }
            while p.eat(COMMA) && !p.at(R_BRACK) {
                let e = p.start();
                expr(p);
                p.expect(COLON, "expected `:` between the key and the value");
                expr(p);
                e.complete(p, MAP_ENTRY);
            }
            MAP_LIT
        } else {
            while (p.eat(COMMA) || missing_comma(p)) && !p.at(R_BRACK) {
                expr(p);
            }
            LIST_LIT
        }
    };
    p.in_arms = saved;
    close(p, R_BRACK, open);
    kind
}

/// The parts of `#E4572E` or `#E52`; `None` for one with its own opacity,
/// which `Color.rgb` can't say.
fn rgb(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?;
    let part = |i: usize| match digits.len() {
        3 => u8::from_str_radix(&digits.get(i..i + 1)?.repeat(2), 16).ok(),
        6 => u8::from_str_radix(digits.get(i * 2..i * 2 + 2)?, 16).ok(),
        _ => None,
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// Two items of a list with no comma between them, on one line or two:
/// reports it, and the list goes on.
fn missing_comma(p: &mut Parser) -> bool {
    // The next line may be past a list that's never closed: only another
    // of the same (`Person(...)` after `Person(...)`, text after text) is
    // surely its next item.
    let item = match p.current() {
        STRING_START | INT | FLOAT => true,
        IDENT => p.nth_at(1, L_PAREN) && p.nth_text(0).starts_with(char::is_uppercase),
        _ => false,
    };
    if !item {
        return false;
    }
    let at = p.prev_end();
    p.report(
        Diagnostic::error("E0126", "expected a `,` between these items", Span::at(at))
            .with_label("add a `,` here")
            .with_fix(Fix::insert("add the `,`", at, ",").medium()),
    );
    true
}

/// Consumes a closing `)` or `]`, or reports E0124 with a fix.
fn close(p: &mut Parser, kind: SyntaxKind, open: Span) {
    if p.eat(kind) {
        return;
    }
    let (ch, name) = if kind == R_PAREN {
        (")", "(")
    } else {
        ("]", "[")
    };
    let line = p.line_of(open.start) + 1;
    let at = p.prev_end();
    p.report(
        Diagnostic::error(
            "E0124",
            format!("expected a `{ch}` to close the `{name}` on line {line}"),
            Span::at(at),
        )
        .with_label(format!("the `{ch}` should go here"))
        .with_secondary(open, "opened here")
        .with_fix(Fix::insert(format!("add the `{ch}`"), at, ch).medium()),
    );
}

pub(crate) fn arg_list(p: &mut Parser) {
    let m = p.start();
    let open = p.current_span();
    p.bump();
    let saved = std::mem::replace(&mut p.in_arms, false);
    while !matches!(p.current(), R_PAREN | EOF | NEWLINE | R_BRACE) {
        let a = p.start();
        if is_name_like(p.current()) && p.nth_at(1, COLON) {
            let n = p.start();
            p.bump();
            n.complete(p, NAME);
            p.bump();
        }
        if expr(p).is_none() {
            a.abandon(p);
            break;
        }
        a.complete(p, ARG);
        if p.eat(COMMA) {
            continue;
        }
        if matches!(p.current(), R_PAREN | EOF | NEWLINE | R_BRACE) || p.newline_before() {
            break;
        }
        // Two arguments with no comma between them.
        let at = p.prev_end();
        p.report(
            Diagnostic::error(
                "E0126",
                "expected a `,` between these arguments",
                Span::at(at),
            )
            .with_label("add a `,` here")
            .with_fix(Fix::insert("add the `,`", at, ",").medium()),
        );
    }
    p.in_arms = saved;
    close(p, R_PAREN, open);
    m.complete(p, ARG_LIST);
}

/// `{ params in ... }` or a plain trailing block.
fn closure(p: &mut Parser) -> CompletedMarker {
    let what = match p.last_name {
        "" => "this block".to_string(),
        name => format!("the `{name}` block"),
    };
    let m = p.start();
    let open = p.current_span();
    p.bump();
    // `{ x -> x * 2 }`: Kotlin's arrow where Twila writes `in`.
    let mut i = 0;
    while (p.peek(i) == IDENT) && (p.peek(i + 1) == COMMA) {
        i += 2;
    }
    if (p.peek(i) == IDENT) && (p.peek(i + 1) == THIN_ARROW) {
        let arrow = p.span_at_index(p.index() + i + 1);
        p.report(
            Diagnostic::error(
                "E0134",
                "a block's parameters end with `in`, not `->`",
                arrow,
            )
            .with_label("`->` is Kotlin's")
            .with_note("`{ x in x * 2 }`, or `it` for one parameter: `{ it * 2 }`")
            .with_fix(Fix::replace("use `in`", arrow, "in")),
        );
        let at = p.index() + i + 1;
        p.read_as_at(at, IN_KW);
    }
    if closure_params_ahead(p) {
        let params = p.start();
        loop {
            let param = p.start();
            p.eat(DOLLAR);
            name(p, "");
            param.complete(p, CLOSURE_PARAM);
            if !p.eat(COMMA) {
                break;
            }
        }
        p.bump(); // in
        params.complete(p, CLOSURE_PARAMS);
    }
    lines_until_close(p, open, &what, false, stmt);
    m.complete(p, CLOSURE)
}

fn closure_params_ahead(p: &Parser) -> bool {
    let mut i = p.index();
    loop {
        if p.kind_at_index(i) == DOLLAR {
            i += 1;
        }
        if p.kind_at_index(i) != IDENT {
            return false;
        }
        i += 1;
        match p.kind_at_index(i) {
            COMMA => i += 1,
            IN_KW => return true,
            _ => return false,
        }
    }
}

fn if_expr(p: &mut Parser) -> SyntaxKind {
    p.bump();
    if_rest(p)
}

/// An `if` after its keyword: the condition, the block and any `else`.
fn if_rest(p: &mut Parser) -> SyntaxKind {
    if p.at(LET_KW) && matches!(p.nth(1), DOT | STRING_START) {
        // `if let .loaded(feed) = state`: one `match` arm.
        let c = p.start();
        p.bump();
        pattern(p);
        p.expect(
            EQ,
            "expected `=` and the value to match, like `if let .loaded(feed) = state`",
        );
        cond_expr(p);
        c.complete(p, CONDITION);
    } else if p.at(LET_KW) {
        let c = p.start();
        p.bump();
        name(p, "`if let`");
        p.expect(
            EQ,
            "expected `=` and an optional value, like `if let e = user.email`",
        );
        cond_expr(p);
        c.complete(p, CONDITION);
    } else {
        cond_expr(p);
    }
    block(p, "the `if`");
    if p.at(ELSE_KW) {
        let e = p.start();
        p.bump();
        if p.at(IF_KW) {
            let nested = p.start();
            let kind = if_expr(p);
            nested.complete(p, kind);
        } else {
            block(p, "the `else`");
        }
        e.complete(p, ELSE_BRANCH);
    } else if matches!(p.nth_text(0), "elif" | "elsif" | "elseif") && p.at(IDENT) {
        // Python's `elif`, Ruby's `elsif`: Twila writes `else if`.
        let span = p.current_span();
        let word = p.nth_text(0);
        p.report(
            Diagnostic::error(
                "E0134",
                format!("Twila writes `else if`, not `{word}`"),
                span,
            )
            .with_label(format!(
                "`{word}` is {}",
                match word {
                    "elif" => "Python's",
                    "elsif" => "Ruby's",
                    _ => "PHP's",
                }
            ))
            .with_fix(Fix::replace("use `else if`", span, "else if")),
        );
        let e = p.start();
        p.read_as(ELSE_KW);
        p.bump();
        let nested = p.start();
        let kind = if_rest(p);
        nested.complete(p, kind);
        e.complete(p, ELSE_BRANCH);
    }
    IF_EXPR
}

fn match_expr(p: &mut Parser) -> SyntaxKind {
    p.bump();
    cond_expr(p);
    if !p.at(L_BRACE) {
        let at = p.prev_end();
        if p.at(NEWLINE) || p.newline_before() {
            p.report(
                Diagnostic::error(
                    "E0126",
                    "expected `{` and the cases of the `match`",
                    Span::at(at),
                )
                .with_label("the `{` should go here")
                .with_fix(Fix::insert("add the `{`", at, " {").medium()),
            );
            p.eat(NEWLINE);
            lines_until_close(p, Span::at(at), "the `match`", true, arm);
        } else {
            p.expected("expected `{` and the cases of the `match`");
        }
        return MATCH_EXPR;
    }
    let open = p.current_span();
    p.bump();
    lines_until_close(p, open, "the `match`", true, arm);
    MATCH_EXPR
}

fn arm(p: &mut Parser) {
    let m = p.start();
    foreign_arm_start(p);
    pattern(p);
    while p.eat(COMMA) {
        pattern(p);
    }
    // `case .a:` and `default:` were reported by `foreign_arm_start`;
    // Kotlin's `.a -> 1` is reported here. Read either as `=>`.
    if p.at(THIN_ARROW) && !p.error_on_this_line() {
        let span = p.current_span();
        p.report(
            Diagnostic::error("E0134", "a `match` arm uses `=>`, not `->`", span)
                .with_label("`->` is how Kotlin's `when` writes it")
                .with_note("`->` gives a function's result type; `=>` leads to what an arm does")
                .with_fix(Fix::replace("use `=>`", span, "=>")),
        );
    }
    if matches!(p.current(), COLON | THIN_ARROW) && p.error_on_this_line() {
        p.read_as(FAT_ARROW);
    }
    if !p.expect(
        FAT_ARROW,
        "expected `=>` after the pattern, like `.idle => Spinner()`",
    ) {
        p.skip_line();
        m.complete(p, MATCH_ARM);
        return;
    }
    if p.at(L_BRACE) {
        block(p, "this case");
    } else {
        stmt(p);
    }
    m.complete(p, MATCH_ARM);
}

/// E0134: an arm written the way `switch` writes it: `case .idle:`,
/// `default:`, `default =>`, or Kotlin's `else ->`. Reports it with the fix
/// and reads it as Twila's, so the arm still parses.
fn foreign_arm_start(p: &mut Parser) {
    let colon = || {
        let mut depth = 0usize;
        let mut i = 1;
        loop {
            match p.peek(i) {
                L_PAREN | L_BRACK => depth += 1,
                R_PAREN | R_BRACK => depth = depth.saturating_sub(1),
                COLON if depth == 0 => return Some(p.span_at_index(p.index() + i)),
                FAT_ARROW | THIN_ARROW | NEWLINE | EOF | L_BRACE => return None,
                _ => {}
            }
            i += 1;
        }
    };
    let arrow_edit = |sep: Option<Span>, arrow: Option<Span>| -> Vec<Edit> {
        match (sep, arrow) {
            (Some(c), _) => vec![Edit {
                span: c,
                insert: " =>".into(),
            }],
            (None, Some(a)) => vec![Edit {
                span: a,
                insert: "=>".into(),
            }],
            _ => vec![],
        }
    };
    let span = p.current_span();
    if p.at_word("case") && !p.newline_before_nth(1) && !p.nth_at(1, FAT_ARROW) {
        let sep = colon();
        let next = p.span_at_index(p.index() + 1).start;
        let mut edits = vec![Edit {
            span: Span::new(span.start, next),
            insert: String::new(),
        }];
        edits.extend(arrow_edit(sep, None));
        p.report(
            Diagnostic::error("E0134", "a `match` arm doesn't start with `case`", span)
                .with_label("`case` is how `switch` writes it")
                .with_note("each arm is a pattern, `=>`, and what to do: `.idle => Spinner()`")
                .with_fix(Fix {
                    title: "write it as a `match` arm".into(),
                    confidence: twila_diagnostics::Confidence::High,
                    edits,
                }),
        );
        p.bump_error();
        return;
    }
    let default = p.at_word("default") || p.at(ELSE_KW);
    if default && matches!(p.nth(1), COLON | FAT_ARROW | THIN_ARROW) {
        let word = p.nth_text(0);
        let next = p.span_at_index(p.index() + 1);
        let mut edits = vec![Edit {
            span,
            insert: "_".into(),
        }];
        match p.nth(1) {
            COLON => edits.push(Edit {
                span: next,
                insert: " =>".into(),
            }),
            THIN_ARROW => edits.push(Edit {
                span: next,
                insert: "=>".into(),
            }),
            _ => {}
        }
        p.report(
            Diagnostic::error("E0134", format!("Twila writes `_`, not `{word}`"), span)
                .with_label("this arm takes everything not listed yet")
                .with_note("`_ => ...` goes last, for the cases the arms above don't name")
                .with_fix(Fix {
                    title: "use `_`".into(),
                    confidence: twila_diagnostics::Confidence::High,
                    edits,
                }),
        );
        p.read_as(UNDERSCORE);
    }
}

fn pattern(p: &mut Parser) {
    if p.too_deep() {
        return;
    }
    let m = p.start();
    let kind = match p.current() {
        DOT if is_name_like(p.nth(1)) => {
            p.bump();
            name_ref(p);
            if p.at(L_PAREN) {
                let open = p.current_span();
                p.bump();
                while !matches!(p.current(), R_PAREN | NEWLINE | EOF) {
                    let s = p.start();
                    if is_name_like(p.current()) && p.nth_at(1, COLON) {
                        name_ref(p);
                        p.bump();
                    }
                    if p.at(IDENT) {
                        name(p, "");
                    } else if !p.eat(UNDERSCORE) {
                        p.expected("expected a name for the value, or `_`");
                        s.abandon(p);
                        break;
                    }
                    s.complete(p, SUB_PAT);
                    if !p.eat(COMMA) {
                        break;
                    }
                }
                close(p, R_PAREN, open);
            }
            CASE_PAT
        }
        UNDERSCORE => {
            p.bump();
            WILDCARD_PAT
        }
        // `1..9 => ...`: patterns are single values.
        INT | FLOAT if matches!(p.nth(1), DOT2 | DOT2_LT) => {
            let start = p.current_span().start;
            p.bump();
            p.bump();
            if matches!(p.current(), INT | FLOAT) {
                p.bump();
            }
            let span = Span::new(start, p.prev_end());
            let range = p.between(span.start, span.end);
            p.report(
                Diagnostic::error("E0134", "a pattern can't be a range", span)
                    .with_label("a pattern is one value, like `1` or `1, 2, 3`")
                    .with_note(format!(
                        "for a range use `if ({range}).contains(n) {{ ... }} else {{ ... }}`"
                    )),
            );
            WILDCARD_PAT
        }
        INT | FLOAT | TRUE_KW | FALSE_KW | NONE_KW => {
            p.bump();
            LITERAL_PAT
        }
        MINUS if matches!(p.nth(1), INT | FLOAT) => {
            p.bump();
            p.bump();
            LITERAL_PAT
        }
        STRING_START => {
            string(p);
            LITERAL_PAT
        }
        _ => {
            p.expected("expected a case to match, like `.idle` or `_`");
            ERROR
        }
    };
    m.complete(p, kind);
}

pub(crate) fn starts_expr(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        INT | FLOAT
            | TRUE_KW
            | FALSE_KW
            | NONE_KW
            | STRING_START
            | IDENT
            | SELF_KW
            | APP_KW
            | IT_KW
            | DOT
            | DOLLAR
            | L_PAREN
            | L_BRACK
            | IF_KW
            | MATCH_KW
            | BACKGROUND_KW
            | FAIL_KW
            | BANG
            | MINUS
            | TRY_KW
            | AWAIT_KW
    )
}
