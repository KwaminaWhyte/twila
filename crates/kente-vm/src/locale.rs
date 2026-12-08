//! The language the app shows (ADR-024): its translations, plural forms,
//! and how it writes numbers, money and dates.

use std::collections::HashMap;

use kente_bytecode::mir::i18n;

use crate::value::{Value, date_parts, money_decimals};

/// A locale: the phone's, or a test's `launch(..., locale: "fr")`.
#[derive(Debug)]
pub struct Locale {
    /// As the phone gives it: "fr-FR", "ar", "en-GH".
    pub code: String,
    /// "fr", "ar", "en".
    pub language: String,
    /// Read from the right: Arabic, Hebrew, Persian, Urdu.
    pub rtl: bool,
    /// The translation file used, if any: `fr` for "fr-CA".
    pub file: Option<String>,
    /// Why the translation file couldn't be read.
    pub problem: Option<String>,
    table: HashMap<String, Words>,
    /// The translated keys with holes, taken apart, longest first.
    patterns: Vec<(String, i18n::Template)>,
    group: &'static str,
    decimal: &'static str,
    /// "1 295,50 GHS" rather than "GHS 1,295.50".
    money_after: bool,
}

/// A translation: text, or a form per plural category.
#[derive(Debug)]
enum Words {
    Text(String),
    Forms(Vec<(String, String)>),
}

impl Default for Locale {
    fn default() -> Self {
        Locale::new("en", &[])
    }
}

