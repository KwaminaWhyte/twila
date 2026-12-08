//! Translations (ADR-024): which words an app shows, for `kente i18n
//! extract`, and the plural rules of the languages it may be shown in.
//!
//! Words are keyed by how they're written: `"Send to {name}"` is the key
//! `Send to {name}`, whatever `name` holds. A view's words written in the
//! view are templates (`i18n.text`); any other text a view shows is looked
//! up as it is when shown (`i18n.shown`), so text that comes from a
//! component's argument, a `state` or a function is found by following it
//! back to where it's written.

use std::collections::{HashMap, HashSet};

use crate::{Callee, Expr, FnId, Lit, Place, Program, UiId, UiMember};

/// One string to translate.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    /// From `plural(...)`: the key is its `other:` form, and a translation
    /// gives a form per plural category.
    pub plural: bool,
}

/// Every string the views of `p` show, in the order the program is
/// written. `p` must be lowered with words on ([`crate::lower_with`]).
pub fn strings(p: &Program) -> Vec<Entry> {
    let owner = owners(p);
    let mut f = Follow {
        p,
        keys: HashSet::new(),
        params: HashSet::new(),
        members: HashSet::new(),
        fns: HashSet::new(),
    };
    // Follow text back to where it's written until nothing new turns up.
    loop {
        let before = (f.keys.len(), f.params.len(), f.members.len(), f.fns.len());
        for (i, func) in p.fns.iter().enumerate() {
            let me = owner.get(&FnId(i as u32)).copied();
            func.body.walk(&mut |e| f.visit(e, me));
        }
        for &(u, k) in &f.members.clone() {
            if let Some(UiMember::State {
                init: Some(init), ..
            }) = p.ui(u).members.get(k as usize)
            {
                f.source(&p.fns[init.index()].body, Some(u));
            }
        }
        for &g in &f.fns.clone() {
            let me = owner.get(&g).copied();
            let body = &p.fns[g.index()].body;
            f.source(body, me);
            body.walk(&mut |e| {
                if let Expr::Return(x) = e {
                    f.source(x, me);
                }
            });
        }
        if before == (f.keys.len(), f.params.len(), f.members.len(), f.fns.len()) {
            break;
        }
    }
    // Then list them as the program is written.
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |key: &str, plural: bool, out: &mut Vec<Entry>| {
        if has_words(key) && seen.insert(key.to_string()) {
            out.push(Entry {
                key: key.to_string(),
                plural,
            });
        }
    };
    for func in &p.fns {
        func.body.walk(&mut |e| match e {
            Expr::Call {
                callee: Callee::Builtin(m, n),
                args,
                ..
            } if m == "global" && n == "plural" => {
                if let Some(key) = form_key(args.get(2)) {
                    add(&key, true, &mut out);
                }
            }
            Expr::Call {
                callee: Callee::Builtin(m, n),
                args,
                ..
            } if m == "i18n" && n == "text" => {
                if let Some(Some(Expr::Lit(Lit::Str(key)))) = args.first() {
                    add(key, false, &mut out);
                }
            }
            Expr::Lit(Lit::Str(s)) if f.keys.contains(s) => add(s, false, &mut out),
            Expr::Concat(parts) => {
                if let Some(key) = concat_key(p, parts).filter(|k| f.keys.contains(k)) {
                    add(&key, false, &mut out);
                }
            }
            _ => {}
        });
    }
    out
}

/// Text with a letter outside its holes: "10", "›" or "-{amount}" has
/// nothing to translate.
fn has_words(key: &str) -> bool {
    template(key)
        .pieces
        .iter()
        .any(|p| p.chars().any(char::is_alphabetic))
}

/// Text with holes, taken apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    /// The text around the holes: one more piece than holes.
    pub pieces: Vec<String>,
    /// Each hole as written: `name`, `cedis(total)`.
    pub holes: Vec<String>,
}

/// `Send to {name}` taken apart. `\{` and `\}` are braces; a hole may
/// hold braces of its own (`{xs.sum { it }}`).
pub fn template(text: &str) -> Template {
    let mut pieces = vec![String::new()];
    let mut holes = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let piece = pieces.last_mut().expect("never empty");
        match c {
            '\\' if matches!(chars.peek(), Some('{' | '}')) => {
                piece.extend(chars.next());
            }
            '{' => {
                let (mut depth, mut name, mut closed) = (1, String::new(), false);
                for c in chars.by_ref() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                closed = true;
                                break;
                            }
                        }
                        _ => {}
                    }
                    name.push(c);
                }
                if closed {
                    holes.push(name.trim().to_string());
                    pieces.push(String::new());
                } else {
                    piece.push('{');
                    piece.push_str(&name);
                }
            }
            c => piece.push(c),
        }
    }
    Template { pieces, holes }
}

