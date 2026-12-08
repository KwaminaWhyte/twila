//! An article's HTML as blocks, for `RichText` (ADR-040). Parsed once,
//! here, so every host and every test sees the same thing.
//!
//! It reads the HTML a CMS sends: paragraphs, headings, bold, italic and
//! underlined words, links, quotes, nested lists, images, figures, rules,
//! line breaks, code, simple tables and embedded YouTube or Vimeo players.
//! It forgives what browsers forgive (unclosed `<p>` and `<li>`, stray end
//! tags, `<br/>`), drops scripts, styles and forms with what's inside
//! them, and shows the words of any tag it doesn't know.

use kente_ui_proto::runs::Run;

/// A piece of an article, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(Vec<Run>),
    /// `<h1>` to `<h6>`: the level, then the words.
    Heading(u8, Vec<Run>),
    Quote(Vec<Block>),
    List {
        ordered: bool,
        /// The first item's number (`<ol start="3">`).
        start: i64,
        /// Each item's blocks.
        items: Vec<Vec<Block>>,
    },
    Image {
        src: String,
        alt: String,
        /// Its `width` and `height`, when given: its shape before it loads.
        width: Option<f64>,
        height: Option<f64>,
    },
    Figure {
        body: Vec<Block>,
        caption: Vec<Run>,
    },
    Rule,
    /// `<pre>`: the text as written, spaces and lines kept.
    Code(String),
    Table {
        caption: Vec<Run>,
        rows: Vec<Vec<Cell>>,
    },
    Embed(Embed),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// A `<th>`, or a cell of `<thead>`.
    pub header: bool,
    pub runs: Vec<Run>,
}

/// An `<iframe>` or `<embed>`: a video player, or another site's widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Embed {
    /// "YouTube" or "Vimeo"; none for another site.
    pub provider: Option<&'static str>,
    /// Where a tap goes: the video's own page, or the embed's address.
    pub url: String,
    /// A still of the video, where the provider has one at a known address.
    pub thumbnail: Option<String>,
    /// The iframe's `title`.
    pub title: String,
}

/// The blocks of `html`.
pub fn parse(html: &str) -> Vec<Block> {
    let root = tree(html);
    let mut out = Out::default();
    let st = Style::default();
    for k in &root.kids {
        walk(k, &st, &mut out);
    }
    out.finish()
}

// ------------------------------------------------------------ the tree

#[derive(Debug)]
enum Node {
    Text(String),
    El(El),
}

#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<Node>,
}

impl El {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Whose words are not HTML: read to their end tag as they are.
const RAW: &[&str] = &[
    "script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript",
    "template",
];

/// Dropped with everything inside them.
const DROP: &[&str] = &[
    "script", "style", "head", "title", "meta", "link", "base", "noscript", "template", "object",
    "applet", "form", "input", "button", "textarea", "select", "option", "svg", "math", "frame",
    "frameset", "canvas", "audio", "map", "dialog",
];

/// Starting one closes an open `<p>`.
const CLOSES_P: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "ul",
];

/// How deep elements nest before more start tags are read as text's.
const MAX_DEPTH: usize = 128;