impl Locale {
    /// The locale `code`, with its translation from `files` ((code, JSON
    /// text)): the file for the code itself, else one for its language.
    pub fn new(code: &str, files: &[(String, String)]) -> Locale {
        let code = code.trim().replace('_', "-");
        let code = if code.is_empty() {
            "en".to_string()
        } else {
            code
        };
        let language = code.split('-').next().unwrap_or("en").to_ascii_lowercase();
        let lang_of = |c: &str| {
            c.split(['-', '_'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        let file = files
            .iter()
            .find(|(c, _)| c.replace('_', "-").eq_ignore_ascii_case(&code))
            .or_else(|| {
                files
                    .iter()
                    .find(|(c, _)| c.eq_ignore_ascii_case(&language))
            })
            .or_else(|| files.iter().find(|(c, _)| lang_of(c) == language));
        let (mut table, mut problem) = (HashMap::new(), None);
        if let Some((c, text)) = file {
            match parse(text) {
                Ok(t) => table = t,
                Err(e) => problem = Some(format!("locales/{c}.json {e}")),
            }
        }
        let (group, decimal, money_after) = numbers(&language);
        let mut patterns: Vec<(String, i18n::Template)> = table
            .keys()
            .map(|k| (k.clone(), i18n::template(k)))
            .filter(|(_, t)| !t.holes.is_empty())
            .collect();
        // The most specific first: more fixed text to match.
        patterns.sort_by_key(|(k, t)| (std::cmp::Reverse(t.pieces.concat().len()), k.clone()));
        Locale {
            patterns,
            rtl: i18n::right_to_left(&language),
            file: file.map(|f| f.0.clone()),
            code,
            language,
            problem,
            table,
            group,
            decimal,
            money_after,
        }
    }

    /// The translation of `text` as it is, if there is one.
    pub fn translate(&self, text: &str) -> Option<&str> {
        match self.table.get(text)? {
            Words::Text(t) if !t.is_empty() => Some(t),
            Words::Forms(forms) => forms
                .iter()
                .find(|f| f.0 == "other" && !f.1.is_empty())
                .map(|f| f.1.as_str()),
            _ => None,
        }
    }

    /// Text a view shows that wasn't written there (it came from a
    /// `state`, an argument or a function), translated: as it is, or else
    /// by the first translated template it fits (`{total} this week`).
    pub fn shown(&self, text: &str) -> Option<String> {
        if let Some(t) = self.translate(text) {
            return Some(t.to_string());
        }
        self.patterns.iter().find_map(|(key, t)| {
            let values = captures(t, text)?;
            Some(fill(self.translate(key)?, &t.holes, &values))
        })
    }

    /// The words of the template `key` (`Send to {name}`), translated, with
    /// its holes filled from `values`.
    pub fn text(&self, key: &str, values: &[Value]) -> String {
        let names = holes(key);
        fill(self.translate(key).unwrap_or(key), &names, values)
    }

    /// `plural(count, one:, other:, zero:)`: each form is `[key, values...]`.
    pub fn plural(&self, count: i64, one: &Value, other: &Value, zero: &Value) -> String {
        let mut names = Vec::new();
        let mut values = Vec::new();
        let mut key_of = |form: &Value| -> Option<String> {
            let Value::List(items) = form else {
                return None;
            };
            let key = items.first()?.to_string();
            for (name, v) in holes(&key).into_iter().zip(items.iter().skip(1)) {
                names.push(name);
                values.push(v.clone());
            }
            Some(key)
        };
        let other_key = key_of(other).unwrap_or_default();
        let one_key = key_of(one);
        let zero_key = key_of(zero);
        let translated = match self.table.get(&other_key) {
            Some(Words::Forms(forms)) => {
                let form = |cat: &str| {
                    forms
                        .iter()
                        .find(|f| f.0 == cat && !f.1.is_empty())
                        .map(|f| f.1.as_str())
                };
                (if count == 0 { form("zero") } else { None })
                    .or_else(|| form(i18n::category(&self.language, count)))
                    .or_else(|| form("other"))
            }
            Some(Words::Text(t)) if !t.is_empty() => Some(t.as_str()),
            _ => None,
        };
        let text = match translated {
            Some(t) => t.to_string(),
            // The source's own forms, in English's categories.
            None => match (count, &zero_key, &one_key) {
                (0, Some(z), _) => z.clone(),
                (1, _, Some(o)) => o.clone(),
                _ => other_key,
            },
        };
        fill(&text, &names, &values)
    }

    /// Digits grouped in threes: "1,234,567", "1 234 567".
    fn group_digits(&self, digits: &str) -> String {
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push_str(self.group);
            }
            out.push(c);
        }
        out
    }

    /// `n.format()`.
    pub fn int(&self, n: i64) -> String {
        let g = self.group_digits(&n.unsigned_abs().to_string());
        if n < 0 { format!("-{g}") } else { g }
    }

    /// `x.format(decimals: places)`: grouped, with exactly that many places.
    pub fn places(&self, x: f64, places: usize) -> String {
        let s = format!("{:.*}", places, x.abs());
        let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
        let sign = if x < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
            "-"
        } else {
            ""
        };
        let whole = self.group_digits(whole);
        if frac.is_empty() {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}{}{frac}", self.decimal)
        }
    }

    /// `x.format()`: up to two places, none that are zero.
    pub fn float(&self, x: f64) -> String {
        let s = self.places(x, 2);
        match s.rsplit_once(self.decimal) {
            Some((whole, frac)) => {
                let frac = frac.trim_end_matches('0');
                if frac.is_empty() {
                    whole.to_string()
                } else {
                    format!("{whole}{}{frac}", self.decimal)
                }
            }
            None => s,
        }
    }

    /// `money.format()`: "GHS 1,295.50", or "1 295,50 GHS" in French.
    pub fn money(&self, minor: i64, currency: &str) -> String {
        let d = money_decimals(currency);
        let scale = 10f64.powi(d as i32);
        let amount = self.places(minor as f64 / scale, d as usize);
        if self.money_after {
            format!("{amount}\u{a0}{currency}")
        } else {
            format!("{currency} {amount}")
        }
    }

    /// `date.format()`: "4 Dec 2026", "Dec 4, 2026" in the US, "4 déc.
    /// 2026" in French.
    pub fn date(&self, t: f64) -> String {
        let (y, m, d, ..) = date_parts(t);
        let mon = months(&self.language)[(m - 1).clamp(0, 11) as usize];
        match self.language.as_str() {
            "en" if self.code.eq_ignore_ascii_case("en-US") => format!("{mon} {d}, {y}"),
            "de" => format!("{d}. {mon} {y}"),
            _ => format!("{d} {mon} {y}"),
        }
    }
}

