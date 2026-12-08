//! Positions and file names as the protocol writes them: lines and UTF-16
//! columns, and `file://` URIs.

use std::path::{Path, PathBuf};

use twila_diagnostics::Span;

use crate::json::{Json, obj};

/// The byte offset of an LSP position (line, UTF-16 column) in `text`.
/// Past the end of a line means its end; past the last line, the text's end.
pub fn offset(text: &str, line: u32, col: u32) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
    let mut units = 0u32;
    for (i, ch) in text[start..end].char_indices() {
        if units >= col {
            return start + i;
        }
        units += ch.len_utf16() as u32;
    }
    end
}

/// The LSP position (line, UTF-16 column) of a byte offset.
pub fn position(text: &str, offset: usize) -> (u32, u32) {
    let offset = floor_char(text, offset.min(text.len()));
    let before = &text[..offset];
    let line = before.matches('\n').count() as u32;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let col = before[start..].chars().map(|c| c.len_utf16() as u32).sum();
    (line, col)
}

fn floor_char(text: &str, mut i: usize) -> usize {
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn pos_json(text: &str, offset: usize) -> Json {
    let (line, character) = position(text, offset);
    obj([("line", line.into()), ("character", character.into())])
}

pub fn range_json(text: &str, span: Span) -> Json {
    obj([
        ("start", pos_json(text, span.start as usize)),
        ("end", pos_json(text, span.end as usize)),
    ])
}

/// A protocol range as byte offsets in `text`.
pub fn range_offsets(text: &str, range: &Json) -> (usize, usize) {
    let at = |p: &Json| {
        offset(
            text,
            p.get("line").u32().unwrap_or(0),
            p.get("character").u32().unwrap_or(0),
        )
    };
    let (a, b) = (at(range.get("start")), at(range.get("end")));
    (a.min(b), a.max(b))
}

/// `file:///Users/ama/app%20one/main.twl` → `/Users/ama/app one/main.twl`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // `file://localhost/x` and `file:///x`.
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(h) = rest.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(h, 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8(out).ok()?;
    // Windows: `/c:/x` → `c:/x`.
    if s.len() > 2 && s.as_bytes()[0] == b'/' && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    Some(twila_driver::workspace::normalize(Path::new(&s)))
}

/// A path as a `file://` URI, escaped as VS Code escapes it.
pub fn path_to_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Apply one `contentChanges` entry: a range and its new text, or (with
/// no range) the whole text.
pub fn apply_change(text: &mut String, change: &Json) {
    let new = change.get("text").str().unwrap_or("");
    let range = change.get("range");
    if range.is_null() {
        *text = new.to_string();
        return;
    }
    let (a, b) = range_offsets(text, range);
    text.replace_range(a..b, new);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_columns() {
        let t = "let a = \"é😀x\"\nb";
        // `x` sits after é (1 unit) and 😀 (2 units).
        let x = t.find('x').unwrap();
        assert_eq!(position(t, x), (0, 12));
        assert_eq!(offset(t, 0, 12), x);
        assert_eq!(offset(t, 1, 0), t.len() - 1);
        assert_eq!(offset(t, 0, 99), t.find('\n').unwrap());
        assert_eq!(offset(t, 9, 0), t.len());
    }

    #[test]
    fn uris() {
        let p = Path::new("/Users/ama/my app/main.twl");
        let u = path_to_uri(p);
        assert_eq!(u, "file:///Users/ama/my%20app/main.twl");
        assert_eq!(uri_to_path(&u).unwrap(), p);
    }
}
