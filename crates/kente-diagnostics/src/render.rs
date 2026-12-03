//! The human renderer, in the format of docs/04 §1.

use std::fmt::Write;

use crate::{Diagnostic, LineIndex, Severity, apply_edits};

/// ANSI styling; off when output isn't a terminal or `NO_COLOR` is set.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(self, code: &str, text: &str) -> String {
        if self.color && !text.is_empty() {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

/// Renders one diagnostic. `file` is the path shown to the reader.
pub fn render<'a>(d: &'a Diagnostic, file: &str, src: &str, style: Style) -> String {
    let idx = LineIndex::new(src);
    let mut out = String::new();

    let (head_color, mark_color) = match d.severity {
        Severity::Error => ("1;31", "31"),
        Severity::Warning => ("1;33", "33"),
    };
    let _ = writeln!(
        out,
        "{}{}",
        style.paint(head_color, &format!("{}[{}]", d.severity.as_str(), d.code)),
        style.paint("1", &format!(": {}", d.message))
    );

    // Lines to show: the main one and every label's.
    // (line, col, width, primary, text)
    let mut marks: Vec<(usize, usize, usize, bool, Option<&str>)> = Vec::new();
    let mut add = |span: crate::Span, primary: bool, text: Option<&'a str>| {
        let (line, col) = idx.line_col(span.start);
        let (_, line_end) = idx.line_span(line);
        let end = span.end.min(line_end).max(span.start);
        let width = src[span.start as usize..end as usize]
            .chars()
            .count()
            .max(1);
        marks.push((line, col, width, primary, text));
    };
    add(d.span, true, d.label.as_deref());
    for l in &d.labels {
        add(l.span, false, Some(&l.text));
    }
    let mut lines: Vec<usize> = marks.iter().map(|m| m.0).collect();
    lines.sort_unstable();
    lines.dedup();

    let fixed = d.fixes.first().map(|f| fixed_lines(src, f));
    let widest = lines
        .iter()
        .copied()
        .chain(fixed.iter().flat_map(|(_, ls)| ls.iter().map(|(n, _)| *n)))
        .max()
        .unwrap_or(0)
        + 1;
    let w = widest.to_string().len();
    let pad = " ".repeat(w + 2);
    let bar = style.paint("34", "│");

    let (line, col) = idx.line_col(d.span.start);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{pad}{} {file}:{}:{}",
        style.paint("34", "┌─"),
        line + 1,
        col + 1
    );
    let _ = writeln!(out, "{pad}{bar}");
    let mut prev: Option<usize> = None;
    for &l in &lines {
        if prev.is_some_and(|p| l > p + 1) {
            let _ = writeln!(out, "{pad}{}", style.paint("34", "·"));
        }
        prev = Some(l);
        let num = style.paint("34", &format!(" {:>w$} ", l + 1));
        let _ = writeln!(
            out,
            "{}",
            format!("{num}{bar} {}", display(idx.line_text(l))).trim_end()
        );
        let mut on_line: Vec<_> = marks.iter().filter(|m| m.0 == l).collect();
        on_line.sort_by_key(|m| m.1);
        for m in on_line {
            let ch = if m.3 { "^" } else { "─" };
            let underline = style.paint(if m.3 { mark_color } else { "34" }, &ch.repeat(m.2));
            let text = m.4.map(|t| format!(" {t}")).unwrap_or_default();
            let _ = writeln!(out, "{pad}{bar} {}{underline}{text}", " ".repeat(m.1));
        }
    }

    if let Some((title, shown)) = &fixed {
        let _ = writeln!(out, "{pad}{bar}");
        let _ = writeln!(out, "{}: {title}", style.paint("1;36", "help"));
        let _ = writeln!(out, "{pad}{bar}");
        for (n, text) in shown {
            let num = style.paint("34", &format!(" {:>w$} ", n + 1));
            let _ = writeln!(
                out,
                "{}",
                format!("{num}{bar} {}", display(text)).trim_end()
            );
        }
    }
    let _ = writeln!(out, "{pad}{bar}");
    for note in &d.notes {
        let _ = writeln!(out, "{pad}= {note}");
    }
    for extra in d.fixes.iter().skip(1) {
        let _ = writeln!(out, "{pad}= or: {}", extra.title);
    }
    let _ = writeln!(out, "{pad}= more: kente explain {}", d.code);
    out
}

/// Tabs shown as spaces so underlines line up.
fn display(line: &str) -> String {
    line.replace('\t', " ")
}

/// The fix's title and the changed lines (0-based numbers, new text).
fn fixed_lines(src: &str, fix: &crate::Fix) -> (String, Vec<(usize, String)>) {
    let new = apply_edits(src, &fix.edits);
    let idx = LineIndex::new(&new);
    let mut edits: Vec<&crate::Edit> = fix.edits.iter().collect();
    edits.sort_by_key(|e| e.span.start);
    let mut shift: i64 = 0;
    let mut lines = Vec::new();
    for e in edits {
        let start = (e.span.start as i64 + shift) as u32;
        let end = start + e.insert.len() as u32;
        shift += e.insert.len() as i64 - (e.span.end - e.span.start) as i64;
        let first = idx.line(start);
        let last = idx.line(end.saturating_sub(u32::from(end > start)));
        lines.extend(first..=last);
    }
    lines.sort_unstable();
    lines.dedup();
    let shown = lines
        .into_iter()
        .map(|l| (l, idx.line_text(l).to_string()))
        .collect();
    (fix.title.clone(), shown)
}
