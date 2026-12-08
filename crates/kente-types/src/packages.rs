//! Packages (ADR-035): the `[package]` and `[dependencies]` tables of a
//! kente.toml, versions and ranges, and `kente.lock`.
//!
//! ```toml
//! [package]                      # in a package's own kente.toml
//! name = "charts"
//! version = "1.2.0"
//!
//! [dependencies]                 # in an app's (or a package's)
//! charts = { git = "https://github.com/kente-pkgs/charts", version = "^1.2" }
//! sparkline = { git = "https://github.com/kente-pkgs/sparkline", tag = "v0.3.1" }
//! icons = { git = "https://github.com/kente-pkgs/icons", rev = "4f2a9c1" }
//! shared = { path = "../shared" }
//! money = "^2.0"                 # from the registry: `[registry] index = "..."`
//! ```
//!
//! `kente add` resolves them, one version per package, and writes every
//! package it chose to `kente.lock` beside kente.toml. The checker reads
//! the lock ([`resolve_dirs`]) to find each package's folder: a path
//! package where it is, a git one in the cache (`~/.kente/packages`).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use kente_hir::Packages;

/// The lock file's name, beside kente.toml.
pub const LOCK: &str = "kente.lock";

// ------------------------------------------------------------------ versions

/// A version: `1.2.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    /// `1.2.0`, or `v1.2.0` as git tags write it. Three numbers.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim();
        let s = s.strip_prefix('v').unwrap_or(s);
        let parts = numbers(s)?;
        match parts.as_slice() {
            [a, b, c] => Some(Version::new(*a, *b, *c)),
            _ => None,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// `1.2` → [1, 2]; `None` unless one to three plain numbers.
fn numbers(s: &str) -> Option<Vec<u64>> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    parts
        .iter()
        .map(|p| {
            (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                .then(|| p.parse().ok())
                .flatten()
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Gt,
    Ge,
    Lt,
    Le,
}

/// A version range, as Cargo and npm write them: `^1.2` (the default
/// for a bare `1.2`), `~1.2.3`, `=1.2.3`, `>=1.2, <2`, `*`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Req {
    text: String,
    all: Vec<(Op, Version)>,
}

impl Req {
    /// Any version.
    pub fn any() -> Req {
        Req {
            text: "*".into(),
            all: Vec::new(),
        }
    }

    /// Exactly `v`.
    pub fn exact(v: Version) -> Req {
        Req {
            text: format!("={v}"),
            all: vec![(Op::Eq, v)],
        }
    }

    pub fn parse(s: &str) -> Option<Req> {
        let text = s.trim().to_string();
        if text == "*" || text.is_empty() {
            return Some(Req::any());
        }
        let mut all = Vec::new();
        for part in text.split(',') {
            let part = part.trim();
            let (op, rest) = [">=", "<=", "=", ">", "<", "^", "~"]
                .iter()
                .find_map(|op| part.strip_prefix(op).map(|r| (*op, r.trim())))
                .unwrap_or(("^", part));
            let n = numbers(rest.strip_prefix('v').unwrap_or(rest))?;
            let at = |i: usize| n.get(i).copied().unwrap_or(0);
            let v = Version::new(at(0), at(1), at(2));
            match op {
                "^" => {
                    all.push((Op::Ge, v));
                    let upper = if v.major > 0 || n.len() == 1 {
                        Version::new(v.major + 1, 0, 0)
                    } else if v.minor > 0 || n.len() == 2 {
                        Version::new(0, v.minor + 1, 0)
                    } else {
                        Version::new(0, 0, v.patch + 1)
                    };
                    all.push((Op::Lt, upper));
                }
                "~" => {
                    all.push((Op::Ge, v));
                    let upper = if n.len() == 1 {
                        Version::new(v.major + 1, 0, 0)
                    } else {
                        Version::new(v.major, v.minor + 1, 0)
                    };
                    all.push((Op::Lt, upper));
                }
                "=" => all.push((Op::Eq, v)),
                ">" => all.push((Op::Gt, v)),
                ">=" => all.push((Op::Ge, v)),
                "<" => all.push((Op::Lt, v)),
                _ => all.push((Op::Le, v)),
            }
        }
        Some(Req { text, all })
    }

    pub fn matches(&self, v: Version) -> bool {
        self.all.iter().all(|(op, w)| match op {
            Op::Eq => v == *w,
            Op::Gt => v > *w,
            Op::Ge => v >= *w,
            Op::Lt => v < *w,
            Op::Le => v <= *w,
        })
    }

    pub fn is_any(&self) -> bool {
        self.all.is_empty()
    }
}

impl fmt::Display for Req {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A package's name: lowercase letters, digits, `-` and `_`, starting with
/// a letter (`charts`, `money-fmt`).
pub fn valid_name(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// A git address `kente` will hand to git: `https://`, `http://`,
/// `ssh://`, `git://` and `file://` ones, `user@host:path`, and a folder
/// on this computer (`/path/to/repo`). Never one
/// git would read as an option (`--upload-pack=...`) or a transport that
/// runs a command (`ext::sh -c ...`): kente.lock comes with the code, and
/// `kente check` fetches what it pins (ADR-049).
pub fn safe_git_url(url: &str) -> bool {
    if url.is_empty() || url.starts_with('-') || url.contains("::") {
        return false;
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    // A repository on this computer.
    if url.starts_with('/') {
        return true;
    }
    let lower = url.to_ascii_lowercase();
    if ["https://", "http://", "ssh://", "git://", "file://"]
        .iter()
        .any(|s| lower.starts_with(s))
    {
        // `ssh://-oProxyCommand=...`: a host that's an option.
        let rest = &url[url.find("://").map_or(0, |i| i + 3)..];
        return !rest.starts_with('-');
    }
    // `git@github.com:org/repo.git`
    match url.split_once(':') {
        Some((host, _)) => host.contains('@') && !host.contains('/') && !host.starts_with('-'),
        None => false,
    }
}

/// A commit kente.lock pins: hex, as git names commits.
pub fn valid_rev(rev: &str) -> bool {
    (7..=64).contains(&rev.len()) && rev.chars().all(|c| c.is_ascii_hexdigit())
}

/// A tag or commit kente.toml names, safe to hand to git.
fn safe_ref(r: &str) -> bool {
    !r.is_empty()
        && !r.starts_with('-')
        && !r.contains("..")
        && r.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | '+'))
}

// ------------------------------------------------------------------ manifest

/// Where a dependency comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `{ path = "../shared" }`, from kente.toml's folder.
    Path(String),
    /// `{ git = "...", tag = "v1.2.0" }`, `rev = "..."`, or neither: the
    /// newest tag that fits the version range.
    Git {
        url: String,
        tag: Option<String>,
        rev: Option<String>,
    },
    /// `"^1.2"`: looked up in the registry's index.
    Registry,
}

/// One line of `[dependencies]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dep {
    pub name: String,
    /// `version = "^1.2"`; any version when not given.
    pub req: Req,
    pub source: Source,
}

impl Dep {
    /// The line kente.toml has for it.
    pub fn toml(&self) -> String {
        let mut parts = Vec::new();
        match &self.source {
            Source::Registry => return format!("{} = \"{}\"", self.name, self.req),
            Source::Path(p) => parts.push(format!("path = \"{p}\"")),
            Source::Git { url, tag, rev } => {
                parts.push(format!("git = \"{url}\""));
                if let Some(t) = tag {
                    parts.push(format!("tag = \"{t}\""));
                }
                if let Some(r) = rev {
                    parts.push(format!("rev = \"{r}\""));
                }
            }
        }
        if !self.req.is_any() {
            parts.push(format!("version = \"{}\"", self.req));
        }
        format!("{} = {{ {} }}", self.name, parts.join(", "))
    }
}

/// What a kente.toml says about packages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    /// `[package] name, version`: this folder is a package.
    pub package: Option<(String, Version)>,
    /// `[dependencies]`, in the order written.
    pub deps: Vec<Dep>,
    /// `[registry] index`: a git repository (or folder) with one
    /// `<name>.toml` per package.
    pub registry: Option<String>,
    /// What's wrong, with line numbers.
    pub errors: Vec<String>,
}

