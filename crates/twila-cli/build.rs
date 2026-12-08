//! Stamps the build with what a matching dev host is built from
//! (`hosts/build_stamp.rs`), one stamp per platform, and with the git
//! commit it's built from, for `twila --version`.

include!("../../hosts/build_stamp.rs");

fn main() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (platform, var) in [("ios", "TWILA_HOST_IOS"), ("android", "TWILA_HOST_ANDROID")] {
        println!("cargo:rustc-env={var}={}", stamp(&repo, platform));
        stamp_rerun(&repo, platform);
    }
    println!("cargo:rerun-if-changed=../../hosts/build_stamp.rs");
    println!("cargo:rustc-env=TWILA_GIT_HASH={}", git_hash(&repo));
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
