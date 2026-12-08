//! Stamps the build with what a matching dev host is built from
//! (`hosts/build_stamp.rs`), one stamp per platform, with the git commit
//! it's built from (for `twila --version`), and embeds the starter
//! templates (`templates/`) so an installed `twila new` needs no copy of
//! the repository.

include!("../../hosts/build_stamp.rs");

fn main() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (platform, var) in [("ios", "TWILA_HOST_IOS"), ("android", "TWILA_HOST_ANDROID")] {
        println!("cargo:rustc-env={var}={}", stamp(&repo, platform));
        stamp_rerun(&repo, platform);
    }
    println!("cargo:rerun-if-changed=../../hosts/build_stamp.rs");
    embed_templates(&repo.join("templates"));
    println!("cargo:rustc-env=TWILA_GIT_HASH={}", git_hash(&repo));
}

/// Writes `$OUT_DIR/templates.rs`: `TEMPLATE_FILES`, each file under
/// `templates/` as (template, path in it, bytes), sorted. No new
/// dependency: an `include_bytes!` per file.
fn embed_templates(root: &std::path::Path) {
    println!("cargo:rerun-if-changed=../../templates");
    let mut files = Vec::new();
    walk(root, root, &mut files);
    files.sort();
    let mut out = String::from("pub static TEMPLATE_FILES: &[(&str, &str, &[u8])] = &[\n");
    for (rel, abs) in &files {
        // templates/README.md is about the folder, not a template.
        let Some((template, path)) = rel.split_once('/') else {
            continue;
        };
        out.push_str(&format!(
            "    ({template:?}, {path:?}, include_bytes!({:?})),\n",
            abs.display().to_string()
        ));
    }
    out.push_str("];\n");
    let dest = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("templates.rs");
    std::fs::write(dest, out).unwrap();
}

fn walk(
    root: &std::path::Path,
    dir: &std::path::Path,
    out: &mut Vec<(String, std::path::PathBuf)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        // What running a template's tests or preview in place leaves behind.
        if matches!(
            name.as_str(),
            ".DS_Store" | ".twila" | "target" | "snapshots" | "stored.lock"
        ) {
            continue;
        }
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            let abs = p.canonicalize().unwrap_or(p.clone());
            out.push((rel, abs));
        }
    }
}

/// The short hash of the commit being built, or "" outside a git checkout
/// (a source tarball, no `git` installed). `TWILA_GIT_HASH` overrides it.
fn git_hash(repo: &std::path::Path) -> String {
    println!("cargo:rerun-if-env-changed=TWILA_GIT_HASH");
    if let Ok(h) = std::env::var("TWILA_GIT_HASH") {
        return h;
    }
    let git = |args: &[&str]| -> Option<String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    // Build again when HEAD moves: HEAD itself, the branch it points at,
    // and packed refs.
    for path in ["HEAD", "packed-refs"] {
        if let Some(p) = git(&["rev-parse", "--git-path", path]) {
            println!("cargo:rerun-if-changed={}", repo.join(p).display());
        }
    }
    if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"])
        && let Some(p) = git(&["rev-parse", "--git-path", &r])
    {
        println!("cargo:rerun-if-changed={}", repo.join(p).display());
    }
    git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_default()
}