fn tree(html: &str) -> El {
    let s = html;
    let b = s.as_bytes();
    let mut stack: Vec<El> = vec![El::default()];
    let mut i = 0;
    let mut text_from = 0;
    // Close the top `n` elements, each into its parent.
    fn pop(stack: &mut Vec<El>, n: usize) {
        for _ in 0..n {
            if stack.len() <= 1 {
                return;
            }
            let el = stack.pop().expect("more than the root");
            stack.last_mut().expect("the root").kids.push(Node::El(el));
        }
    }
    // How far down the stack the nearest open `name` is, stopping at
    // `walls`.
    fn open_at(stack: &[El], names: &[&str], walls: &[&str]) -> Option<usize> {
        for (d, el) in stack.iter().enumerate().skip(1).rev() {
            if names.contains(&el.name.as_str()) {
                return Some(stack.len() - d);
            }
            if walls.contains(&el.name.as_str()) {
                return None;
            }
        }
        None
    }
    let flush = |stack: &mut Vec<El>, from: usize, to: usize| {
        if to > from {
            let t = decode(&s[from..to]);
            stack.last_mut().expect("the root").kids.push(Node::Text(t));
        }
    };
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        // A comment, a doctype or a processing instruction.
        if s[i..].starts_with("<!--") {
            flush(&mut stack, text_from, i);
            i = s[i + 4..].find("-->").map_or(b.len(), |e| i + 4 + e + 3);
            text_from = i;
            continue;
        }
        if s[i..].starts_with("<!") || s[i..].starts_with("<?") {
            flush(&mut stack, text_from, i);
            i = s[i..].find('>').map_or(b.len(), |e| i + e + 1);
            text_from = i;
            continue;
        }
        let closing = b.get(i + 1) == Some(&b'/');
        let name_at = if closing { i + 2 } else { i + 1 };
        if !b.get(name_at).is_some_and(u8::is_ascii_alphabetic) {
            // `a < b`: just text.
            i += 1;
            continue;
        }
        flush(&mut stack, text_from, i);
        let mut j = name_at;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
            j += 1;
        }
        let name = s[name_at..j].to_ascii_lowercase();
        let (attrs, end, self_closing) = attributes(s, j);
        i = end;
        text_from = end;
        if closing {
            let walls: &[&str] = if name == "p" || name == "li" {
                &["table", "td", "th", "caption"]
            } else {
                &[]
            };
            if let Some(n) = open_at(&stack, &[name.as_str()], walls) {
                pop(&mut stack, n);
            } else if name == "p" {
                // `</p>` with none open is an empty paragraph, as browsers do.
                stack.last_mut().expect("the root").kids.push(Node::El(El {
                    name: "p".into(),
                    ..El::default()
                }));
            } else if name == "br" {
                stack.last_mut().expect("the root").kids.push(Node::El(El {
                    name: "br".into(),
                    ..El::default()
                }));
            }
            continue;
        }
        // What starting this closes.
        if CLOSES_P.contains(&name.as_str())
            && let Some(n) = open_at(&stack, &["p"], &["table", "td", "th", "caption", "button"])
        {
            pop(&mut stack, n);
        }
        let closes: Option<(&[&str], &[&str])> = match name.as_str() {
            "li" => Some((&["li"], &["ul", "ol", "menu", "table"])),
            "dt" | "dd" => Some((&["dt", "dd"], &["dl", "table"])),
            "tr" => Some((&["tr"], &["table", "thead", "tbody", "tfoot"])),
            "td" | "th" => Some((&["td", "th"], &["tr", "table"])),
            "thead" | "tbody" | "tfoot" => Some((&["thead", "tbody", "tfoot"], &["table"])),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                Some((&["h1", "h2", "h3", "h4", "h5", "h6"], &["div", "td", "th"]))
            }
            "a" => Some((&["a"], &["td", "th"])),
            _ => None,
        };
        if let Some((names, walls)) = closes
            && let Some(n) = open_at(&stack, names, walls)
        {
            pop(&mut stack, n);
        }
        let mut el = El {
            name,
            attrs,
            kids: Vec::new(),
        };
        if RAW.contains(&el.name.as_str()) && !self_closing {
            // Its words up to its end tag, as they are.
            let close = format!("</{}", el.name);
            let rest = &s[i..];
            let at = rest.to_ascii_lowercase().find(&close);
            let body = &rest[..at.unwrap_or(rest.len())];
            if el.name == "textarea" || el.name == "title" || el.name == "xmp" {
                el.kids.push(Node::Text(body.to_string()));
            }
            i = match at {
                Some(a) => s[i + a..].find('>').map_or(b.len(), |e| i + a + e + 1),
                None => b.len(),
            };
            text_from = i;
            stack.last_mut().expect("the root").kids.push(Node::El(el));
            continue;
        }
        if VOID.contains(&el.name.as_str()) || self_closing {
            stack.last_mut().expect("the root").kids.push(Node::El(el));
        } else if stack.len() > MAX_DEPTH {
            // Nested deeper than any article: its words go to the element
            // it's in. Unbounded, a hostile page would overflow the stack
            // walking (and dropping) the tree.
        } else {
            stack.push(el);
        }
    }
    flush(&mut stack, text_from, b.len());
    let n = stack.len() - 1;
    pop(&mut stack, n);
    stack.pop().unwrap_or_default()
}

/// A tag's attributes, from just after its name: them, where the tag
/// ends, and whether it closed itself (`<br/>`).
fn attributes(s: &str, from: usize) -> (Vec<(String, String)>, usize, bool) {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = from;
    let mut self_closing = false;
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            return (out, i, self_closing);
        }
        match b[i] {
            b'>' => return (out, i + 1, self_closing),
            b'/' => {
                self_closing = b.get(i + 1) == Some(&b'>');
                i += 1;
                continue;
            }
            _ => {}
        }
        self_closing = false;
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = s[start..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            match b.get(i) {
                Some(&q @ (b'"' | b'\'')) => {
                    let end = s[i + 1..].find(q as char).map_or(b.len(), |e| i + 1 + e);
                    value = decode(&s[i + 1..end]);
                    i = (end + 1).min(b.len());
                }
                _ => {
                    let v = i;
                    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                        i += 1;
                    }
                    value = decode(&s[v..i]);
                }
            }
        }
        if !name.is_empty() && !out.iter().any(|(n, _)| *n == name) {
            out.push((name, value));
        }
        if i == start {
            i += 1;
        }
    }
}

