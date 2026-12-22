//! The release files: install.sh, its copy on the site, the Homebrew
//! formula and the version `twila --version` prints.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn the_site_serves_the_same_install_script() {
    assert_eq!(
        read("install.sh"),
        read("site/public/install.sh"),
        "site/public/install.sh is out of date: cp install.sh site/public/install.sh"
    );
}

#[test]
fn the_formula_and_installer_name_this_version() {
    let version = env!("CARGO_PKG_VERSION");
    let formula = read("packaging/homebrew/twila.rb");
    assert!(
        formula.contains(&format!("version \"{version}\"")),
        "packaging/homebrew/twila.rb should be at version {version}"
    );
    for target in [
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "aarch64-unknown-linux-gnu",
        "x86_64-unknown-linux-gnu",
    ] {
        assert!(
            formula.contains(&format!("twila-{target}.tar.gz")),
            "{target}"
        );
    }
    assert!(read("install.sh").starts_with("#!/bin/sh\n"));
}

#[test]
fn the_site_names_this_version() {
    let version = env!("CARGO_PKG_VERSION");
    for file in [
        "site/site.config.json",
        "site/docs/docs/install.md",
        "site/docs/docs/contributing.md",
    ] {
        let text = read(file);
        assert!(text.contains(version), "{file} should say {version}");
        for (at, _) in text.match_indices("0.1.0-alpha.") {
            assert!(
                text[at..].starts_with(version),
                "{file} names another version than {version}: {}",
                text[at..].lines().next().unwrap_or_default()
            );
        }
    }
}

#[test]
fn version_names_the_release() {
    let out = Command::new(env!("CARGO_BIN_EXE_twila"))
        .arg("--version")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let want = format!("twila {}", env!("CARGO_PKG_VERSION"));
    assert!(text.starts_with(&want), "{text}");
    // From a git checkout, the commit follows in brackets.
    let rest = text.trim_end().strip_prefix(&want).unwrap();
    assert!(
        rest.is_empty()
            || (rest.starts_with(" (")
                && rest.ends_with(')')
                && rest[2..rest.len() - 1]
                    .chars()
                    .all(|c| c.is_ascii_hexdigit())),
        "{text}"
    );
}