/// The `[package]`, `[dependencies]` and `[registry]` tables of a kente.toml.
pub fn parse_manifest(text: &str) -> Manifest {
    let mut m = Manifest::default();
    let mut section = String::new();
    let (mut name, mut version) = (None, None);
    for (n, raw) in text.lines().enumerate() {
        let at = n + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[') {
            section = s.trim_end_matches(']').trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match section.as_str() {
            "package" => match key {
                "name" => match unquote(value) {
                    Some(v) if valid_name(v) => name = Some(v.to_string()),
                    _ => m.errors.push(format!(
                        "line {at}: a package's name is lowercase letters, digits, `-` and `_`, in quotes: `name = \"charts\"`"
                    )),
                },
                "version" => match unquote(value).and_then(Version::parse) {
                    Some(v) => version = Some(v),
                    None => m.errors.push(format!(
                        "line {at}: a package's version is three numbers in quotes: `version = \"1.2.0\"`"
                    )),
                },
                _ => m.errors.push(format!(
                    "line {at}: `[package]` has no `{key}`: it takes name and version"
                )),
            },
            "registry" => match (key, unquote(value)) {
                ("index", Some(v)) => m.registry = Some(v.to_string()),
                _ => m.errors.push(format!(
                    "line {at}: `[registry]` takes `index = \"<git url>\"`"
                )),
            },
            "dependencies" => match parse_dep(key, value) {
                Ok(d) => {
                    m.deps.retain(|x| x.name != d.name);
                    m.deps.push(d);
                }
                Err(e) => m.errors.push(format!("line {at}: {e}")),
            },
            _ => {}
        }
    }
    match (name, version) {
        (Some(n), Some(v)) => m.package = Some((n, v)),
        (None, None) => {}
        _ => m
            .errors
            .push("`[package]` needs both `name` and `version`".into()),
    }
    m
}

fn parse_dep(name: &str, value: &str) -> Result<Dep, String> {
    if !valid_name(name) {
        return Err(format!(
            "`{name}` can't be a package's name: use lowercase letters, digits, `-` and `_`"
        ));
    }
    if let Some(v) = unquote(value) {
        let req = Req::parse(v).ok_or_else(|| bad_range(name, v))?;
        return Ok(Dep {
            name: name.into(),
            req,
            source: Source::Registry,
        });
    }
    let inner = value
        .strip_prefix('{')
        .and_then(|v| v.strip_suffix('}'))
        .ok_or_else(|| {
            format!(
                "write `{name} = {{ git = \"https://...\", version = \"^1.0\" }}`, `{{ path = \"../{name}\" }}` or `\"^1.0\"`"
            )
        })?;
    let mut fields = BTreeMap::new();
    for part in inner.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| format!("in `{name}`, write each part as `key = \"value\"`"))?;
        let v = unquote(v.trim())
            .ok_or_else(|| format!("in `{name}`, `{}` needs text in quotes", k.trim()))?;
        fields.insert(k.trim().to_string(), v.to_string());
    }
    for k in fields.keys() {
        if !["git", "tag", "rev", "path", "version"].contains(&k.as_str()) {
            return Err(format!(
                "`{name}` has `{k}`: a dependency takes git, tag, rev, path and version"
            ));
        }
    }
    let req = match fields.get("version") {
        Some(v) => Req::parse(v).ok_or_else(|| bad_range(name, v))?,
        None => Req::any(),
    };
    let source = match (fields.get("git"), fields.get("path")) {
        (Some(_), Some(_)) => {
            return Err(format!("`{name}` has both `git` and `path`: give one"));
        }
        (Some(url), None) => {
            let (tag, rev) = (fields.get("tag").cloned(), fields.get("rev").cloned());
            if tag.is_some() && rev.is_some() {
                return Err(format!("`{name}` has both `tag` and `rev`: give one"));
            }
            if !safe_git_url(url) {
                return Err(format!(
                    "`{name}`'s git address `{url}` isn't one Kente fetches: use `https://...`, `ssh://...` or `git@host:path`"
                ));
            }
            if let Some(r) = tag.as_ref().or(rev.as_ref())
                && !safe_ref(r)
            {
                return Err(format!("`{name}`'s tag or rev `{r}` isn't a git name"));
            }
            Source::Git {
                url: url.clone(),
                tag,
                rev,
            }
        }
        (None, Some(p)) => Source::Path(p.clone()),
        (None, None) => {
            return Err(format!(
                "`{name}` needs `git = \"https://...\"` or `path = \"../{name}\"`"
            ));
        }
    };
    Ok(Dep {
        name: name.into(),
        req,
        source,
    })
}