/// How a language writes numbers: (thousands, decimal point, money's
/// code after the amount).
fn numbers(language: &str) -> (&'static str, &'static str, bool) {
    match language {
        "fr" => ("\u{202f}", ",", true),
        "de" | "es" | "it" | "nl" | "pt" | "id" | "tr" | "da" | "el" | "ro" | "hr" | "sl"
        | "sr" => (".", ",", true),
        "ru" | "uk" | "pl" | "cs" | "sk" | "sv" | "fi" | "nb" | "no" | "hu" | "bg" | "lt"
        | "lv" | "et" => ("\u{a0}", ",", true),
        _ => (",", ".", false),
    }
}

/// Short month names.
fn months(language: &str) -> [&'static str; 12] {
    match language {
        "fr" => [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ],
        "es" => [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
        ],
        "pt" => [
            "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
            "dez.",
        ],
        "de" => [
            "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.",
            "Dez.",
        ],
        "it" => [
            "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
        ],
        "nl" => [
            "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
        ],
        "sw" => [
            "Jan", "Feb", "Mac", "Apr", "Mei", "Jun", "Jul", "Ago", "Sep", "Okt", "Nov", "Des",
        ],
        "ar" => [
            "يناير",
            "فبراير",
            "مارس",
            "أبريل",
            "مايو",
            "يونيو",
            "يوليو",
            "أغسطس",
            "سبتمبر",
            "أكتوبر",
            "نوفمبر",
            "ديسمبر",
        ],
        _ => [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
    }
}

/// A translation file: `{"Sign in": "Se connecter", "{n} accounts":
/// {"one": "{n} compte", "other": "{n} comptes"}}`.
fn parse(text: &str) -> Result<HashMap<String, Words>, String> {
    let Some(Value::Map(entries)) = crate::json::parse(text) else {
        return Err("isn't a JSON object of translations".into());
    };
    let mut out = HashMap::new();
    for (k, v) in entries.iter() {
        let words = match v {
            Value::Str(s) => Words::Text(s.to_string()),
            Value::Map(forms) => Words::Forms(
                forms
                    .iter()
                    .map(|(c, f)| (c.to_string(), f.to_string()))
                    .collect(),
            ),
            Value::None => continue,
            _ => return Err(format!("gives \"{k}\" something that isn't text")),
        };
        out.insert(k.to_string(), words);
    }
    Ok(out)
}

/// The holes of a template, as written: `["name"]` for `Send to {name}`.
pub fn holes(key: &str) -> Vec<String> {
    i18n::template(key).holes
}

/// `text` with each `{hole}` replaced by the value of the hole of that
/// name in `names`; `\{` and `\}` are braces.
pub fn fill(text: &str, names: &[String], values: &[Value]) -> String {
    let t = i18n::template(text);
    let mut out = t.pieces[0].clone();
    for (hole, piece) in t.holes.iter().zip(&t.pieces[1..]) {
        match names
            .iter()
            .position(|n| n == hole)
            .and_then(|i| values.get(i))
        {
            Some(v) => out.push_str(&v.to_string()),
            None => {
                out.push('{');
                out.push_str(hole);
                out.push('}');
            }
        }
        out.push_str(piece);
    }
    out
}

/// What fills the holes of `t` to make `s`, if anything does: like a
/// text pattern, each hole takes the shortest text that lets the rest
/// match. Holes side by side can't be told apart, so never match.
fn captures(t: &i18n::Template, s: &str) -> Option<Vec<Value>> {
    let p = &t.pieces;
    if t.holes.is_empty() {
        return None;
    }
    let mut rest = s.strip_prefix(p[0].as_str())?;
    let mut out = Vec::new();
    for (i, piece) in p.iter().enumerate().skip(1) {
        if i == p.len() - 1 {
            out.push(Value::str(rest.strip_suffix(piece.as_str())?));
        } else {
            if piece.is_empty() {
                return None;
            }
            let at = rest.find(piece.as_str())?;
            out.push(Value::str(&rest[..at]));
            rest = &rest[at + piece.len()..];
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr() -> Locale {
        Locale::new(
            "fr-FR",
            &[(
                "fr".into(),
                r#"{"Sign in": "Se connecter", "Send to {name}": "Envoyer à {name}",
                    "{n} accounts": {"one": "{n} compte", "other": "{n} comptes"},
                    "Later": ""}"#
                    .into(),
            )],
        )
    }

    fn form(key: &str, values: &[Value]) -> Value {
        let mut items = vec![Value::str(key)];
        items.extend(values.iter().cloned());
        Value::list(items)
    }

    #[test]
    fn translates_by_how_text_is_written() {
        let l = fr();
        assert_eq!(l.file.as_deref(), Some("fr"));
        assert_eq!(l.text("Sign in", &[]), "Se connecter");
        assert_eq!(
            l.text("Send to {name}", &[Value::str("Ama")]),
            "Envoyer à Ama"
        );
        // Untranslated, or empty: the text as written.
        assert_eq!(l.text("Hello {name}", &[Value::str("Ama")]), "Hello Ama");
        assert_eq!(l.text("Later", &[]), "Later");
        assert_eq!(l.text("a \\{b\\}", &[]), "a {b}");
        assert_eq!(l.translate("Sign in"), Some("Se connecter"));
        // Built elsewhere, it still fits the template.
        assert_eq!(l.shown("Send to Kofi").as_deref(), Some("Envoyer à Kofi"));
        assert_eq!(l.shown("Send to"), None);
    }

    #[test]
    fn plural_forms() {
        let l = fr();
        let n = |c: i64| {
            let one = form("{n} account", &[Value::Int(c)]);
            let other = form("{n} accounts", &[Value::Int(c)]);
            l.plural(c, &one, &other, &Value::None)
        };
        // French: one for 0 and 1.
        assert_eq!(n(0), "0 compte");
        assert_eq!(n(1), "1 compte");
        assert_eq!(n(3), "3 comptes");
        let en = Locale::default();
        let one = form("One account", &[]);
        let other = form("{n} accounts", &[Value::Int(3)]);
        let zero = form("No accounts", &[]);
        assert_eq!(en.plural(1, &one, &other, &zero), "One account");
        assert_eq!(en.plural(0, &one, &other, &zero), "No accounts");
        assert_eq!(en.plural(3, &one, &other, &zero), "3 accounts");
    }

    #[test]
    fn numbers_money_and_dates() {
        let en = Locale::default();
        let fr = fr();
        let de = Locale::new("de", &[]);
        assert_eq!(en.int(1234567), "1,234,567");
        assert_eq!(fr.int(-1234), "-1\u{202f}234");
        assert_eq!(en.float(1175.5), "1,175.5");
        assert_eq!(fr.float(1175.5), "1\u{202f}175,5");
        assert_eq!(de.places(1175.5, 2), "1.175,50");
        assert_eq!(en.money(129550, "GHS"), "GHS 1,295.50");
        assert_eq!(fr.money(129550, "GHS"), "1\u{202f}295,50\u{a0}GHS");
        // 2026-12-04
        let t = 1_796_342_400.0;
        assert_eq!(en.date(t), "4 Dec 2026");
        assert_eq!(Locale::new("en_US", &[]).date(t), "Dec 4, 2026");
        assert_eq!(fr.date(t), "4 déc. 2026");
        assert!(Locale::new("ar-EG", &[]).rtl);
        assert!(!fr.rtl);
    }

    #[test]
    fn a_broken_file_says_so() {
        let l = Locale::new("fr", &[("fr".into(), "[1, 2]".into())]);
        assert!(l.problem.is_some());
        assert_eq!(l.text("Sign in", &[]), "Sign in");
    }
}
