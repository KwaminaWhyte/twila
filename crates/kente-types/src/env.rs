//! The app's environments: `[env]` tables in the `kente.toml` beside its
//! entry file, read in Kente as `env.apiBase` (ADR-026).
//!
//! ```toml
//! [env]                       # every environment
//! apiBase = "https://api.ridge.example"
//! retries = 3
//!
//! [env.dev]                   # `kente dev`, `run` and `test`
//! apiBase = "https://api.example.com"
//!
//! [env.staging]               # `kente build android --env staging`
//! apiBase = "https://staging.ridge.example"
//!
//! [secrets]                   # read when building, never written here
//! mapsKey = "RIDGE_MAPS_KEY"  # an environment variable, or a line in .env
//! ```
//!
//! The checker reads the keys and their types (text, whole number, number,
//! true or false); a build picks one environment and resolves its values
//! ([`resolve`]). Secrets are text.

use std::collections::BTreeMap;

/// What a value in `[env]` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvKind {
    Text,
    Int,
    Float,
    Bool,
}

impl EnvKind {
    pub fn name(self) -> &'static str {
        match self {
            EnvKind::Text => "String",
            EnvKind::Int => "Int",
            EnvKind::Float => "Float",
            EnvKind::Bool => "Bool",
        }
    }

    /// The tag a resolved value carries (see [`encode`]).
    pub fn tag(self) -> u8 {
        match self {
            EnvKind::Text => 0,
            EnvKind::Int => 1,
            EnvKind::Float => 2,
            EnvKind::Bool => 3,
        }
    }

    pub fn from_tag(t: u8) -> Option<EnvKind> {
        Some(match t {
            0 => EnvKind::Text,
            1 => EnvKind::Int,
            2 => EnvKind::Float,
            3 => EnvKind::Bool,
            _ => return None,
        })
    }
}

/// The environments every app has, whether or not kente.toml names them.
pub const NAMES: [&str; 3] = ["dev", "staging", "production"];

/// A table's values: (key, kind, value as written, without quotes).
pub type EnvTable = Vec<(String, EnvKind, String)>;

/// The `[env]`, `[env.<name>]` and `[secrets]` tables of a kente.toml.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnvSpec {
    /// `[env]`.
    pub base: EnvTable,
    /// `[env.<name>]`, in the order written.
    pub named: Vec<(String, EnvTable)>,
    /// `[secrets]`: (key, the environment variable it's read from).
    pub secrets: Vec<(String, String)>,
    /// What's wrong with the tables, with line numbers.
    pub errors: Vec<String>,
}

/// One resolved value: what `env.<name>` gives in the chosen environment.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvValue {
    pub name: String,
    pub kind: EnvKind,
    pub text: String,
    /// From `[secrets]`.
    pub secret: bool,
}