fn bad_range(name: &str, v: &str) -> String {
    format!(
        "`{v}` isn't a version range for `{name}`: write `\"^1.2\"`, `\"~1.2.3\"`, `\"=1.2.3\"` or `\">=1.2, <2\"`"
    )
}

fn unquote(v: &str) -> Option<&str> {
    v.strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .filter(|v| !v.contains('"'))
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

// ---------------------------------------------------------------------- lock

/// One package in kente.lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked {
    pub name: String,
    pub version: Version,
    /// `path+../shared` or `git+https://...`.
    pub source: String,
    /// The commit, for a git package.
    pub rev: Option<String>,
    /// The packages it uses, by name.
    pub deps: Vec<String>,
}

impl Locked {
    /// The git repository, for a git package.
    pub fn git(&self) -> Option<&str> {
        self.source.strip_prefix("git+")
    }

    /// The folder, from kente.toml's, for a path package.
    pub fn path(&self) -> Option<&str> {
        self.source.strip_prefix("path+")
    }
}

/// kente.lock's text: every package, by name.
pub fn write_lock(all: &[Locked]) -> String {
    let mut sorted: Vec<&Locked> = all.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from(
        "# Written by `kente add`, `remove` and `install`: commit it, don't edit it.\nversion = 1\n",
    );
    for p in sorted {
        out.push_str(&format!(
            "\n[[package]]\nname = \"{}\"\nversion = \"{}\"\nsource = \"{}\"\n",
            p.name, p.version, p.source
        ));
        if let Some(r) = &p.rev {
            out.push_str(&format!("rev = \"{r}\"\n"));
        }
        if !p.deps.is_empty() {
            let deps: Vec<String> = p.deps.iter().map(|d| format!("\"{d}\"")).collect();
            out.push_str(&format!("dependencies = [{}]\n", deps.join(", ")));
        }
    }
    out
}

