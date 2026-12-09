use crate::*;

const SRC: &str = "app Counter {\n  state count = 0\n\n  view {\n    count += \"1\"\n  }\n}\n";

#[test]
fn renders_like_docs_04() {
    let start = SRC.find("\"1\"").unwrap() as u32;
    let decl = SRC.find("count").unwrap() as u32;
    let d = Diagnostic::error(
        "E0204",
        "`count` is a number, but this adds text to it",
        Span::new(start, start + 3),
    )
    .with_label("this is a String")
    .with_secondary(
        Span::new(decl, decl + 5),
        "`count` is an Int (declared here)",
    )
    .with_fix(Fix {
        title: "remove the quotes to add the number 1".into(),
        confidence: Confidence::High,
        edits: vec![Edit {
            span: Span::new(start, start + 3),
            insert: "1".into(),
        }],
    });
    let text = render(&d, "counter.twl", SRC, Style::default());
    let expected = "\
error[E0204]: `count` is a number, but this adds text to it

   ┌─ counter.twl:5:14
   │
 2 │   state count = 0
   │         ───── `count` is an Int (declared here)
   ·
 5 │     count += \"1\"
   │              ^^^ this is a String
   │
help: remove the quotes to add the number 1
   │
 5 │     count += 1
   │
   = more: twila explain E0204
";
    assert_eq!(text, expected);
}

#[test]
fn json_has_the_docs_04_fields() {
    let d = Diagnostic::error("E0123", "Twila doesn't use semicolons", Span::new(29, 30))
        .with_fix(Fix::remove("remove the `;`", Span::new(29, 30)));
    let json = to_json(&d, "a.twl", SRC);
    assert!(json.starts_with("{\"code\":\"E0123\",\"severity\":\"error\""));
    assert!(json.contains("\"span\":{\"start\":[2,16],\"end\":[2,17]}"));
    assert!(json.contains("\"confidence\":\"high\""));
    assert!(json.ends_with("\"explain\":\"twila explain E0123\"}"));
}

#[test]
fn edits_apply_back_to_front() {
    let edits = [
        Edit {
            span: Span::at(0),
            insert: "a".into(),
        },
        Edit {
            span: Span::new(1, 2),
            insert: "XY".into(),
        },
    ];
    assert_eq!(apply_edits("012", &edits), "a0XY2");
}

#[test]
fn line_index_counts_characters() {
    let idx = LineIndex::new("ab\n✓c\r\nd");
    assert_eq!(idx.line_col(6), (1, 1));
    assert_eq!(idx.line_text(1), "✓c");
    assert_eq!(idx.line_count(), 3);
}

#[test]
fn explain_codes_are_unique() {
    let mut seen = std::collections::HashSet::new();
    for e in explain::ENTRIES {
        assert!(seen.insert(e.code), "{} is listed twice", e.code);
        // E: errors; W: warnings.
        assert!(
            e.code.len() == 5 && (e.code.starts_with('E') || e.code.starts_with('W')),
            "{}",
            e.code
        );
    }
}

#[test]
fn a_missing_code_names_the_likely_one() {
    // One digit off, and the number without its letter.
    assert!(explain::missing("E0299").contains("did you mean `E0209`"));
    assert!(explain::missing("204").contains("did you mean `E0204`"));
    // Nothing near: every code, in order.
    let m = explain::missing("hello");
    assert!(m.contains("Codes with one: E0101, E0102"), "{m}");
}