/// `&amp;`, `&#39;`, `&#x2019;` and the named characters articles use, as
/// the characters they stand for. Others stay as written.
pub fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
            .map(|e| e + 1);
        let (name, after) = match end {
            Some(e) if rest[e..].starts_with(';') => (&rest[1..e], &rest[e + 1..]),
            _ => ("", rest),
        };
        let ch = if let Some(num) = name.strip_prefix('#') {
            let n = match num.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => num.parse().ok(),
            };
            n.map(|n| match n {
                0 => '\u{fffd}',
                n => char::from_u32(n).unwrap_or('\u{fffd}'),
            })
        } else {
            named(name)
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = after;
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "hellip" => '\u{2026}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "sbquo" => '\u{201a}',
        "bdquo" => '\u{201e}',
        "laquo" => '\u{ab}',
        "raquo" => '\u{bb}',
        "bull" => '\u{2022}',
        "middot" => '\u{b7}',
        "copy" => '\u{a9}',
        "reg" => '\u{ae}',
        "trade" => '\u{2122}',
        "deg" => '\u{b0}',
        "times" => '\u{d7}',
        "divide" => '\u{f7}',
        "plusmn" => '\u{b1}',
        "frac12" => '\u{bd}',
        "frac14" => '\u{bc}',
        "frac34" => '\u{be}',
        "euro" => '\u{20ac}',
        "pound" => '\u{a3}',
        "cent" => '\u{a2}',
        "yen" => '\u{a5}',
        "sect" => '\u{a7}',
        "para" => '\u{b6}',
        "dagger" => '\u{2020}',
        "prime" => '\u{2032}',
        "shy" => '\u{ad}',
        "thinsp" => '\u{2009}',
        "ensp" => '\u{2002}',
        "emsp" => '\u{2003}',
        "zwj" => '\u{200d}',
        "zwnj" => '\u{200c}',
        "eacute" => '\u{e9}',
        "egrave" => '\u{e8}',
        "agrave" => '\u{e0}',
        "aacute" => '\u{e1}',
        "ccedil" => '\u{e7}',
        "ouml" => '\u{f6}',
        "uuml" => '\u{fc}',
        "auml" => '\u{e4}',
        "iacute" => '\u{ed}',
        "oacute" => '\u{f3}',
        "uacute" => '\u{fa}',
        "ntilde" => '\u{f1}',
        _ => return None,
    })
}

// ------------------------------------------------------------ blocks

#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

#[derive(Default)]
struct Out {
    blocks: Vec<Block>,
    runs: Vec<Run>,
}

impl Out {
    /// Words, with runs of spaces and line ends as one space.
    fn text(&mut self, t: &str, st: &Style) {
        let mut s = String::with_capacity(t.len());
        let mut space = self.ends_in_space();
        for c in t.chars() {
            if c.is_ascii_whitespace() {
                if !space {
                    s.push(' ');
                    space = true;
                }
            } else {
                s.push(c);
                space = false;
            }
        }
        self.push(s, st);
    }

    fn ends_in_space(&self) -> bool {
        self.runs
            .last()
            .is_none_or(|r| r.text.ends_with([' ', '\n']))
    }

    fn push(&mut self, s: String, st: &Style) {
        if s.is_empty() {
            return;
        }
        let r = Run {
            text: s,
            bold: st.bold,
            italic: st.italic,
            underline: st.underline,
            strike: st.strike,
            code: st.code,
            link: st.link.clone(),
        };
        match self.runs.last_mut() {
            Some(last) if last.same_style(&r) => last.text.push_str(&r.text),
            _ => self.runs.push(r),
        }
    }

    /// `<br>`: a new line in the paragraph.
    fn line(&mut self, st: &Style) {
        if let Some(last) = self.runs.last_mut() {
            let t = last.text.trim_end_matches(' ').len();
            last.text.truncate(t);
        }
        self.push("\n".into(), st);
    }

    /// The paragraph so far, if it has any words.
    fn take_runs(&mut self) -> Vec<Run> {
        let mut runs = tidy(std::mem::take(&mut self.runs));
        runs.retain(|r| !r.text.is_empty());
        if runs.iter().all(|r| r.text.trim().is_empty()) {
            return Vec::new();
        }
        runs
    }

    fn flush(&mut self) {
        let runs = self.take_runs();
        if !runs.is_empty() {
            self.blocks.push(Block::Para(runs));
        }
    }

    fn block(&mut self, b: Block) {
        self.flush();
        self.blocks.push(b);
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush();
        self.blocks
    }
}

