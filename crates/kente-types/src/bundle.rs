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
//! The first file is the entry. Paths are relative to the project folder
//! ([`crate::project_dir`]): `app/app.kn`, `app/screens/home.kn`, `kente.toml`. Lengths are in bytes, so a
//! file's text needs no escaping. A package's files (ADR-035) go under
//! `.packages/<name>/`, wherever they are on the computer: see [`place`].

use std::path::{Component, Path, PathBuf};

const MAGIC: &str = "//kente-bundle 1\n";

/// Put `files` (entry first, each a path and its text) into one bundle.
pub fn encode(files: &[(PathBuf, String)]) -> String {
    let base = files
        .first()
        .map(|(p, _)| crate::project_dir(p))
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

/// Where packages' files go in a bundle: `.packages/charts/lib.kn`.
pub const PACKAGES: &str = ".packages";

/// Where `path` goes in a bundle whose entry is in `dir`: a package's file
/// under [`PACKAGES`], anything else where it is.
pub fn place(dir: &Path, packages: &crate::Packages, path: &Path) -> PathBuf {
    for (name, root) in &packages.dirs {
        if let Ok(rest) = path.strip_prefix(root) {
            return dir.join(PACKAGES).join(name).join(rest);
        }
    }
    path.to_path_buf()
}

/// The packages a decoded bundle carries, each in its folder under
/// [`PACKAGES`] in the project folder.
pub fn packages(files: &[(PathBuf, String)]) -> crate::Packages {
    let mut out = crate::Packages::default();
    let Some(dir) = files.first().map(|(p, _)| crate::project_dir(p)) else {
        return out;
    };
    let base = dir.join(PACKAGES);
    for (p, _) in files {
        if let Ok(rest) = p.strip_prefix(&base)
            && let Some(Component::Normal(name)) = rest.components().next()
        {
            let name = name.to_string_lossy().into_owned();
            out.dirs.insert(name.clone(), base.join(name));
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_from_the_project_folder() {
        let files = vec![
            (PathBuf::from("/p/stones/app/app.kn"), "app".to_string()),
            (
                PathBuf::from("/p/stones/app/screens/home.kn"),
                "home".to_string(),
            ),
            (PathBuf::from("/p/stones/kente.toml"), "toml".to_string()),
        ];
        let out = decode(&encode(&files)).unwrap();
        let paths: Vec<_> = out
            .iter()
            .map(|(p, _)| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(paths, ["app/app.kn", "app/screens/home.kn", "kente.toml"]);
        // On the phone the same rule finds kente.toml beside `app/`.
        assert_eq!(
            crate::project_dir(&out[0].0).join("kente.toml"),
            Path::new("kente.toml")
        );
        // A lone app file keeps its folder.
        let lone = vec![(PathBuf::from("/p/counter/app.kn"), String::new())];
        assert!(encode(&lone).contains("//file app.kn 0"));
    }
}