impl EnvSpec {
    /// Every key and its type, by name.
    pub fn keys(&self) -> BTreeMap<String, EnvKind> {
        let mut out = BTreeMap::new();
        for (k, kind, _) in self
            .base
            .iter()
            .chain(self.named.iter().flat_map(|(_, t)| t))
        {
            out.entry(k.clone()).or_insert(*kind);
        }
        for (k, _) in &self.secrets {
            out.entry(k.clone()).or_insert(EnvKind::Text);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.base.is_empty() && self.named.is_empty() && self.secrets.is_empty()
    }

    /// The environments an app can be built for: dev, staging, production
    /// and any other `[env.<name>]`.
    pub fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
        for (n, _) in &self.named {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }
}

/// Read the env tables of a kente.toml; other tables are skipped.
pub fn parse(text: &str) -> EnvSpec {
    let mut spec = EnvSpec::default();
    // Where values go: 0 none, 1 `[env]`, 2 `[env.x]` (`named[table]`),
    // 3 secrets.
    let mut into = 0;
    let mut table = 0;
    let mut seen: BTreeMap<String, (EnvKind, usize)> = BTreeMap::new();
    for (n, raw) in text.lines().enumerate() {
        let at = n + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[') {
            let name = s.strip_suffix(']').unwrap_or(s).trim();
            into = match name {
                "env" => 1,
                "secrets" => 3,
                _ => match name.strip_prefix("env.") {
                    Some(e) if valid_key(e) => {
                        table = match spec.named.iter().position(|(n, _)| n == e) {
                            Some(i) => i,
                            None => {
                                spec.named.push((e.to_string(), Vec::new()));
                                spec.named.len() - 1
                            }
                        };
                        2
                    }
                    Some(e) => {
                        spec.errors.push(format!(
                            "line {at}: `{e}` can't name an environment: use a word, like `[env.staging]`"
                        ));
                        0
                    }
                    None => 0,
                },
            };
            continue;
        }
        if into == 0 {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            spec.errors
                .push(format!("line {at}: write `key = \"value\"`"));
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if !valid_key(key) {
            spec.errors.push(format!(
                "line {at}: `{key}` can't be read as `env.{key}`: use letters and digits, like `apiBase`"
            ));
            continue;
        }
        let Some((kind, v)) = literal(value) else {
            spec.errors.push(format!(
                "line {at}: `{key}` is text in quotes, a number, `true` or `false`"
            ));
            continue;
        };
        if into == 3 {
            if kind != EnvKind::Text || v.is_empty() {
                spec.errors.push(format!(
                    "line {at}: a secret names the environment variable it's read from, like `{key} = \"RIDGE_MAPS_KEY\"`"
                ));
                continue;
            }
            if let Some((_, line)) = seen.get(key) {
                spec.errors.push(format!(
                    "line {at}: `{key}` is in `[env]` already (line {line}): a secret is only in `[secrets]`"
                ));
                continue;
            }
            spec.secrets.push((key.to_string(), v));
            seen.insert(key.to_string(), (EnvKind::Text, at));
            continue;
        }
        if let Some((k, line)) = seen.get(key)
            && *k != kind
        {
            spec.errors.push(format!(
                "line {at}: `{key}` is {} here but {} on line {line}: every environment gives it the same type",
                kind.name(),
                k.name()
            ));
            continue;
        }
        if spec.secrets.iter().any(|(k, _)| k == key) {
            spec.errors.push(format!(
                "line {at}: `{key}` is a secret: it's only in `[secrets]`"
            ));
            continue;
        }
        seen.entry(key.to_string()).or_insert((kind, at));
        let values = if into == 1 {
            &mut spec.base
        } else {
            &mut spec.named[table].1
        };
        values.retain(|(k, _, _)| k != key);
        values.push((key.to_string(), kind, v));
    }
    spec
}

/// The values of environment `env`: its own table's, then `[env]`'s, and
/// each secret from `secret` (the environment variable's value). An
/// unknown environment, or a key with no value in it, is an error; a
/// secret with no value is in the second list (a release build refuses
/// it, a dev build runs with "").
pub fn resolve(
    spec: &EnvSpec,
    env: &str,
    secret: &dyn Fn(&str) -> Option<String>,
) -> Result<(Vec<EnvValue>, Vec<String>), String> {
    if !spec.names().iter().any(|n| n == env) {
        return Err(format!(
            "there's no environment `{env}`: kente.toml has {}",
            spec.names()
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let own = spec
        .named
        .iter()
        .find(|(n, _)| n == env)
        .map(|(_, t)| t.as_slice())
        .unwrap_or_default();
    let mut values = Vec::new();
    let mut missing = Vec::new();
    for (key, kind) in spec.keys() {
        if let Some((_, var)) = spec.secrets.iter().find(|(k, _)| *k == key) {
            let text = secret(var).unwrap_or_else(|| {
                missing.push(format!("`{key}` (the environment variable `{var}`)"));
                String::new()
            });
            values.push(EnvValue {
                name: key,
                kind,
                text,
                secret: true,
            });
            continue;
        }
        let found = own
            .iter()
            .chain(&spec.base)
            .find(|(k, _, _)| *k == key)
            .map(|(_, _, v)| v.clone());
        let Some(text) = found else {
            return Err(format!(
                "`env.{key}` has no value for `{env}`: add it under `[env]` or `[env.{env}]` in kente.toml"
            ));
        };
        values.push(EnvValue {
            name: key,
            kind,
            text,
            secret: false,
        });
    }
    Ok((values, missing))
}

/// Where a phone's dev build finds the resolved values in its bundle.
pub const BUNDLE_PATH: &str = ".kente/env";

/// Resolved values as text, one a line: `<tag> <name> <value>`, with `\n`
/// and `\\` escaped (for a phone's dev bundle).
pub fn encode(values: &[EnvValue]) -> String {
    let mut out = String::new();
    for v in values {
        let text = v.text.replace('\\', "\\\\").replace('\n', "\\n");
        out.push_str(&format!("{} {} {text}\n", v.kind.tag(), v.name));
    }
    out
}

/// What [`encode`] wrote.
pub fn decode(text: &str) -> Vec<EnvValue> {
    text.lines()
        .filter_map(|l| {
            let (tag, rest) = l.split_once(' ')?;
            let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
            let mut text = String::new();
            let mut chars = value.chars();
            while let Some(c) = chars.next() {
                match (c, c == '\\') {
                    (_, true) => match chars.next() {
                        Some('n') => text.push('\n'),
                        Some(o) => text.push(o),
                        None => {}
                    },
                    (c, false) => text.push(c),
                }
            }
            Some(EnvValue {
                name: name.to_string(),
                kind: EnvKind::from_tag(tag.parse().ok()?)?,
                text,
                secret: false,
            })
        })
        .collect()
}

fn valid_key(k: &str) -> bool {
    k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A TOML value: its kind and its text (a string without its quotes).
fn literal(v: &str) -> Option<(EnvKind, String)> {
    if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        if s.contains('"') {
            return None;
        }
        return Some((EnvKind::Text, s.to_string()));
    }
    match v {
        "true" | "false" => return Some((EnvKind::Bool, v.to_string())),
        _ => {}
    }
    let digits = v.replace('_', "");
    if digits.parse::<i64>().is_ok() {
        return Some((EnvKind::Int, digits));
    }
    if digits.parse::<f64>().is_ok_and(f64::is_finite) {
        return Some((EnvKind::Float, digits));
    }
    None
}

/// The line without a `#` comment (outside quotes).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[app]
name = "Ridge"

[env]
apiBase = "https://api.ridge.example" # production's
retries = 3
debug = false

[env.dev]
apiBase = "http://localhost:7701"
debug = true

[env.staging]
apiBase = "https://staging.ridge.example"

[secrets]
mapsKey = "RIDGE_MAPS_KEY"
"#;

    #[test]
    fn reads_keys_and_types() {
        let s = parse(TOML);
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        let keys: Vec<(String, EnvKind)> = s.keys().into_iter().collect();
        assert_eq!(
            keys,
            [
                ("apiBase".to_string(), EnvKind::Text),
                ("debug".to_string(), EnvKind::Bool),
                ("mapsKey".to_string(), EnvKind::Text),
                ("retries".to_string(), EnvKind::Int),
            ]
        );
        assert_eq!(s.names(), ["dev", "staging", "production"]);
    }

    #[test]
    fn resolves_an_environment() {
        let s = parse(TOML);
        let secret = |v: &str| (v == "RIDGE_MAPS_KEY").then(|| "k-123".to_string());
        let (dev, missing) = resolve(&s, "dev", &secret).unwrap();
        assert!(missing.is_empty());
        let get = |vs: &[EnvValue], k: &str| {
            vs.iter()
                .find(|v| v.name == k)
                .map(|v| v.text.clone())
                .unwrap()
        };
        assert_eq!(get(&dev, "apiBase"), "http://localhost:7701");
        assert_eq!(get(&dev, "debug"), "true");
        assert_eq!(get(&dev, "mapsKey"), "k-123");
        assert!(dev.iter().find(|v| v.name == "mapsKey").unwrap().secret);
        let (prod, _) = resolve(&s, "production", &secret).unwrap();
        assert_eq!(get(&prod, "apiBase"), "https://api.ridge.example");
        assert_eq!(get(&prod, "retries"), "3");
        let (_, missing) = resolve(&s, "staging", &|_| None).unwrap();
        assert_eq!(
            missing,
            ["`mapsKey` (the environment variable `RIDGE_MAPS_KEY`)"]
        );
        assert!(
            resolve(&s, "qa", &secret)
                .unwrap_err()
                .contains("there's no environment `qa`")
        );
    }

    #[test]
    fn a_key_needs_a_value_in_each_environment() {
        let s = parse("[env.staging]\nlabel = \"S\"\n");
        let e = resolve(&s, "production", &|_| None).unwrap_err();
        assert!(
            e.contains("`env.label` has no value for `production`"),
            "{e}"
        );
    }

    #[test]
    fn says_what_is_wrong() {
        let e = |t: &str| parse(t).errors.join("\n");
        assert!(e("[env]\nx = 1\n[env.dev]\nx = \"one\"").contains("is String here but Int"));
        assert!(e("[env]\nx = nope").contains("text in quotes, a number"));
        assert!(e("[env]\napi-base = \"x\"").contains("can't be read as `env.api-base`"));
        assert!(e("[secrets]\nk = 3").contains("names the environment variable"));
        assert!(e("[env.my env]\n").contains("can't name an environment"));
    }

    #[test]
    fn encodes_for_a_bundle() {
        let vs = vec![
            EnvValue {
                name: "a".into(),
                kind: EnvKind::Text,
                text: "two\nlines \\ ok".into(),
                secret: false,
            },
            EnvValue {
                name: "n".into(),
                kind: EnvKind::Int,
                text: "3".into(),
                secret: false,
            },
            EnvValue {
                name: "e".into(),
                kind: EnvKind::Text,
                text: String::new(),
                secret: false,
            },
        ];
        assert_eq!(decode(&encode(&vs)), vs);
    }
}