/// Runs without spaces at either end or around their line breaks.
fn tidy(mut runs: Vec<Run>) -> Vec<Run> {
    let mut at_start = true;
    for r in runs.iter_mut() {
        let mut t = String::with_capacity(r.text.len());
        for c in r.text.chars() {
            if c == ' ' && at_start {
                continue;
            }
            if c == '\n' {
                while t.ends_with(' ') {
                    t.pop();
                }
            }
            at_start = c == '\n';
            t.push(c);
        }
        r.text = t;
    }
    // Trailing spaces and breaks.
    while let Some(last) = runs.last_mut() {
        let t = last.text.trim_end_matches([' ', '\n']).len();
        last.text.truncate(t);
        if last.text.is_empty() {
            runs.pop();
        } else {
            break;
        }
    }
    // Merge runs that ended up alike.
    let mut out: Vec<Run> = Vec::with_capacity(runs.len());
    for r in runs {
        match out.last_mut() {
            Some(last) if last.same_style(&r) => last.text.push_str(&r.text),
            _ => out.push(r),
        }
    }
    out
}

fn walk(n: &Node, st: &Style, out: &mut Out) {
    let el = match n {
        Node::Text(t) => return out.text(t, st),
        Node::El(el) => el,
    };
    let kids = |st: &Style, out: &mut Out| {
        for k in &el.kids {
            walk(k, st, out);
        }
    };
    let with = |f: &dyn Fn(&mut Style)| {
        let mut s = st.clone();
        f(&mut s);
        s
    };
    match el.name.as_str() {
        n if DROP.contains(&n) => {}
        "br" => out.line(st),
        "wbr" => {}
        "b" | "strong" => kids(&with(&|s| s.bold = true), out),
        "i" | "em" | "cite" | "dfn" | "var" => kids(&with(&|s| s.italic = true), out),
        "u" | "ins" => kids(&with(&|s| s.underline = true), out),
        "s" | "strike" | "del" => kids(&with(&|s| s.strike = true), out),
        "code" | "kbd" | "samp" | "tt" => kids(&with(&|s| s.code = true), out),
        "a" => match el.attr("href").and_then(safe_link) {
            Some(href) => kids(&with(&|s| s.link = Some(href.clone())), out),
            None => kids(st, out),
        },
        "q" => {
            out.text("\u{201c}", st);
            kids(st, out);
            out.push("\u{201d}".into(), st);
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = el.name.as_bytes()[1] - b'0';
            let runs = inline(&el.kids, st);
            out.flush();
            if !runs.is_empty() {
                out.blocks.push(Block::Heading(level, runs));
            }
        }
        "blockquote" => {
            let mut sub = Out::default();
            kids(st, &mut sub);
            let body = sub.finish();
            if !body.is_empty() {
                out.block(Block::Quote(body));
            }
        }
        "ul" | "ol" | "menu" => {
            let start = el
                .attr("start")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(1);
            let items = list_items(el, st);
            if !items.is_empty() {
                out.block(Block::List {
                    ordered: el.name == "ol",
                    start,
                    items,
                });
            }
        }
        "pre" => {
            let mut t = String::new();
            text_of(&el.kids, &mut t);
            let t = t.strip_prefix('\n').unwrap_or(&t).trim_end().to_string();
            if !t.trim().is_empty() {
                out.block(Block::Code(t));
            }
        }
        "hr" => out.block(Block::Rule),
        "img" => {
            if let Some(b) = image(el) {
                out.block(b);
            }
        }
        "figure" => {
            let mut sub = Out::default();
            let mut caption = Vec::new();
            for k in &el.kids {
                match k {
                    Node::El(c) if c.name == "figcaption" => caption = inline(&c.kids, st),
                    k => walk(k, st, &mut sub),
                }
            }
            let body = sub.finish();
            if !body.is_empty() || !caption.is_empty() {
                out.block(Block::Figure { body, caption });
            }
        }
        "table" => {
            if let Some(t) = table(el, st) {
                out.block(t);
            }
        }
        "iframe" | "embed" => {
            if let Some(e) = el.attr("src").and_then(|s| embed(s, el.attr("title"))) {
                out.block(Block::Embed(e));
            }
        }
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav"
        | "address" | "center" | "details" | "summary" | "dl" | "dt" | "dd" | "li"
        | "figcaption" | "caption" | "hgroup" | "body" | "html" | "fieldset" | "legend" | "tr"
        | "td" | "th" | "thead" | "tbody" | "tfoot" => {
            out.flush();
            kids(st, out);
            out.flush();
        }
        // Anything else shows its words.
        _ => kids(st, out),
    }
}

/// The words of `kids` as one paragraph's runs: their paragraphs one a
/// line; pictures and the like left out.
fn inline(kids: &[Node], st: &Style) -> Vec<Run> {
    let mut sub = Out::default();
    for k in kids {
        walk(k, st, &mut sub);
    }
    let mut runs: Vec<Run> = Vec::new();
    for b in sub.finish() {
        let more = match b {
            Block::Para(r) | Block::Heading(_, r) => r,
            Block::Figure { caption, .. } => caption,
            _ => continue,
        };
        if !runs.is_empty() {
            runs.push(Run {
                text: "\n".into(),
                ..Run::default()
            });
        }
        runs.extend(more);
    }
    tidy(runs)
}

