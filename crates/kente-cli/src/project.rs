//! Where an app is: its entry file, found from a file, a folder or nothing.
//!
//! A project keeps its Kente code in `app/` (entry `app/app.kn`) and its
//! kente.toml, assets, locales and mocks beside that folder
//! ([`kente_types::project_dir`]). A folder with a lone `app.kn` (or
//! `<folder>.kn`) works too.

use std::path::{Path, PathBuf};

/// The app's entry file: `given` if it's a file, else the app in the folder
/// given, else the app in the current folder.
pub fn entry(given: Option<&Path>, cmd: &str) -> Result<PathBuf, String> {
    match given {
        Some(f) if f.is_file() => Ok(f.to_path_buf()),
        Some(f) if !f.exists() => Err(format!("`{}` doesn't exist", f.display())),
        Some(dir) => app_in(dir, cmd),
        None => app_in(Path::new("."), cmd).map_err(|_| {
            format!(
                "`kente {cmd}` needs an app: run it in a project folder (one with app/app.kn), or name the file: `kente {cmd} app/app.kn`"
            )
        }),
    }
}

/// The app in `dir`: `app/app.kn`, then `<dir>.kn`, then `app.kn`.
fn app_in(dir: &Path, cmd: &str) -> Result<PathBuf, String> {
    let name = dir
        .canonicalize()
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let found = [
        Path::new("app").join("app.kn"),
        PathBuf::from(format!("{name}.kn")),
        PathBuf::from("app.kn"),
    ]
    .iter()
    .map(|f| dir.join(f))
    .find(|f| f.is_file());
    if let Some(f) = found {
        // `./app/app.kn` reads better as `app/app.kn`.
        return Ok(f.strip_prefix(".").map(Path::to_path_buf).unwrap_or(f));
    }
    let mut apps: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "kn"))
        .map(|p| p.display().to_string())
        .collect();
    apps.sort();
    Err(match apps.first() {
        Some(first) => format!(
            "`{}` is a folder: name the app's file, like `kente {cmd} {first}` (it has {})",
            dir.display(),
            apps.join(", ")
        ),
        None => format!(
            "`{}` has no app: no app/app.kn or app.kn in it",
            dir.display()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_folder_runs_its_app() {
        let bank = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/bank");
        let file = entry(Some(&bank), "dev").unwrap();
        assert!(file.ends_with("bank/app/app.kn"), "{}", file.display());
        // A folder of several apps names them, rather than guess.
        let examples = bank.parent().unwrap();
        let e = entry(Some(examples), "dev").unwrap_err();
        assert!(e.contains("is a folder") && e.contains("counter.kn"), "{e}");
    }

    #[test]
    fn finds_the_app_in_a_project_or_a_folder() {
        let dir = std::env::temp_dir().join(format!("kente-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/app.kn"), "").unwrap();
        assert_eq!(entry(Some(&dir), "dev").unwrap(), dir.join("app/app.kn"));
        let app = dir.join("app");
        assert_eq!(entry(Some(&app), "dev").unwrap(), dir.join("app/app.kn"));
        let loose = dir.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::write(loose.join("app.kn"), "").unwrap();
        assert_eq!(entry(Some(&loose), "dev").unwrap(), loose.join("app.kn"));
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(
            entry(Some(&empty), "dev")
                .unwrap_err()
                .contains("has no app")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
