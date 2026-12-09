//! Where an app is: its entry file, found from a file, a folder or nothing.
//!
//! A project keeps its Twila code in `app/` (entry `app/app.twl`) and its
//! twila.toml, assets, locales and mocks beside that folder
//! ([`twila_types::project_dir`]). A folder with a lone `app.twl` (or
//! `<folder>.twl`) works too.

use std::path::{Path, PathBuf};

/// The app's entry file: `given` if it's a file, else the app in the folder
/// given, else the app in the current folder.
pub fn entry(given: Option<&Path>, cmd: &str) -> Result<PathBuf, String> {
    match given {
        Some(f) if f.is_file() && f.extension().is_none_or(|x| x != "twl") => Err(format!(
            "`{}` isn't a .twl file: name the app's entry file, like app/app.twl",
            f.display()
        )),
        Some(f) if f.is_file() => Ok(f.to_path_buf()),
        Some(f) if !f.exists() => {
            // `app.twl` typed in a project folder, where it's `app/app.twl`.
            let inside = Path::new("app").join(f);
            Err(if f.is_relative() && inside.is_file() {
                format!(
                    "`{}` doesn't exist; did you mean `{}`? In a project folder you can leave the file out",
                    f.display(),
                    inside.display()
                )
            } else {
                format!("`{}` doesn't exist", f.display())
            })
        }
        Some(dir) => app_in(dir, cmd),
        None => app_in(Path::new("."), cmd).map_err(|_| {
            format!(
                "`twila {cmd}` needs an app: run it in a project folder (one with app/app.twl) or name the app's .twl file. No app yet? `twila new my-app`"
            )
        }),
    }
}

/// The app in `dir`: `app/app.twl`, then `<dir>.twl`, then `app.twl`.
fn app_in(dir: &Path, cmd: &str) -> Result<PathBuf, String> {
    let name = dir
        .canonicalize()
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let found = [
        Path::new("app").join("app.twl"),
        PathBuf::from(format!("{name}.twl")),
        PathBuf::from("app.twl"),
    ]
    .iter()
    .map(|f| dir.join(f))
    .find(|f| f.is_file());
    if let Some(f) = found {
        // `./app/app.twl` reads better as `app/app.twl`.
        return Ok(f.strip_prefix(".").map(Path::to_path_buf).unwrap_or(f));
    }
    let mut apps: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "twl"))
        .map(|p| p.display().to_string())
        .collect();
    apps.sort();
    Err(match apps.first() {
        Some(first) => format!(
            "`{}` is a folder: name the app's file, like `twila {cmd} {first}` (it has {})",
            dir.display(),
            apps.join(", ")
        ),
        None => format!(
            "`{}` has no app: no app/app.twl or app.twl in it",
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
        assert!(file.ends_with("bank/app/app.twl"), "{}", file.display());
        // A folder of several apps names them, rather than guess.
        let examples = bank.parent().unwrap();
        let e = entry(Some(examples), "dev").unwrap_err();
        assert!(
            e.contains("is a folder") && e.contains("counter.twl"),
            "{e}"
        );
    }

    #[test]
    fn finds_the_app_in_a_project_or_a_folder() {
        let dir = std::env::temp_dir().join(format!("twila-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/app.twl"), "").unwrap();
        assert_eq!(entry(Some(&dir), "dev").unwrap(), dir.join("app/app.twl"));
        let app = dir.join("app");
        assert_eq!(entry(Some(&app), "dev").unwrap(), dir.join("app/app.twl"));
        let loose = dir.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::write(loose.join("app.twl"), "").unwrap();
        assert_eq!(entry(Some(&loose), "dev").unwrap(), loose.join("app.twl"));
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
