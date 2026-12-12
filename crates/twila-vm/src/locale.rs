//! The language the app shows (ADR-024): its translations, plural forms,
//! and how it writes numbers, money and dates.

use std::collections::HashMap;

use twila_bytecode::mir::i18n;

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
        // An empty list's `sum`: no currency yet.
        if currency.is_empty() {
            amount
        } else if self.money_after {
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
            "en" if self.us() => format!("{mon} {d}, {y}"),
            "de" => format!("{d}. {mon} {y}"),
            _ => format!("{d} {mon} {y}"),
        }
    }

    fn us(&self) -> bool {
        self.code.eq_ignore_ascii_case("en-US")
    }

    /// `date.format(style)` (`DateStyle` in std/core.twl): `date`, `long`,
    /// `weekday`, `time`, `dateAndTime`, or `relative` to `now`.
    pub fn date_as(&self, t: f64, style: &str, now: f64) -> String {
        match style {
            "long" => self.long_date(t),
            "weekday" => self.weekday(t).to_string(),
            "month" => {
                let m = date_parts(t).1;
                long_months(&self.language)[(m - 1).clamp(0, 11) as usize].to_string()
            }
            "time" => self.time(t),
            "dateAndTime" => format!("{}, {}", self.date(t), self.time(t)),
            "relative" => self.relative(t, now),
            _ => self.date(t),
        }
    }

    /// "Monday", "lundi".
    fn weekday(&self, t: f64) -> &'static str {
        let wd = date_parts(t).6;
        weekdays(&self.language)[(wd - 1).clamp(0, 6) as usize]
    }

    /// "Monday, 8 December 2026", "Monday, December 8, 2026" in the US,
    /// "lundi 8 décembre 2026" in French.
    fn long_date(&self, t: f64) -> String {
        let (y, m, d, ..) = date_parts(t);
        let mon = long_months(&self.language)[(m - 1).clamp(0, 11) as usize];
        let wd = self.weekday(t);
        match self.language.as_str() {
            "en" if self.us() => format!("{wd}, {mon} {d}, {y}"),
            "es" | "pt" => format!("{wd}, {d} de {mon} de {y}"),
            "de" => format!("{wd}, {d}. {mon} {y}"),
            "fr" | "it" | "nl" => format!("{wd} {d} {mon} {y}"),
            "ar" => format!("{wd}، {d} {mon} {y}"),
            _ => format!("{wd}, {d} {mon} {y}"),
        }
    }

    /// The time of day: "2:30 PM" in English, "14:30" elsewhere.
    fn time(&self, t: f64) -> String {
        let (_, _, _, h, m, ..) = date_parts(t);
        if self.language == "en" {
            let half = if h < 12 { "AM" } else { "PM" };
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            format!("{h12}:{m:02} {half}")
        } else {
            format!("{h:02}:{m:02}")
        }
    }

    /// How long ago `t` was, or how soon it comes, from `now`: "just now",
    /// "5 min ago", "3 h ago", "yesterday", "4 days ago" ("in 5 min",
    /// "tomorrow" ahead); a week or more away, the date.
    pub fn relative(&self, t: f64, now: f64) -> String {
        let w = relative_words(&self.language);
        let gap = t - now;
        let ahead = gap > 0.0;
        let secs = gap.abs();
        let days = local_day(t) - local_day(now);
        let n = |x: f64| self.int(x.floor() as i64);
        let pick = |ago: &str, ahead_: &str, x: f64| {
            if ahead { ahead_ } else { ago }.replace("{n}", &n(x))
        };
        if secs < 60.0 {
            w.now.to_string()
        } else if secs < 3600.0 {
            pick(w.min_ago, w.in_min, secs / 60.0)
        } else if days == 0 {
            pick(w.h_ago, w.in_h, secs / 3600.0)
        } else if days == -1 {
            w.yesterday.to_string()
        } else if days == 1 {
            w.tomorrow.to_string()
        } else if days.abs() < 7 {
            pick(w.days_ago, w.in_days, days.abs() as f64)
        } else {
            self.date(t)
        }
    }
}