fn list_items(el: &El, st: &Style) -> Vec<Vec<Block>> {
    let mut items: Vec<Out> = Vec::new();
    for k in &el.kids {
        match k {
            Node::El(li) if li.name == "li" => {
                let mut o = Out::default();
                for c in &li.kids {
                    walk(c, st, &mut o);
                }
                items.push(o);
            }
            Node::Text(t) if t.trim().is_empty() => {}
            // A list right inside a list, or words outside any `<li>`:
            // part of the item before.
            k => {
                if items.is_empty() {
                    items.push(Out::default());
                }
                walk(k, st, items.last_mut().expect("just made"));
            }
        }
    }
    items
        .into_iter()
        .map(Out::finish)
        .filter(|b| !b.is_empty())
        .collect()
}

fn text_of(kids: &[Node], out: &mut String) {
    for k in kids {
        match k {
            Node::Text(t) => out.push_str(t),
            Node::El(e) if e.name == "br" => out.push('\n'),
            Node::El(e) if DROP.contains(&e.name.as_str()) => {}
            Node::El(e) => text_of(&e.kids, out),
        }
    }
}

fn image(el: &El) -> Option<Block> {
    let src = el.attr("src").map(clean)?;
    let lower = src.to_ascii_lowercase();
    let scheme = scheme(&lower);
    if src.is_empty() || !matches!(scheme, None | Some("http" | "https")) {
        return None;
    }
    let size = |k: &str| {
        el.attr(k)
            .and_then(|v| v.trim().trim_end_matches("px").parse::<f64>().ok())
            .filter(|v| *v > 0.0)
    };
    Some(Block::Image {
        src,
        alt: el.attr("alt").unwrap_or("").trim().to_string(),
        width: size("width"),
        height: size("height"),
    })
}

fn table(el: &El, st: &Style) -> Option<Block> {
    let mut caption = Vec::new();
    let mut rows = Vec::new();
    fn rows_in(el: &El, head: bool, st: &Style, rows: &mut Vec<Vec<Cell>>, caption: &mut Vec<Run>) {
        for k in &el.kids {
            let Node::El(c) = k else { continue };
            match c.name.as_str() {
                "caption" => *caption = inline(&c.kids, st),
                "thead" => rows_in(c, true, st, rows, caption),
                "tbody" | "tfoot" => rows_in(c, head, st, rows, caption),
                "tr" => {
                    let cells: Vec<Cell> = c
                        .kids
                        .iter()
                        .filter_map(|k| match k {
                            Node::El(td) if td.name == "td" || td.name == "th" => Some(Cell {
                                header: head || td.name == "th",
                                runs: inline(&td.kids, st),
                            }),
                            _ => None,
                        })
                        .collect();
                    if !cells.is_empty() {
                        rows.push(cells);
                    }
                }
                _ => {}
            }
        }
    }
    rows_in(el, false, st, &mut rows, &mut caption);
    if rows.is_empty() {
        return None;
    }
    Some(Block::Table { caption, rows })
}

/// An embed's player as a card: YouTube and Vimeo by their videos' pages;
/// other `https` sites by their address.
fn embed(src: &str, title: Option<&str>) -> Option<Embed> {
    let src = clean(src);
    let src = match src.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => src,
    };
    let rest = src.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or("");
    let path = path.split(['?', '#']).next().unwrap_or("");
    let title = title.unwrap_or("").trim().to_string();
    let is = |h: &str| host == h || host.ends_with(&format!(".{h}"));
    let video_id = |id: &str| {
        let id = id.trim_matches('/');
        (!id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| id.to_string())
    };
    if is("youtube.com") || is("youtube-nocookie.com") || is("youtu.be") {
        let id = if is("youtu.be") {
            video_id(path)
        } else {
            path.strip_prefix("embed/").and_then(video_id)
        };
        if let Some(id) = id {
            return Some(Embed {
                provider: Some("YouTube"),
                url: format!("https://www.youtube.com/watch?v={id}"),
                thumbnail: Some(format!("https://img.youtube.com/vi/{id}/hqdefault.jpg")),
                title,
            });
        }
    }
    if is("vimeo.com")
        && let Some(id) = path
            .strip_prefix("video/")
            .or(Some(path))
            .and_then(video_id)
            .filter(|id| id.chars().all(|c| c.is_ascii_digit()))
    {
        return Some(Embed {
            provider: Some("Vimeo"),
            url: format!("https://vimeo.com/{id}"),
            thumbnail: None,
            title,
        });
    }
    if host.is_empty() {
        return None;
    }
    Some(Embed {
        provider: None,
        url: src.clone(),
        thumbnail: None,
        title,
    })
}

