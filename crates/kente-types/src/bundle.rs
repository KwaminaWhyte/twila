//! A program's source files as one text, for a phone's dev host: `kente dev`
//! sends it, the phone checks and compiles it (see [`crate::check_bundle`]).
//!
//! ```text
//! //kente-bundle 1
//! //file main.kn 120
//! <120 bytes>
//! //file screens/home.kn 64
//! <64 bytes>
//! ```
//!
//! The first file is the entry. Paths are relative to the entry's folder, so
//! `use "./screens/home"` finds `screens/home.kn`. Lengths are in bytes, so a
//! file's text needs no escaping.

use std::path::{Component, Path, PathBuf};

const MAGIC: &str = "//kente-bundle 1\n";

/// Put `files` (entry first, each a path and its text) into one bundle.
pub fn encode(files: &[(PathBuf, String)]) -> String {
    let base = files
        .first()
        .and_then(|(p, _)| p.parent())
        .unwrap_or(Path::new(""))
        .to_path_buf();
    let mut out = String::from(MAGIC);
    for (path, text) in files {
        let rel = relative(&base, path);
        out.push_str(&format!("//file {rel} {}\n", text.len()));
        out.push_str(text);
        out.push('\n');
    }
    out
}

/// The files of a bundle, entry first; `None` if `text` isn't one.
pub fn decode(text: &str) -> Option<Vec<(PathBuf, String)>> {
    let mut rest = text.strip_prefix(MAGIC)?;
    let mut files = Vec::new();
    while !rest.is_empty() {
        let (head, after) = rest.split_once('\n')?;
        let (path, len) = head.strip_prefix("//file ")?.rsplit_once(' ')?;
        let len: usize = len.parse().ok()?;
        let body = after.get(..len)?;
        rest = after.get(len..)?.strip_prefix('\n')?;
        files.push((PathBuf::from(path), body.to_string()));
    }
    (!files.is_empty()).then_some(files)
}

/// `path` from `base`'s point of view, `/`-separated whatever the
/// machine, with `..` where it leaves `base`.
fn relative(base: &Path, path: &Path) -> String {
    let b: Vec<Component> = base.components().collect();
    let p: Vec<Component> = path.components().collect();
    let same = b.iter().zip(&p).take_while(|(x, y)| x == y).count();
    let mut out: Vec<String> = vec!["..".into(); b.len() - same];
    out.extend(
        p[same..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    out.join("/")
}