impl Locale {
    /// `d.format()`: "1 h 5 min", "45 s", "2 days" in English, the same
    /// units in the phone's language ("2 jours", "siku 2").
    pub fn duration(&self, s: f64) -> String {
        let (day, days, h, min, sec, before) = match self.language.as_str() {
            "fr" => ("jour", "jours", "h", "min", "s", false),
            "es" => ("día", "días", "h", "min", "s", false),
            "pt" => ("dia", "dias", "h", "min", "s", false),
            "de" => ("Tag", "Tage", "Std.", "Min.", "Sek.", false),
            "it" => ("giorno", "giorni", "h", "min", "s", false),
            "nl" => ("dag", "dagen", "uur", "min", "s", false),
            "sw" => ("siku", "siku", "saa", "dakika", "sekunde", true),
            "ar" => ("يوم", "أيام", "ساعة", "دقيقة", "ثانية", false),
            _ => return crate::value::duration_text(s),
        };
        // A number and its unit: "2 jours", or "siku 2" where the unit leads.
        let part = |n: String, unit: &str| {
            if before {
                format!("{unit} {n}")
            } else {
                format!("{n} {unit}")
            }
        };
        let neg = if s < 0.0 { "-" } else { "" };
        let s = s.abs();
        let (d, hh, m) = (
            (s / 86_400.0).floor(),
            (s % 86_400.0 / 3600.0).floor(),
            (s % 3600.0 / 60.0).floor(),
        );
        let n = |x: f64| self.int(x as i64);
        let text = if d >= 1.0 {
            let unit = if d == 1.0 { day } else { days };
            if hh >= 1.0 {
                format!("{} {}", part(n(d), unit), part(n(hh), h))
            } else {
                part(n(d), unit)
            }
        } else if hh >= 1.0 {
            if m >= 1.0 {
                format!("{} {}", part(n(hh), h), part(n(m), min))
            } else {
                part(n(hh), h)
            }
        } else if m >= 1.0 {
            part(n(m), min)
        } else {
            let tenths = (s * 10.0).round() / 10.0;
            let x = if tenths.fract() == 0.0 {
                n(tenths)
            } else {
                self.places(tenths, 1)
            };
            part(x, sec)
        };
        format!("{neg}{text}")
    }
}