/// A link a tap may open: web, mail and phone addresses, or one relative
/// to the article's page. Never `javascript:` or `data:`.
fn safe_link(href: &str) -> Option<String> {
    let h = clean(href);
    let lower = h.to_ascii_lowercase();
    match scheme(&lower) {
        _ if h.is_empty() => None,
        None | Some("http" | "https" | "mailto" | "tel") => Some(h),
        _ => None,
    }
}

/// An address without spaces or control characters in it (as browsers
/// read `java\nscript:`).
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// A URL's scheme (lowercase in, lowercase out), if it has one.
fn scheme(url: &str) -> Option<&str> {
    let (s, _) = url.split_once(':')?;
    let ok = s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    ok.then_some(s)
}

/// `url` read from the page at `base`: an address of its own as it is.
pub fn resolve(url: &str, base: Option<&str>) -> String {
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return url.to_string();
    };
    if scheme(&url.to_ascii_lowercase()).is_some() {
        return url.to_string();
    }
    let (scheme_part, rest) = match base.split_once("://") {
        Some(x) => x,
        None => return url.to_string(),
    };
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if let Some(r) = url.strip_prefix("//") {
        return format!("{scheme_part}://{r}");
    }
    if url.starts_with('/') {
        return format!("{scheme_part}://{host}{url}");
    }
    let path = path.split(['?', '#']).next().unwrap_or("/");
    if url.starts_with('#') || url.starts_with('?') {
        return format!("{scheme_part}://{host}{path}{url}");
    }
    let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    let dir = if dir.is_empty() { "/" } else { dir };
    format!("{scheme_part}://{host}{dir}{url}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t: &str) -> Run {
        Run {
            text: t.into(),
            ..Run::default()
        }
    }

    fn para(t: &str) -> Block {
        Block::Para(vec![run(t)])
    }

    fn words(b: &Block) -> String {
        match b {
            Block::Para(r) | Block::Heading(_, r) => kente_ui_proto::runs::plain(r),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn deep_nesting_keeps_the_words_and_the_stack() {
        let html = format!(
            "{}deep{}",
            "<div><b>".repeat(200_000),
            "</b></div>".repeat(200_000)
        );
        let blocks = parse(&html);
        assert_eq!(blocks.len(), 1);
        assert_eq!(words(&blocks[0]), "deep");
    }

    #[test]
    fn paragraphs_and_spaces() {
        let b = parse("<p>The   court\n ruled.</p>\n\n<p> Again </p>loose words");
        assert_eq!(
            b,
            vec![para("The court ruled."), para("Again"), para("loose words")]
        );
        // Empty paragraphs a CMS leaves behind are dropped.
        assert!(parse("<p>&nbsp;</p><p> </p><div></div>").is_empty());
        assert!(parse("").is_empty());
    }

    #[test]
    fn headings_each_level() {
        for level in 1..=6u8 {
            let b = parse(&format!("<h{level}>Title <em>here</em></h{level}>"));
            let Block::Heading(l, runs) = &b[0] else {
                panic!("{b:?}")
            };
            assert_eq!(*l, level);
            assert_eq!(runs[1].text, "here");
            assert!(runs[1].italic);
        }
    }

    #[test]
    fn inline_styles() {
        let b = parse(
            "<p>a <strong>b</strong> <b>c</b> <em>d</em> <i>e</i> <u>f</u> <s>g</s> <del>h</del> <code>i()</code> <span class=x>j</span> <small>k</small> <mark>l</mark> <abbr>m</abbr> <sup>2</sup></p>",
        );
        let Block::Para(runs) = &b[0] else { panic!() };
        let find = |t: &str| runs.iter().find(|r| r.text == t).expect(t).clone();
        assert!(find("b").bold && find("c").bold);
        assert!(find("d").italic && find("e").italic);
        assert!(find("f").underline);
        assert!(find("g").strike && find("h").strike);
        assert!(find("i()").code);
        assert_eq!(words(&b[0]), "a b c d e f g h i() j k l m 2");
        // Nested styles add up.
        let b = parse("<p><strong>bold <em>both</em></strong></p>");
        let Block::Para(runs) = &b[0] else { panic!() };
        assert!(runs[1].bold && runs[1].italic);
    }

    #[test]
    fn links_keep_safe_addresses_only() {
        let b = parse(
            r#"<p>See <a href="/news/court-rules">the ruling</a>, <a href="mailto:news@x.com">mail</a>, <a href="javascript:alert(1)">bad</a> and <a href=" java&#10;script:alert(1)">worse</a>.</p>"#,
        );
        let Block::Para(runs) = &b[0] else { panic!() };
        let links: Vec<_> = runs.iter().filter_map(|r| r.link.clone()).collect();
        assert_eq!(links, vec!["/news/court-rules", "mailto:news@x.com"]);
        assert_eq!(words(&b[0]), "See the ruling, mail, bad and worse.");
    }

    #[test]
    fn breaks_quotes_and_rules() {
        let b = parse(
            "<p>No. 12 Ridge Road<br>Accra<br/> Ghana</p><hr><blockquote><p>Justice delayed.</p><p>Twice.</p></blockquote>",
        );
        assert_eq!(words(&b[0]), "No. 12 Ridge Road\nAccra\nGhana");
        assert_eq!(b[1], Block::Rule);
        assert_eq!(
            b[2],
            Block::Quote(vec![para("Justice delayed."), para("Twice.")])
        );
        // Words right in a blockquote are its paragraph.
        assert_eq!(
            parse("<blockquote>Said so</blockquote>"),
            vec![Block::Quote(vec![para("Said so")])]
        );
        let q = parse("<p>He said <q>no</q>.</p>");
        assert_eq!(words(&q[0]), "He said \u{201c}no\u{201d}.");
    }

    #[test]
    fn lists_nest_and_count() {
        let b = parse(
            "<ol start=\"3\"><li>Three<li>Four<ul><li>Inner</li></ul></li></ol><ul><li>a</li><ul><li>stray</li></ul></ul>",
        );
        let Block::List {
            ordered,
            start,
            items,
        } = &b[0]
        else {
            panic!("{b:?}")
        };
        assert!(*ordered);
        assert_eq!(*start, 3);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], vec![para("Three")]);
        assert_eq!(items[1][0], para("Four"));
        assert!(
            matches!(&items[1][1], Block::List { ordered: false, items, .. } if items[0] == vec![para("Inner")])
        );
        // A list straight inside a list belongs to the item before it.
        let Block::List { items, .. } = &b[1] else {
            panic!()
        };
        assert_eq!(items.len(), 1);
        assert!(matches!(&items[0][1], Block::List { .. }));
    }

    #[test]
    fn images_and_figures() {
        let b = parse(
            r#"<p>Before<img src="/uploads/a.jpg" alt=" The court " width="800" height="450">after</p><img src="data:image/png;base64,xx"><figure><img src="https://x.com/b.png"><figcaption>The <em>bench</em></figcaption></figure>"#,
        );
        assert_eq!(b[0], para("Before"));
        assert_eq!(
            b[1],
            Block::Image {
                src: "/uploads/a.jpg".into(),
                alt: "The court".into(),
                width: Some(800.0),
                height: Some(450.0),
            }
        );
        assert_eq!(b[2], para("after"));
        let Block::Figure { body, caption } = &b[3] else {
            panic!("{b:?}")
        };
        assert!(
            matches!(&body[0], Block::Image { src, width: None, .. } if src == "https://x.com/b.png")
        );
        assert_eq!(kente_ui_proto::runs::plain(caption), "The bench");
        assert_eq!(b.len(), 4);
    }

    #[test]
    fn tables() {
        let b = parse(
            "<table><caption>Results</caption><thead><tr><th>Court<th>Cases</tr></thead><tbody><tr><td>Supreme<td><b>12</b><tr><td>High<td>40</tbody></table>",
        );
        let Block::Table { caption, rows } = &b[0] else {
            panic!("{b:?}")
        };
        assert_eq!(kente_ui_proto::runs::plain(caption), "Results");
        assert_eq!(rows.len(), 3);
        assert!(rows[0][0].header && !rows[1][0].header);
        assert_eq!(kente_ui_proto::runs::plain(&rows[1][1].runs), "12");
        assert!(rows[1][1].runs[0].bold);
        assert_eq!(kente_ui_proto::runs::plain(&rows[2][1].runs), "40");
        assert!(parse("<table></table>").is_empty());
    }

    #[test]
    fn embeds() {
        let b = parse(
            r#"<iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ?rel=0" title="Ruling explained" sandbox="allow-scripts"><p>fallback</p></iframe><iframe src="https://player.vimeo.com/video/76979871"></iframe><iframe src="//www.youtube-nocookie.com/embed/abc_DEF-1"></iframe><iframe src="http://insecure.example/x"></iframe><embed src="https://open.spotify.com/embed/track/1">"#,
        );
        assert_eq!(b.len(), 4, "{b:?}");
        let Block::Embed(yt) = &b[0] else { panic!() };
        assert_eq!(yt.provider, Some("YouTube"));
        assert_eq!(yt.url, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(
            yt.thumbnail.as_deref(),
            Some("https://img.youtube.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
        );
        assert_eq!(yt.title, "Ruling explained");
        let Block::Embed(v) = &b[1] else { panic!() };
        assert_eq!(v.provider, Some("Vimeo"));
        assert_eq!(v.url, "https://vimeo.com/76979871");
        let Block::Embed(n) = &b[2] else { panic!() };
        assert_eq!(n.url, "https://www.youtube.com/watch?v=abc_DEF-1");
        let Block::Embed(o) = &b[3] else { panic!() };
        assert_eq!(o.provider, None);
        assert_eq!(o.url, "https://open.spotify.com/embed/track/1");
    }

    #[test]
    fn scripts_styles_and_forms_go_with_their_content() {
        let b = parse(
            "<style>p { color: red }</style><p>Kept</p><script>document.write('<p>no</p>')</script><form><input value=x><button>Send</button></form><!-- note --><noscript>nope</noscript><svg><text>icon</text></svg>",
        );
        assert_eq!(b, vec![para("Kept")]);
        // A script with its end tag in another case, or none at all.
        assert_eq!(
            parse("<p>a</p><SCRIPT>x</ScRiPt><p>b</p>"),
            vec![para("a"), para("b")]
        );
        assert_eq!(parse("<p>a</p><script>never ends"), vec![para("a")]);
    }

    #[test]
    fn unknown_tags_show_their_words() {
        let b = parse(
            "<p>Filed under <x-tag>Law</x-tag> and <font color=red>Courts</font></p><custom>Loose</custom>",
        );
        assert_eq!(b, vec![para("Filed under Law and Courts"), para("Loose")]);
    }

    #[test]
    fn entities() {
        let b = parse(
            "<p>Tom &amp; Jerry &lt;3 &quot;q&quot; &#39;s &#x2019; &rsquo; &mdash; &copy;&nbsp;2026 &unknown; &amp a&b 5 < 6</p>",
        );
        assert_eq!(
            words(&b[0]),
            "Tom & Jerry <3 \"q\" 's \u{2019} \u{2019} \u{2014} \u{a9}\u{a0}2026 &unknown; &amp a&b 5 < 6"
        );
        assert_eq!(
            decode("&#0;&#xD800;&#99999999;"),
            "\u{fffd}\u{fffd}\u{fffd}"
        );
        // In attributes too.
        let b = parse("<a href=\"/s?a=1&amp;b=2\">x</a>");
        let Block::Para(r) = &b[0] else { panic!() };
        assert_eq!(r[0].link.as_deref(), Some("/s?a=1&b=2"));
    }

    #[test]
    fn malformed_html_is_forgiven() {
        // Unclosed paragraphs, stray end tags, a paragraph closed by a list.
        let b = parse("<p>One<p>Two</span></div><p>Three<ul><li>Item</ul></p>");
        assert_eq!(words(&b[0]), "One");
        assert_eq!(words(&b[1]), "Two");
        assert_eq!(words(&b[2]), "Three");
        assert!(matches!(b[3], Block::List { .. }));
        // Unclosed inline tags end with their block.
        let b = parse("<p><b>bold<p>plain</p>");
        assert_eq!(b[1], para("plain"));
        // Junk that isn't a tag, half tags, attributes without quotes.
        let b = parse("<p>a <b class=x id=y>b</b> <5 <a href=/x title='t'>c</a> <");
        assert_eq!(words(&b[0]), "a b <5 c <");
        // Never panics on nonsense.
        for s in [
            "<",
            "</",
            "<a",
            "<a href=",
            "<a href=\"",
            "<!--",
            "<p>&#x",
            "&",
            "<table><tr><td>x",
            "<ol><li><ol><li>",
        ] {
            let _ = parse(s);
        }
    }

    #[test]
    fn code_blocks_keep_their_lines() {
        let b = parse("<pre>\nfn main() {\n    go();\n}\n</pre>");
        assert_eq!(b, vec![Block::Code("fn main() {\n    go();\n}".into())]);
    }

    #[test]
    fn relative_addresses_resolve_against_the_page() {
        let base = Some("https://news.example/news/today?x=1");
        assert_eq!(
            resolve("/uploads/a.jpg", base),
            "https://news.example/uploads/a.jpg"
        );
        assert_eq!(resolve("b.jpg", base), "https://news.example/news/b.jpg");
        assert_eq!(
            resolve("//cdn.example/c.jpg", base),
            "https://cdn.example/c.jpg"
        );
        assert_eq!(resolve("#top", base), "https://news.example/news/today#top");
        assert_eq!(
            resolve("https://other.example/", base),
            "https://other.example/"
        );
        assert_eq!(resolve("mailto:a@b.c", base), "mailto:a@b.c");
        assert_eq!(resolve("/x", None), "/x");
        assert_eq!(
            resolve("x", Some("https://news.example")),
            "https://news.example/x"
        );
    }
}
