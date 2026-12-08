//! A `Text`'s `runs` prop (ADR-040): the words of a paragraph in pieces,
//! each in its own style, as JSON a host reads with its own parser:
//!
//! ```json
//! [{"t":"The court "},{"t":"ruled","b":true},{"t":" today","a":"/news/1"}]
//! ```
//!
//! `t` is the text; `b` bold, `i` italic, `u` underlined, `s` struck, `c`
//! code (a fixed-width face); `a` the address a tap opens. A flag that's
//! off is left out. The Text's `value` is the runs' text joined, so what
//! measures, finds and reads plain text needs nothing more.

use std::fmt::Write;

/// A piece of a paragraph in one style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    /// A link's address.
    pub link: Option<String>,
}

impl Run {
    /// The same style (so two runs can be one).
    pub fn same_style(&self, o: &Run) -> bool {
        self.bold == o.bold
            && self.italic == o.italic
            && self.underline == o.underline
            && self.strike == o.strike
            && self.code == o.code
            && self.link == o.link
    }

    /// Plain text: no style and no link.
    pub fn is_plain(&self) -> bool {
        self.same_style(&Run::default())
    }
}

/// The runs as JSON.
pub fn encode(runs: &[Run]) -> String {
    let mut out = String::from("[");
    for (i, r) in runs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"t\":");
        quote(&mut out, &r.text);
        for (on, k) in [
            (r.bold, "b"),
            (r.italic, "i"),
            (r.underline, "u"),
            (r.strike, "s"),
            (r.code, "c"),
        ] {
            if on {
                let _ = write!(out, ",\"{k}\":true");
            }
        }
        if let Some(a) = &r.link {
            out.push_str(",\"a\":");
            quote(&mut out, a);
        }
        out.push('}');
    }
    out.push(']');
    out
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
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
}

/// Runs from [`encode`]'s JSON. What isn't in that shape is skipped.
pub fn decode(json: &str) -> Vec<Run> {
    let mut p = Parser {
        s: json.as_bytes(),
        at: 0,
    };
    let mut out = Vec::new();
    p.ws();
    if !p.eat(b'[') {
        return out;
    }
    loop {
        p.ws();
        if p.eat(b']') || p.at >= p.s.len() {
            return out;
        }
        if p.eat(b',') {
            continue;
        }
        if !p.eat(b'{') {
            return out;
        }
        let mut r = Run::default();
        loop {
            p.ws();
            if p.eat(b'}') || p.at >= p.s.len() {
                break;
            }
            if p.eat(b',') {
                continue;
            }
            let Some(key) = p.string() else {
                return out;
            };
            p.ws();
            p.eat(b':');
            p.ws();
            if p.s[p.at..].starts_with(b"true") {
                p.at += 4;
                match key.as_str() {
                    "b" => r.bold = true,
                    "i" => r.italic = true,
                    "u" => r.underline = true,
                    "s" => r.strike = true,
                    "c" => r.code = true,
                    _ => {}
                }
            } else if p.s[p.at..].starts_with(b"false") {
                p.at += 5;
            } else if let Some(v) = p.string() {
                match key.as_str() {
                    "t" => r.text = v,
                    "a" => r.link = Some(v),
                    _ => {}
                }
            } else {
                return out;
            }
        }
        out.push(r);
    }
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        if self.s.get(self.at) == Some(&b) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out: Vec<u8> = Vec::new();
        while let Some(&c) = self.s.get(self.at) {
            self.at += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let e = *self.s.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex =
                                std::str::from_utf8(self.s.get(self.at..self.at + 4)?).ok()?;
                            self.at += 4;
                            let mut code = u32::from_str_radix(hex, 16).ok()?;
                            // A surrogate pair.
                            if (0xD800..0xDC00).contains(&code)
                                && self.s.get(self.at..self.at + 2) == Some(b"\\u")
                            {
                                let lo = std::str::from_utf8(self.s.get(self.at + 2..self.at + 6)?)
                                    .ok()
                                    .and_then(|h| u32::from_str_radix(h, 16).ok())?;
                                self.at += 6;
                                code =
                                    0x10000 + ((code - 0xD800) << 10) + (lo.wrapping_sub(0xDC00));
                            }
                            let ch = char::from_u32(code).unwrap_or('\u{fffd}');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                c => out.push(c),
            }
        }
        None
    }
}

/// The runs' text, joined.
pub fn plain(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_round_trip() {
        let runs = vec![
            Run {
                text: "The \"court\"\nruled ".into(),
                ..Run::default()
            },
            Run {
                text: "today".into(),
                bold: true,
                italic: true,
                link: Some("/news/1?a=b&c=d".into()),
                ..Run::default()
            },
            Run {
                text: "\u{1F600} \\ ok\t".into(),
                code: true,
                strike: true,
                underline: true,
                ..Run::default()
            },
        ];
        let json = encode(&runs);
        assert!(json.starts_with("[{\"t\":\"The \\\"court\\\"\\nruled \"}"));
        assert_eq!(decode(&json), runs);
        assert_eq!(plain(&runs), "The \"court\"\nruled today\u{1F600} \\ ok\t");
    }

    #[test]
    fn decode_takes_escapes_and_skips_junk() {
        let runs = decode(r#" [ {"t":"café 😀", "b": false, "x": true} , {"t":"b","a":"x"} ] "#);
        assert_eq!(runs[0].text, "caf\u{e9} \u{1F600}");
        assert!(!runs[0].bold);
        assert_eq!(runs[1].link.as_deref(), Some("x"));
        assert!(decode("not json").is_empty());
        assert_eq!(decode("[{\"t\":\"cut").len(), 0);
    }
}