/// The day `t` falls on where the phone is, counted from 1970-01-01.
fn local_day(t: f64) -> i64 {
    let (y, m, d, ..) = date_parts(t);
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The words of relative time; `{n}` is the number.
struct Relative {
    now: &'static str,
    min_ago: &'static str,
    h_ago: &'static str,
    yesterday: &'static str,
    days_ago: &'static str,
    in_min: &'static str,
    in_h: &'static str,
    tomorrow: &'static str,
    in_days: &'static str,
}

fn relative_words(language: &str) -> Relative {
    let r = |w: [&'static str; 9]| Relative {
        now: w[0],
        min_ago: w[1],
        h_ago: w[2],
        yesterday: w[3],
        days_ago: w[4],
        in_min: w[5],
        in_h: w[6],
        tomorrow: w[7],
        in_days: w[8],
    };
    r(match language {
        "fr" => [
            "à l'instant",
            "il y a {n} min",
            "il y a {n} h",
            "hier",
            "il y a {n} jours",
            "dans {n} min",
            "dans {n} h",
            "demain",
            "dans {n} jours",
        ],
        "es" => [
            "ahora",
            "hace {n} min",
            "hace {n} h",
            "ayer",
            "hace {n} días",
            "dentro de {n} min",
            "dentro de {n} h",
            "mañana",
            "dentro de {n} días",
        ],
        "pt" => [
            "agora",
            "há {n} min",
            "há {n} h",
            "ontem",
            "há {n} dias",
            "em {n} min",
            "em {n} h",
            "amanhã",
            "em {n} dias",
        ],
        "de" => [
            "gerade eben",
            "vor {n} Min.",
            "vor {n} Std.",
            "gestern",
            "vor {n} Tagen",
            "in {n} Min.",
            "in {n} Std.",
            "morgen",
            "in {n} Tagen",
        ],
        "it" => [
            "ora",
            "{n} min fa",
            "{n} h fa",
            "ieri",
            "{n} giorni fa",
            "tra {n} min",
            "tra {n} h",
            "domani",
            "tra {n} giorni",
        ],
        "nl" => [
            "zojuist",
            "{n} min geleden",
            "{n} uur geleden",
            "gisteren",
            "{n} dagen geleden",
            "over {n} min",
            "over {n} uur",
            "morgen",
            "over {n} dagen",
        ],
        "sw" => [
            "sasa hivi",
            "dakika {n} zilizopita",
            "saa {n} zilizopita",
            "jana",
            "siku {n} zilizopita",
            "baada ya dakika {n}",
            "baada ya saa {n}",
            "kesho",
            "baada ya siku {n}",
        ],
        "ar" => [
            "الآن",
            "قبل {n} دقيقة",
            "قبل {n} ساعة",
            "أمس",
            "قبل {n} يوم",
            "خلال {n} دقيقة",
            "خلال {n} ساعة",
            "غدًا",
            "خلال {n} يوم",
        ],
        _ => [
            "just now",
            "{n} min ago",
            "{n} h ago",
            "yesterday",
            "{n} days ago",
            "in {n} min",
            "in {n} h",
            "tomorrow",
            "in {n} days",
        ],
    })
}

/// Weekday names, Monday first.
fn weekdays(language: &str) -> [&'static str; 7] {
    match language {
        "fr" => [
            "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
        ],
        "es" => [
            "lunes",
            "martes",
            "miércoles",
            "jueves",
            "viernes",
            "sábado",
            "domingo",
        ],
        "pt" => [
            "segunda-feira",
            "terça-feira",
            "quarta-feira",
            "quinta-feira",
            "sexta-feira",
            "sábado",
            "domingo",
        ],
        "de" => [
            "Montag",
            "Dienstag",
            "Mittwoch",
            "Donnerstag",
            "Freitag",
            "Samstag",
            "Sonntag",
        ],
        "it" => [
            "lunedì",
            "martedì",
            "mercoledì",
            "giovedì",
            "venerdì",
            "sabato",
            "domenica",
        ],
        "nl" => [
            "maandag",
            "dinsdag",
            "woensdag",
            "donderdag",
            "vrijdag",
            "zaterdag",
            "zondag",
        ],
        "sw" => [
            "Jumatatu", "Jumanne", "Jumatano", "Alhamisi", "Ijumaa", "Jumamosi", "Jumapili",
        ],
        "ar" => [
            "الاثنين",
            "الثلاثاء",
            "الأربعاء",
            "الخميس",
            "الجمعة",
            "السبت",
            "الأحد",
        ],
        _ => [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ],
    }
}

/// Month names in full.
fn long_months(language: &str) -> [&'static str; 12] {
    match language {
        "fr" => [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        "es" => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        "pt" => [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        "de" => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        "it" => [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
        "nl" => [
            "januari",
            "februari",
            "maart",
            "april",
            "mei",
            "juni",
            "juli",
            "augustus",
            "september",
            "oktober",
            "november",
            "december",
        ],
        "sw" => [
            "Januari", "Februari", "Machi", "Aprili", "Mei", "Juni", "Julai", "Agosti", "Septemba",
            "Oktoba", "Novemba", "Desemba",
        ],
        // Arabic's short names are the full ones.
        "ar" => months("ar"),
        _ => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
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
    fn date_styles_and_relative_time() {
        let en = Locale::default();
        let us = Locale::new("en-US", &[]);
        let fr = fr();
        // Tuesday 2026-12-08 14:30 UTC.
        let t = 1_796_740_200.0;
        assert_eq!(en.date_as(t, "date", t), "8 Dec 2026");
        assert_eq!(en.date_as(t, "long", t), "Tuesday, 8 December 2026");
        assert_eq!(us.date_as(t, "long", t), "Tuesday, December 8, 2026");
        assert_eq!(fr.date_as(t, "long", t), "mardi 8 décembre 2026");
        assert_eq!(en.date_as(t, "weekday", t), "Tuesday");
        assert_eq!(en.date_as(t, "time", t), "2:30 PM");
        assert_eq!(fr.date_as(t, "time", t), "14:30");
        assert_eq!(en.date_as(t, "dateAndTime", t), "8 Dec 2026, 2:30 PM");
        let rel = |l: &Locale, ago: f64| l.date_as(t - ago, "relative", t);
        assert_eq!(rel(&en, 20.0), "just now");
        assert_eq!(rel(&en, 5.0 * 60.0), "5 min ago");
        assert_eq!(rel(&en, 3.0 * 3600.0), "3 h ago");
        assert_eq!(rel(&en, 20.0 * 3600.0), "yesterday");
        assert_eq!(rel(&en, 4.0 * 86_400.0), "4 days ago");
        assert_eq!(rel(&en, 30.0 * 86_400.0), "8 Nov 2026");
        assert_eq!(rel(&en, -2.0 * 3600.0), "in 2 h");
        assert_eq!(rel(&en, -86_400.0), "tomorrow");
        assert_eq!(rel(&fr, 5.0 * 60.0), "il y a 5 min");
        assert_eq!(rel(&fr, 86_400.0), "hier");
    }

    #[test]
    fn durations_in_the_phones_language() {
        let en = Locale::default();
        let fr = fr();
        let sw = Locale::new("sw", &[]);
        let de = Locale::new("de-DE", &[]);
        // English stays as it always was.
        assert_eq!(en.duration(2.0 * 86_400.0), "2 days");
        assert_eq!(en.duration(3900.0), "1 h 5 min");
        assert_eq!(en.duration(45.0), "45 s");
        assert_eq!(en.duration(2.5), "2.5 s");
        assert_eq!(fr.duration(2.0 * 86_400.0), "2 jours");
        assert_eq!(fr.duration(86_400.0 + 7200.0), "1 jour 2 h");
        assert_eq!(fr.duration(2.5), "2,5 s");
        assert_eq!(de.duration(3900.0), "1 Std. 5 Min.");
        assert_eq!(sw.duration(2.0 * 86_400.0), "siku 2");
        assert_eq!(sw.duration(-300.0), "-dakika 5");
    }

    #[test]
    fn a_broken_file_says_so() {
        let l = Locale::new("fr", &[("fr".into(), "[1, 2]".into())]);
        assert!(l.problem.is_some());
        assert_eq!(l.text("Sign in", &[]), "Sign in");
    }
}