/// The key of the text with holes `parts` makes, if the program writes it
/// (see [`Program::templates`]).
fn concat_key(p: &Program, parts: &[Expr]) -> Option<String> {
    let mut pieces = vec![String::new()];
    for part in parts {
        match part {
            Expr::Lit(Lit::Str(t)) => pieces.last_mut().expect("never empty").push_str(t),
            _ => pieces.push(String::new()),
        }
    }
    p.templates
        .iter()
        .find(|k| template(k).pieces == pieces)
        .cloned()
}

/// The key of a `plural(...)` form: `[key, values...]`.
fn form_key(form: Option<&Option<Expr>>) -> Option<String> {
    match form {
        Some(Some(Expr::List(items))) => match items.first() {
            Some(Expr::Lit(Lit::Str(k))) => Some(k.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Which app, screen or component each function belongs to, closures
/// included.
fn owners(p: &Program) -> HashMap<FnId, UiId> {
    let mut owner = HashMap::new();
    let mut todo: Vec<(FnId, UiId)> = Vec::new();
    for (i, u) in p.uis.iter().enumerate() {
        let id = UiId(i as u32);
        let mut fns: Vec<FnId> = [u.view, u.start, u.canvas].into_iter().flatten().collect();
        fns.extend(u.on.iter().map(|h| h.1));
        fns.extend(
            u.watches
                .iter()
                .flat_map(|w| w.values.iter().copied().chain([w.handler])),
        );
        for m in &u.members {
            match m {
                UiMember::State { init: Some(f), .. }
                | UiMember::Derived { compute: f, .. }
                | UiMember::Let { init: f, .. }
                | UiMember::Fn { func: f, .. } => fns.push(*f),
                _ => {}
            }
        }
        todo.extend(fns.into_iter().map(|f| (f, id)));
    }
    while let Some((f, u)) = todo.pop() {
        if owner.insert(f, u).is_some() {
            continue;
        }
        p.fns[f.index()].body.walk(&mut |e| {
            if let Expr::Closure(c, _) = e {
                todo.push((*c, u));
            }
        });
    }
    owner
}

struct Follow<'p> {
    p: &'p Program,
    /// Text written as it's shown.
    keys: HashSet<String>,
    /// Component parameters whose value is shown: (component, index).
    params: HashSet<(UiId, u32)>,
    /// `state`s whose value is shown.
    members: HashSet<(UiId, u32)>,
    /// Functions whose result is shown.
    fns: HashSet<FnId>,
}

impl Follow<'_> {
    /// One expression of a function of `me`.
    fn visit(&mut self, e: &Expr, me: Option<UiId>) {
        match e {
            Expr::Call {
                callee: Callee::Builtin(m, n),
                args,
                ..
            } if m == "i18n" && n == "shown" => {
                if let Some(Some(x)) = args.first() {
                    self.source(x, me);
                }
            }
            Expr::Call {
                callee: Callee::Ui(c),
                args,
                ..
            } => {
                for (k, a) in args.iter().enumerate() {
                    if let Some(a) = a
                        && self.params.contains(&(*c, k as u32))
                    {
                        self.source(a, me);
                    }
                }
            }
            // A picker's options are shown as they are.
            Expr::Call {
                callee: Callee::View(v, params),
                args,
                ..
            } if v == "Picker" => {
                let at = params.iter().position(|p| p == "options");
                if let Some(Some(Expr::List(items))) = at.and_then(|i| args.get(i)) {
                    for item in items {
                        if let Expr::Lit(Lit::Str(s)) = item {
                            self.keys.insert(s.clone());
                        }
                    }
                }
            }
            Expr::Assign(Place::Member(base, k), _, v) => {
                if let Some(u) = self.ui_of(base, me)
                    && self.members.contains(&(u, *k))
                {
                    self.source(v, me);
                }
            }
            _ => {}
        }
    }

    /// The instance `base` names: the app, or the function's own.
    fn ui_of(&self, base: &Expr, me: Option<UiId>) -> Option<UiId> {
        match base {
            Expr::App => self.p.app,
            Expr::Local(_) => me,
            _ => None,
        }
    }

    /// `e`'s value is shown: note where each value it can have comes from.
    fn source(&mut self, e: &Expr, me: Option<UiId>) {
        match e {
            Expr::If(_, t, f) | Expr::IfLet(_, _, t, f) => {
                self.source(t, me);
                self.source(f, me);
            }
            Expr::Match(_, arms) => arms.iter().for_each(|a| self.source(&a.body, me)),
            Expr::Block(es) => {
                if let Some(last) = es.last() {
                    self.source(last, me);
                }
            }
            Expr::Lit(Lit::Str(s)) => {
                self.keys.insert(s.clone());
            }
            // Text with holes built here: matched when shown (ADR-024).
            Expr::Concat(parts) => {
                if let Some(key) = concat_key(self.p, parts) {
                    self.keys.insert(key);
                }
            }
            Expr::Deref(x) => self.source(x, me),
            Expr::UiParam(base, k) => {
                if let Some(u) = self.ui_of(base, me) {
                    self.params.insert((u, *k));
                }
            }
            Expr::Member(base, k) => {
                if let Some(u) = self.ui_of(base, me) {
                    self.members.insert((u, *k));
                }
            }
            Expr::Call {
                callee: Callee::Fn(f),
                ..
            } => {
                self.fns.insert(*f);
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------ plural rules

/// The plural categories of `language` (CLDR), for whole numbers, in the
/// order a translation file lists them.
pub fn categories(language: &str) -> &'static [&'static str] {
    match base(language) {
        "ar" => &["zero", "one", "two", "few", "many", "other"],
        "he" | "iw" => &["one", "two", "other"],
        "ru" | "uk" | "pl" | "be" | "lt" => &["one", "few", "many", "other"],
        "cs" | "sk" => &["one", "few", "other"],
        "cy" => &["zero", "one", "two", "few", "many", "other"],
        "ga" => &["one", "two", "few", "many", "other"],
        "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" | "yo" | "ig" | "my" | "lo" | "km" => {
            &["other"]
        }
        _ => &["one", "other"],
    }
}

/// The CLDR plural category of the whole number `n` in `language`.
pub fn category(language: &str, n: i64) -> &'static str {
    let n = n.unsigned_abs();
    let (m10, m100) = (n % 10, n % 100);
    match base(language) {
        "ar" => match (n, m100) {
            (0, _) => "zero",
            (1, _) => "one",
            (2, _) => "two",
            (_, 3..=10) => "few",
            (_, 11..=99) => "many",
            _ => "other",
        },
        "he" | "iw" => match n {
            1 => "one",
            2 => "two",
            _ => "other",
        },
        "ru" | "uk" | "be" => {
            if m10 == 1 && m100 != 11 {
                "one"
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                "few"
            } else {
                "many"
            }
        }
        "pl" => {
            if n == 1 {
                "one"
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                "few"
            } else {
                "many"
            }
        }
        "lt" => {
            if m10 == 1 && !(11..=19).contains(&m100) {
                "one"
            } else if (2..=9).contains(&m10) && !(11..=19).contains(&m100) {
                "few"
            } else {
                "other"
            }
        }
        "cs" | "sk" => match n {
            1 => "one",
            2..=4 => "few",
            _ => "other",
        },
        "cy" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            3 => "few",
            6 => "many",
            _ => "other",
        },
        "ga" => match n {
            1 => "one",
            2 => "two",
            3..=6 => "few",
            7..=10 => "many",
            _ => "other",
        },
        // One for 0 and 1.
        "fr" | "pt" | "hi" | "fa" | "bn" | "gu" | "kn" | "mr" | "zu" | "am" | "ak" | "ln"
        | "ti" | "wa" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" | "yo" | "ig" | "my" | "lo" | "km" => {
            "other"
        }
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

/// `fr` of `fr-CA` or `fr_CA`, lowercase.
fn base(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or(language)
}

/// Languages read from the right.
pub fn right_to_left(language: &str) -> bool {
    matches!(
        base(language).to_ascii_lowercase().as_str(),
        "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "ug" | "yi" | "dv" | "ckb"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_categories() {
        assert_eq!(category("en", 1), "one");
        assert_eq!(category("en", 0), "other");
        assert_eq!(category("fr-FR", 0), "one");
        assert_eq!(category("fr", 2), "other");
        assert_eq!(category("ar", 0), "zero");
        assert_eq!(category("ar", 2), "two");
        assert_eq!(category("ar", 105), "few");
        assert_eq!(category("ar", 11), "many");
        assert_eq!(category("ar", 100), "other");
        assert_eq!(category("ru", 21), "one");
        assert_eq!(category("ru", 22), "few");
        assert_eq!(category("ru", 12), "many");
        assert_eq!(category("ja", 1), "other");
        for lang in [
            "en", "fr", "ar", "ru", "pl", "cs", "he", "ja", "cy", "ga", "lt",
        ] {
            for n in 0..200 {
                assert!(categories(lang).contains(&category(lang, n)), "{lang} {n}");
            }
        }
    }

    #[test]
    fn templates() {
        let t = template("{cedis(xs.sum { it })} this {period}, \\{not a hole\\}");
        assert_eq!(t.holes, ["cedis(xs.sum { it })", "period"]);
        assert_eq!(t.pieces, ["", " this ", ", {not a hole}"]);
        assert!(!has_words("-{amount} ›"));
        assert!(has_words("Send to {name}"));
    }

    #[test]
    fn right_to_left_languages() {
        assert!(right_to_left("ar-EG"));
        assert!(right_to_left("he"));
        assert!(!right_to_left("fr"));
    }
}