/// The packages in kente.lock's text.
pub fn parse_lock(text: &str) -> Result<Vec<Locked>, String> {
    let mut out: Vec<Locked> = Vec::new();
    let mut cur: Option<BTreeMap<String, String>> = None;
    let finish = |m: BTreeMap<String, String>, out: &mut Vec<Locked>| -> Result<(), String> {
        let get = |k: &str| {
            m.get(k)
                .cloned()
                .ok_or_else(|| format!("a package in kente.lock has no `{k}`"))
        };
        let name = get("name")?;
        let version = Version::parse(&get("version")?)
            .ok_or_else(|| format!("`{name}` in kente.lock has a bad version"))?;
        let deps = m
            .get("dependencies")
            .map(|d| {
                d.trim_matches(['[', ']'])
                    .split(',')
                    .filter_map(|s| unquote(s.trim()).map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        // kente.lock comes with the code: `kente check` fetches what it
        // pins, so nothing in it may reach outside the cache or into git's
        // options (ADR-049).
        if !valid_name(&name) {
            return Err(format!("`{name}` in kente.lock isn't a package name"));
        }
        let source = get("source")?;
        match (source.strip_prefix("git+"), source.strip_prefix("path+")) {
            (Some(url), _) if safe_git_url(url) => {}
            (Some(url), _) => {
                return Err(format!(
                    "`{name}` in kente.lock has a git address Kente won't fetch: `{url}`"
                ));
            }
            (None, Some(_)) => {}
            (None, None) => {
                return Err(format!(
                    "`{name}` in kente.lock has a source that's neither `git+` nor `path+`"
                ));
            }
        }
        let rev = m.get("rev").cloned();
        if let Some(r) = &rev
            && !valid_rev(r)
        {
            return Err(format!(
                "`{name}` in kente.lock has a rev that isn't a commit: `{r}`"
            ));
        }
        if source.starts_with("git+") && rev.is_none() {
            return Err(format!("`{name}` in kente.lock has no `rev`"));
        }
        let deps: Vec<String> = deps;
        if let Some(d) = deps.iter().find(|d| !valid_name(d)) {
            return Err(format!(
                "`{name}` in kente.lock depends on `{d}`, which isn't a package name"
            ));
        }
        out.push(Locked {
            name,
            version,
            source,
            rev,
            deps,
        });
        Ok(())
    };
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if line == "[[package]]" {
            if let Some(m) = cur.take() {
                finish(m, &mut out)?;
            }
            cur = Some(BTreeMap::new());
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if let Some(m) = cur.as_mut() {
            let v = v.trim();
            let v = unquote(v).unwrap_or(v);
            m.insert(k.trim().to_string(), v.to_string());
        }
    }
    if let Some(m) = cur.take() {
        finish(m, &mut out)?;
    }
    Ok(out)
}

// ------------------------------------------------------------------- folders

static CACHE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Keep downloads in `dir` from now on, in this process (for tests).
pub fn set_cache_root(dir: &Path) {
    if let Ok(mut c) = CACHE.lock() {
        *c = Some(dir.to_path_buf());
    }
}

/// Where Kente keeps what it downloads: `KENTE_CACHE`, else `~/.kente`.
pub fn cache_root() -> PathBuf {
    if let Some(d) = CACHE.lock().ok().and_then(|c| c.clone()) {
        return d;
    }
    if let Some(d) = std::env::var_os("KENTE_CACHE") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .unwrap_or_default();
    PathBuf::from(home).join(".kente")
}

/// The folder a locked package's files are in: a path package's own, a
/// git one's checkout in the cache.
pub fn locked_dir(app_dir: &Path, p: &Locked) -> PathBuf {
    if let Some(path) = p.path() {
        return normalize(&app_dir.join(path));
    }
    git_dir(&p.name, p.rev.as_deref().unwrap_or("unknown"))
}

/// Where the cache keeps package `name` at commit `rev`.
pub fn git_dir(name: &str, rev: &str) -> PathBuf {
    let short = &rev[..rev.len().min(12)];
    cache_root().join("packages").join(name).join(short)
}

/// The packages a program sees, from the kente.toml and kente.lock beside
/// its entry: each locked package's folder, and what kente.toml asks for
/// that the lock doesn't have (E0232).
pub fn resolve_dirs(app_dir: &Path, toml: Option<&str>, lock: Option<&str>) -> Packages {
    let mut out = Packages::default();
    let locked = lock.and_then(|l| parse_lock(l).ok()).unwrap_or_default();
    for p in &locked {
        out.dirs.insert(p.name.clone(), locked_dir(app_dir, p));
    }
    if let Some(toml) = toml {
        for d in parse_manifest(toml).deps {
            if !out.dirs.contains_key(&d.name) {
                let why = if lock.is_none() {
                    "there's no kente.lock: run `kente install`".to_string()
                } else {
                    format!(
                        "kente.toml has `{}`, but kente.lock doesn't: run `kente install`",
                        d.name
                    )
                };
                out.missing.insert(d.name, why);
            }
        }
    }
    out
}

/// `a/./b/../c` → `a/c`, without touching the file system.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn ranges_match_as_cargo_does() {
        let r = |s: &str| Req::parse(s).unwrap();
        assert!(r("^1.2").matches(v("1.9.0")));
        assert!(!r("^1.2").matches(v("2.0.0")));
        assert!(!r("^1.2").matches(v("1.1.9")));
        assert!(r("1.2").matches(v("1.4.1")));
        assert!(r("^0.2.3").matches(v("0.2.9")));
        assert!(!r("^0.2.3").matches(v("0.3.0")));
        assert!(!r("^0.0.3").matches(v("0.0.4")));
        assert!(r("~1.2.3").matches(v("1.2.9")));
        assert!(!r("~1.2.3").matches(v("1.3.0")));
        assert!(r("=1.2.3").matches(v("1.2.3")));
        assert!(!r("=1.2.3").matches(v("1.2.4")));
        assert!(r(">=1.2, <2").matches(v("1.5.0")));
        assert!(!r(">=1.2, <2").matches(v("2.0.0")));
        assert!(r("*").matches(v("9.9.9")));
        assert!(Req::parse("^one").is_none());
        assert_eq!(Version::parse("v1.2.3"), Some(Version::new(1, 2, 3)));
        assert_eq!(Version::parse("1.2"), None);
    }

    #[test]
    fn a_lock_cant_reach_git_options_or_outside_the_cache() {
        let lock = |name: &str, source: &str, rev: &str| {
            parse_lock(&format!(
                "version = 1\n\n[[package]]\nname = \"{name}\"\nversion = \"1.0.0\"\nsource = \"{source}\"\nrev = \"{rev}\"\n"
            ))
        };
        let rev = "0123456789abcdef0123456789abcdef01234567";
        assert!(lock("charts", "git+https://github.com/x/charts", rev).is_ok());
        assert!(lock("charts", "git+git@github.com:x/charts.git", rev).is_ok());
        for bad in [
            "git+--upload-pack=touch /tmp/x",
            "git+ext::sh -c touch% /tmp/x",
            "git+ssh://-oProxyCommand=x/y",
            "git+relative/repo",
            "svn+https://x",
        ] {
            assert!(lock("charts", bad, rev).is_err(), "{bad}");
        }
        assert!(lock("../../../.ssh", "git+https://x/y", rev).is_err());
        assert!(lock("charts", "git+https://x/y", "--orphan=x").is_err());
        assert!(lock("charts", "git+https://x/y", "ééééééé").is_err());
        assert!(parse_dep("c", "{ git = \"--upload-pack=x\" }").is_err());
        assert!(parse_dep("c", "{ git = \"https://x/c\", tag = \"--x\" }").is_err());
        assert!(parse_dep("c", "{ git = \"https://x/c\", tag = \"v1.2.0\" }").is_ok());
    }

    #[test]
    fn reads_dependencies() {
        let m = parse_manifest(
            "[app]\nname = \"Bank\"\n\n[dependencies]\ncharts = { git = \"https://x/charts\", version = \"^1.2\" } # bars\nshared = { path = \"../shared\" }\nmoney = \"~2.1\"\npinned = { git = \"https://x/p\", tag = \"v0.3.1\" }\n",
        );
        assert!(m.errors.is_empty(), "{:?}", m.errors);
        assert_eq!(m.deps.len(), 4);
        assert_eq!(
            m.deps[0].toml(),
            "charts = { git = \"https://x/charts\", version = \"^1.2\" }"
        );
        assert_eq!(m.deps[1].source, Source::Path("../shared".into()));
        assert_eq!(m.deps[2].source, Source::Registry);
        assert_eq!(m.deps[2].toml(), "money = \"~2.1\"");
        assert_eq!(
            m.deps[3].toml(),
            "pinned = { git = \"https://x/p\", tag = \"v0.3.1\" }"
        );
        let bad = parse_manifest(
            "[dependencies]\nCharts = \"1\"\nx = { git = \"a\", path = \"b\" }\ny = \"one\"\n[package]\nname = \"p\"\n",
        );
        assert_eq!(bad.errors.len(), 4, "{:?}", bad.errors);
        let p = parse_manifest("[package]\nname = \"charts\"\nversion = \"1.2.0\"\n");
        assert_eq!(p.package, Some(("charts".into(), v("1.2.0"))));
    }

    #[test]
    fn the_lock_reads_back_what_it_wrote() {
        let all = vec![
            Locked {
                name: "shared".into(),
                version: v("0.1.0"),
                source: "path+../shared".into(),
                rev: None,
                deps: vec![],
            },
            Locked {
                name: "charts".into(),
                version: v("1.2.0"),
                source: "git+https://x/charts".into(),
                rev: Some("4f2a9c1e0d3b5a6f".into()),
                deps: vec!["shared".into()],
            },
        ];
        let text = write_lock(&all);
        let mut back = parse_lock(&text).unwrap();
        back.sort_by(|a, b| b.name.cmp(&a.name));
        assert_eq!(back, all);
        let dirs = resolve_dirs(
            Path::new("/app"),
            Some("[dependencies]\nshared = { path = \"../shared\" }\nnew = \"1\"\n"),
            Some(&text),
        );
        assert_eq!(dirs.dirs["shared"], PathBuf::from("/shared"));
        assert!(dirs.dirs["charts"].ends_with("packages/charts/4f2a9c1e0d3b"));
        assert!(dirs.missing["new"].contains("kente install"));
    }
}
