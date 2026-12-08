//! `docs_search`: the docs split into sections under their headings, and a
//! small keyword search over them. Answers stay short: a few sections, each
//! cut to a page.

include!(concat!(env!("OUT_DIR"), "/docs.rs"));

/// One part of a docs page: the headings above it and its text.
#[derive(Clone, Debug)]
pub struct Section {
    /// Where it comes from: `docs/02-language.md`, `site/docs/docs/views.md`.
    pub source: &'static str,
    /// `Building UI > Built-in views`.
    pub heading: String,
    pub text: String,
}

/// Longest text one section gives back.
const SHOWN: usize = 1500;
/// Sections longer than this are split at blank lines.
const CHUNK: usize = 1800;

/// Every section of the embedded docs.
pub fn sections() -> Vec<Section> {
    DOCS.iter()
        .flat_map(|(source, text)| split(source, text))
        .collect()
}

/// The sections of one Markdown page.
pub fn split(source: &'static str, text: &str) -> Vec<Section> {
    let text = strip_front_matter(text);
    let mut out = Vec::new();
    // The headings above the current line, by level.
    let mut trail: Vec<(usize, String)> = Vec::new();
    let mut body = String::new();
    let mut fenced = false;
    let flush = |trail: &[(usize, String)], body: &mut String, out: &mut Vec<Section>| {
        if body.trim().is_empty() {
            body.clear();
            return;
        }
        // The page's title only when there's nothing under it.
        let deeper = trail.iter().any(|(l, _)| *l > 1);
        let heading = trail
            .iter()
            .filter(|(l, _)| *l > 1 || !deeper)
            .map(|(_, h)| h.as_str())
            .collect::<Vec<_>>()
            .join(" > ");
        for part in chunks(body) {
            out.push(Section {
                source,
                heading: heading.clone(),
                text: part,
            });
        }
        body.clear();
    };
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let level = line.bytes().take_while(|b| *b == b'#').count();
        if !fenced && (1..=4).contains(&level) && line.as_bytes().get(level) == Some(&b' ') {
            flush(&trail, &mut body, &mut out);
            let title = line[level..].trim().to_string();
            trail.retain(|(l, _)| *l < level);
            trail.push((level, title));
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    flush(&trail, &mut body, &mut out);
    out
}

fn strip_front_matter(text: &str) -> &str {
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---\n")
    {
        return &rest[end + 5..];
    }
    text
}

/// A long section in parts of about [`CHUNK`] bytes, split at blank lines
/// outside code blocks.
fn chunks(body: &str) -> Vec<String> {
    let body = body.trim();
    if body.len() <= CHUNK {
        return vec![body.to_string()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut fenced = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.trim().is_empty() && cur.len() >= CHUNK / 2 {
            out.push(std::mem::take(&mut cur).trim().to_string());
            continue;
        }
        cur.push_str(line);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Words that say nothing about what's wanted.
const STOP: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "can", "do", "does", "for", "from", "how",
    "i", "in", "is", "it", "twila", "of", "on", "or", "the", "to", "use", "what", "when", "with",
    "my", "me", "you", "this", "that",
];

fn terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = query
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && !STOP.contains(&w.as_str()))
        .collect();
    out.dedup();
    out
}

/// The `limit` sections that best match `query`, best first.
pub fn search<'a>(all: &'a [Section], query: &str, limit: usize) -> Vec<&'a Section> {
    let words = terms(query);
    if words.is_empty() {
        return Vec::new();
    }
    let phrase = query.trim().to_lowercase();
    let mut scored: Vec<(f64, usize)> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let heading = s.heading.to_lowercase();
        let text = s.text.to_lowercase();
        let mut score = 0.0;
        let mut matched = 0;
        for w in &words {
            let in_text = text.matches(w.as_str()).count().min(6) as f64;
            let in_heading = heading.contains(w.as_str());
            if in_text > 0.0 || in_heading {
                matched += 1;
            }
            score += in_text + if in_heading { 6.0 } else { 0.0 };
            if s.source.contains(w.as_str()) {
                score += 2.0;
            }
        }
        if matched == 0 {
            continue;
        }
        // Sections with every word come first.
        score += (matched * matched) as f64 * 4.0;
        if words.len() > 1 && text.contains(&phrase) {
            score += 10.0;
        }
        // The language reference is the source of truth.
        if s.source.starts_with("docs/02") {
            score += 1.0;
        }
        scored.push((score, i));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, i)| &all[i])
        .collect()
}

/// Search results as short Markdown.
pub fn render(found: &[&Section], query: &str) -> String {
    if found.is_empty() {
        return format!(
            "No docs section matches \"{query}\". Try other words, such as a view's name (`List`), a keyword (`stored state`) or an error code (`E0204`)."
        );
    }
    let mut out = String::new();
    for s in found {
        let heading = if s.heading.is_empty() {
            s.source.to_string()
        } else {
            s.heading.clone()
        };
        out.push_str(&format!("## {heading}\n_{}_\n\n", s.source));
        out.push_str(&cut(&s.text, SHOWN));
        out.push_str("\n\n");
    }
    out.trim_end().to_string() + "\n"
}

/// `text` cut at a line end before `max` bytes, closing an open code block.
fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut out = String::new();
    let mut fenced = false;
    for line in text.lines() {
        if out.len() + line.len() > max {
            break;
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        out.push_str(line);
        out.push('\n');
    }
    if fenced {
        out.push_str("```\n");
    }
    out.push_str("(cut short: the rest is in the file named above)");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_at_headings_outside_code() {
        let page = "---\ntitle: x\n---\n# Top\nintro\n## Lists\nList text\n```twl\n# not a heading\n```\n### Swipe\nswipe text\n## Next\nmore\n";
        let s = split("p.md", page);
        let heads: Vec<&str> = s.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(heads, ["Top", "Lists", "Lists > Swipe", "Next"]);
        assert!(s[1].text.contains("# not a heading"));
    }

    #[test]
    fn finds_the_section_about_a_view() {
        let all = sections();
        assert!(all.len() > 100, "{}", all.len());
        let found = search(&all, "TextField placeholder", 3);
        assert!(!found.is_empty());
        assert!(
            found.iter().any(|s| s.text.contains("TextField")),
            "{:?}",
            found.iter().map(|s| &s.heading).collect::<Vec<_>>()
        );
        let text = render(&found, "TextField placeholder");
        assert!(text.len() < 3 * (SHOWN + 300), "{}", text.len());
    }

    #[test]
    fn nothing_found_says_what_to_try() {
        let all = sections();
        assert!(render(&search(&all, "the of", 5), "the of").starts_with("No docs section"));
    }
}
