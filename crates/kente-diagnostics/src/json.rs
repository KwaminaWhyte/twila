//! Machine-readable diagnostics, in the schema of docs/04 §4.

use std::fmt::Write;

use crate::{Diagnostic, LineIndex, Span};

/// One diagnostic as a JSON object (no trailing newline).
pub fn to_json(d: &Diagnostic, file: &str, src: &str) -> String {
    let idx = LineIndex::new(src);
    let span = |s: Span| {
        let (l1, c1) = idx.line_col(s.start);
        let (l2, c2) = idx.line_col(s.end);
        format!(
            "{{\"start\":[{},{}],\"end\":[{},{}]}}",
            l1 + 1,
            c1 + 1,
            l2 + 1,
            c2 + 1
        )
    };
    let labels: Vec<String> = d
        .labels
        .iter()
        .map(|l| format!("{{\"span\":{},\"text\":{}}}", span(l.span), quote(&l.text)))
        .collect();
    let fixes: Vec<String> = d
        .fixes
        .iter()
        .map(|f| {
            let edits: Vec<String> = f
                .edits
                .iter()
                .map(|e| {
                    format!(
                        "{{\"span\":{},\"insert\":{}}}",
                        span(e.span),
                        quote(&e.insert)
                    )
                })
                .collect();
            format!(
                "{{\"title\":{},\"confidence\":\"{}\",\"edits\":[{}]}}",
                quote(&f.title),
                f.confidence.as_str(),
                edits.join(",")
            )
        })
        .collect();
    let notes: Vec<String> = d.notes.iter().map(|n| quote(n)).collect();
    format!(
        "{{\"code\":\"{}\",\"severity\":\"{}\",\"message\":{},\"file\":{},\"span\":{},\"label\":{},\"labels\":[{}],\"notes\":[{}],\"fixes\":[{}],\"explain\":\"kente explain {}\"}}",
        d.code,
        d.severity.as_str(),
        quote(&d.message),
        quote(file),
        span(d.span),
        d.label.as_deref().map_or("null".to_string(), quote),
        labels.join(","),
        notes.join(","),
        fixes.join(","),
        d.code
    )
}

/// A JSON string literal.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
