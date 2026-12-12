//! Embeds the docs `docs_search` looks through: the language reference
//! (docs/02-language.md) and the website's Markdown pages, so an installed
//! `twila` can search them without the repository.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() {
    // Asked when it runs: a build script kept from before the repository
    // moved would look in its old folder, and embed nothing.
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let reference = root.join("docs/02-language.md");
    if reference.is_file() {
        files.push(("docs/02-language.md".into(), reference));
    }
    let site = root.join("site/docs/docs");
    println!("cargo:rerun-if-changed={}", site.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("docs/02-language.md").display()
    );
    if let Ok(dir) = std::fs::read_dir(&site) {
        let mut pages: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        pages.sort();
        for p in pages {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            files.push((format!("site/docs/docs/{name}"), p));
        }
    }
    let snippets = root.join("site/docs/snippets");
    println!("cargo:rerun-if-changed={}", snippets.display());
    let dir = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("docs");
    std::fs::create_dir_all(&dir).unwrap();
    let mut out = String::from("pub static DOCS: &[(&str, &str)] = &[\n");
    for (i, (name, path)) in files.iter().enumerate() {
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(path).unwrap();
        let text = inline_snippets(&text, &snippets);
        let copy = dir.join(format!("{i}.md"));
        std::fs::write(&copy, text).unwrap();
        writeln!(
            out,
            "    ({name:?}, include_str!({:?})),",
            copy.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    std::fs::write(dir.parent().unwrap().join("docs.rs"), out).unwrap();
}

/// The site's `<<< @/snippets/x.twl` lines, written out as code blocks
/// (as site/scripts/prepare.mjs does for the Markdown exports).
fn inline_snippets(text: &str, snippets: &Path) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let name = line
            .strip_prefix("<<< @/snippets/")
            .map(|n| n.split('{').next().unwrap_or(n).trim());
        match name.and_then(|n| Some((n, std::fs::read_to_string(snippets.join(n)).ok()?))) {
            Some((n, sample)) => {
                let lang = match n.rsplit('.').next() {
                    Some("twl") => "twl",
                    Some("toml") => "toml",
                    _ => "text",
                };
                writeln!(out, "```{lang}\n{}\n```", sample.trim_end()).unwrap();
            }
            None => {
                out.push_str(&line.replace("%PRODUCT%", "Twila"));
                out.push('\n');
            }
        }
    }
    out
}
