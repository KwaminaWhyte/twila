//! `twila new <name> [--template T]`: a new app in its own folder, laid
//! out the way every Twila app is (its code in `app/`, everything else
//! beside it, ADR-046), from one of the starter templates in `templates/`
//! (embedded in the binary by build.rs, so an installed `twila` needs no
//! copy of the repository).
//!
//! Every template gets `templates/_common/` too: a `README.md` for
//! people, an `AGENTS.md` that tells AI agents where the language
//! reference is and how to work (docs/05 §6), a `CLAUDE.md` that points to
//! it, a `.mcp.json` that gives agents Twila's tools, a `.gitignore` and a
//! `twila.toml`. A template's own file of the same name wins. Two files
//! fill holes instead of being written: a template's `ABOUT.md` is
//! `{{about}}` in the README, its `WHERE.md` is `{{where}}` in AGENTS.md.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

include!(concat!(env!("OUT_DIR"), "/templates.rs"));

/// The templates, in the order `--list` shows them, each with one line.
pub const TEMPLATES: [(&str, &str); 6] = [
    (
        "app",
        "A list with a detail screen: the smallest whole app (the default)",
    ),
    (
        "tabs",
        "A tab bar with three tabs, a list that opens a detail screen, and settings",
    ),
    (
        "game",
        "A canvas game with touch controls, a score, a best score and restart",
    ),
    (
        "offline-first",
        "Saved on the phone first, queued while offline, synced when back online",
    ),
    (
        "auth",
        "Sign up, sign in and sign out, with a session kept in the keychain",
    ),
    (
        "chat",
        "Conversations and a live chat, with sending states and retry for failed sends",
    ),
];

pub fn run(args: &[&str]) -> ExitCode {
    if args.contains(&"--list") {
        list();
        return ExitCode::SUCCESS;
    }
    let mut name = None;
    let mut template = "app";
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--template" | "-t" => match it.next() {
                Some(t) => template = t,
                None => return usage("`--template` needs a template's name"),
            },
            a if a.starts_with("--template=") => template = &a["--template=".len()..],
            a if a.starts_with('-') => return usage(&format!("`twila new` has no option `{a}`")),
            a if name.is_none() => name = Some(a),
            _ => return usage("`twila new` makes one app at a time"),
        }
    }
    let Some(name) = name else {
        return usage("`twila new` needs the app's name");
    };
    if !TEMPLATES.iter().any(|t| t.0 == template) {
        eprintln!("error: there's no template called `{template}`");
        eprintln!();
        eprintln!("help: pick one of these");
        for (t, about) in TEMPLATES {
            eprintln!("  │ {t:<14} {about}");
        }
        return ExitCode::FAILURE;
    }
    match create_from(Path::new(name), template) {
        Ok(files) => {
            println!(
                "Created {name}/ from the `{template}` template, with {} files.",
                files.len()
            );
            println!();
            println!("  cd {name}");
            println!("  twila check       # no errors");
            println!("  twila test        # its tests pass");
            println!("  twila dev --web   # see it in the browser");
            println!();
            println!(
                "README.md says what it does and how to change it; AGENTS.md is for AI agents."
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn usage(what: &str) -> ExitCode {
    eprintln!("error: {what}");
    eprintln!();
    eprintln!("help: for example");
    eprintln!("  │ twila new market-list");
    eprintln!("  │ twila new market-list --template tabs");
    eprintln!("  │ twila new --list           # every template");
    ExitCode::FAILURE
}

fn list() {
    println!("Templates for `twila new NAME --template T`:");
    println!();
    for (t, about) in TEMPLATES {
        println!("  {t:<14} {about}");
    }
}

/// `market-list` → `MarketList`, the app's type name.
fn type_name(name: &str) -> String {
    words(name).concat()
}

/// `market-list` → `Market List`, what the phone shows under the icon.
fn display_name(name: &str) -> String {
    words(name).join(" ")
}

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            cs.next()
                .map(|c| c.to_uppercase().chain(cs).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// The files of `template` as written into a project: `_common`'s, then
/// the template's own (which win), with `ABOUT.md` and `WHERE.md` held
/// back to fill holes.
fn files_of(template: &str) -> (Vec<(String, &'static [u8])>, String, String) {
    let mut files: Vec<(String, &'static [u8])> = Vec::new();
    let (mut about, mut where_) = (String::new(), String::new());
    for &(t, path, bytes) in TEMPLATE_FILES {
        if t != "_common" && t != template {
            continue;
        }
        let path = match path {
            "gitignore" => ".gitignore".to_string(),
            "ABOUT.md" if t == template => {
                about = String::from_utf8_lossy(bytes).trim_end().to_string();
                continue;
            }
            "WHERE.md" if t == template => {
                where_ = String::from_utf8_lossy(bytes).trim_end().to_string();
                continue;
            }
            p => p.to_string(),
        };
        if t == "_common" && files.iter().any(|f| f.0 == path) {
            continue;
        }
        files.retain(|f| f.0 != path);
        files.push((path, bytes));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    (files, about, where_)
}

/// Write the new app from `template` into `dir`, which mustn't exist yet
/// (or be empty). Gives the files written.
pub fn create_from(dir: &Path, template: &str) -> Result<Vec<PathBuf>, String> {
    let folder = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let ty = type_name(&folder);
    if ty.is_empty() || !ty.starts_with(|c: char| c.is_alphabetic()) {
        return Err(format!(
            "`{folder}` can't name an app: start it with a letter, like `market-list`"
        ));
    }
    if dir.exists()
        && std::fs::read_dir(dir)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        return Err(format!(
            "`{}` already exists and isn't empty",
            dir.display()
        ));
    }
    let shown = display_name(&folder);
    let id: String = folder
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let (files, about, where_) = files_of(template);
    let fill = |t: &str| {
        t.replace("{{about}}", &about)
            .replace("{{where}}", &where_)
            .replace("{{Type}}", &ty)
            .replace("{{Name}}", &shown)
            .replace("{{id}}", &id)
    };
    let mut out = Vec::new();
    for (path, bytes) in files {
        let p = dir.join(&path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("can't make `{}`: {e}", parent.display()))?;
        }
        let written = match std::str::from_utf8(bytes) {
            Ok(text) => std::fs::write(&p, fill(text)),
            Err(_) => std::fs::write(&p, bytes),
        };
        written.map_err(|e| format!("can't write `{}`: {e}", p.display()))?;
        out.push(p);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(type_name("market-list"), "MarketList");
        assert_eq!(type_name("shop"), "Shop");
        assert_eq!(display_name("market_list"), "Market List");
    }

    /// Every folder in `templates/` is listed, and every listed one has
    /// an app, a README part and an AGENTS part.
    #[test]
    fn every_template_is_listed_and_whole() {
        let mut folders: Vec<&str> = TEMPLATE_FILES
            .iter()
            .map(|f| f.0)
            .filter(|t| *t != "_common")
            .collect();
        folders.dedup();
        let mut listed: Vec<&str> = TEMPLATES.iter().map(|t| t.0).collect();
        listed.sort();
        assert_eq!(folders, listed);
        for (t, _) in TEMPLATES {
            let (files, about, where_) = files_of(t);
            assert!(!about.is_empty() && !where_.is_empty(), "{t}");
            for f in [
                "app/app.twl",
                "README.md",
                "AGENTS.md",
                "CLAUDE.md",
                ".mcp.json",
                ".gitignore",
                "twila.toml",
            ] {
                assert!(files.iter().any(|x| x.0 == f), "{t} has no {f}");
            }
        }
    }
}
