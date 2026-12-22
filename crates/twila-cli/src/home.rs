//! Where `twila` finds the files it needs beside itself: the iOS and
//! Android host sources (`twila build`), the runtime crates they compile,
//! and the prebuilt dev hosts (`twila dev --ios` / `--android`).
//!
//! An installed `twila` keeps them in `share/twila` next to its `bin`
//! (`~/.twila/bin/twila` and `~/.twila/share/twila`; the same under
//! Homebrew's Cellar). A `twila` built from the repository uses the
//! repository itself. In order:
//!
//! 1. `TWILA_HOME`: an install folder (with `share/twila`) or a Twila
//!    source checkout (with `hosts`).
//! 2. `../share/twila` from the `twila` binary, symlinks resolved.
//! 3. The repository this `twila` was built from, unless `TWILA_NO_REPO`
//!    is set (a release check uses it to prove a tarball stands alone).

use std::path::{Path, PathBuf};

/// Where the files came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `TWILA_HOME`.
    Env,
    /// `share/twila` beside the installed binary.
    Install,
    /// The repository `twila` was built from.
    Repo,
}

/// The folder holding `hosts/` (and `crates/`, `devhost/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub root: PathBuf,
    pub source: Source,
}

/// The prebuilt simulator dev host, in a release's `share/twila`.
pub const IOS_DEV_HOST: &str = "devhost/TwilaDev.app";
/// The dev host `build.sh --mac` makes, in a checkout.
const MAC_DEV_HOST: &str = "hosts/ios/devhost/build/mac/Twila Dev.app";
/// The prebuilt Android dev host.
pub const ANDROID_DEV_HOST: &str = "devhost/twila-devhost.apk";

impl Home {
    /// The prebuilt dev host for `platform` ("ios" or "android"), if this
    /// home has one (releases do; a checkout builds its own).
    pub fn dev_host(&self, platform: &str) -> Option<PathBuf> {
        let rel = match platform {
            "ios" => IOS_DEV_HOST,
            // Built here, not shipped yet.
            "mac" => MAC_DEV_HOST,
            _ => ANDROID_DEV_HOST,
        };
        let p = self.root.join(rel);
        p.exists().then_some(p)
    }
}

/// Is `dir` a folder of Twila files?
fn holds_hosts(dir: &Path) -> bool {
    dir.join("hosts").is_dir()
}

/// The lookup, with its inputs passed in so tests can drive it.
pub fn resolve(env_home: Option<&Path>, exe: Option<&Path>, repo: Option<&Path>) -> Option<Home> {
    let found = |root: PathBuf, source| {
        let root = root.canonicalize().unwrap_or(root);
        Some(Home { root, source })
    };
    if let Some(h) = env_home {
        for dir in [h.join("share/twila"), h.to_path_buf()] {
            if holds_hosts(&dir) {
                return found(dir, Source::Env);
            }
        }
    }
    if let Some(exe) = exe {
        let exe = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
        if let Some(prefix) = exe.parent().and_then(Path::parent) {
            let share = prefix.join("share/twila");
            if holds_hosts(&share) {
                return found(share, Source::Install);
            }
        }
    }
    match repo {
        Some(r) if holds_hosts(r) => found(r.to_path_buf(), Source::Repo),
        _ => None,
    }
}

/// This `twila`'s home.
pub fn home() -> Option<Home> {
    let env_home = std::env::var_os("TWILA_HOME").map(PathBuf::from);
    let exe = std::env::current_exe().ok();
    let repo = std::env::var_os("TWILA_NO_REPO")
        .is_none()
        .then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    resolve(env_home.as_deref(), exe.as_deref(), repo.as_deref())
}

/// What to say when there's no home.
pub const MISSING: &str = "can't find Twila's host files: reinstall Twila (https://twila.dev/install), or set TWILA_HOME to a Twila source folder";

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, dirs: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("twila-home-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for d in dirs {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        root.canonicalize().unwrap()
    }

    #[test]
    fn an_install_finds_share_beside_its_bin() {
        let t = tree("install", &["bin", "share/twila/hosts/ios"]);
        let exe = t.join("bin/twila");
        std::fs::write(&exe, "").unwrap();
        let repo = tree("install-repo", &["hosts"]);
        let h = resolve(None, Some(&exe), Some(&repo)).unwrap();
        assert_eq!(h.source, Source::Install);
        assert_eq!(h.root, t.join("share/twila"));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_binary_finds_the_share_of_the_real_one() {
        // Homebrew links /opt/homebrew/bin/twila to the Cellar's copy.
        let t = tree(
            "cellar",
            &["Cellar/bin", "Cellar/share/twila/hosts", "brew/bin"],
        );
        let real = t.join("Cellar/bin/twila");
        std::fs::write(&real, "").unwrap();
        let link = t.join("brew/bin/twila");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let h = resolve(None, Some(&link), None).unwrap();
        assert_eq!(h.root, t.join("Cellar/share/twila"));
    }

    #[test]
    fn without_an_install_the_repository_is_used() {
        let t = tree("dev", &["target/release"]);
        let repo = tree("dev-repo", &["hosts"]);
        let h = resolve(None, Some(&t.join("target/release/twila")), Some(&repo)).unwrap();
        assert_eq!(
            h,
            Home {
                root: repo,
                source: Source::Repo
            }
        );
    }

    #[test]
    fn twila_home_wins_as_an_install_or_a_checkout() {
        let install = tree("env-install", &["share/twila/hosts"]);
        let checkout = tree("env-checkout", &["hosts"]);
        let other = tree("env-other", &["bin", "share/twila/hosts"]);
        let exe = other.join("bin/twila");
        let h = resolve(Some(&install), Some(&exe), None).unwrap();
        assert_eq!(
            (h.source, h.root),
            (Source::Env, install.join("share/twila"))
        );
        let h = resolve(Some(&checkout), Some(&exe), None).unwrap();
        assert_eq!((h.source, h.root), (Source::Env, checkout));
        // A TWILA_HOME with nothing in it falls through.
        let empty = tree("env-empty", &[]);
        let h = resolve(Some(&empty), Some(&exe), None).unwrap();
        assert_eq!(h.source, Source::Install);
    }

    #[test]
    fn nothing_found_is_none() {
        let t = tree("none", &["bin"]);
        assert_eq!(resolve(None, Some(&t.join("bin/twila")), None), None);
        assert_eq!(resolve(None, None, Some(&t)), None);
    }

    #[test]
    fn prebuilt_dev_hosts_are_found_when_shipped() {
        let t = tree("devhosts", &["hosts", "devhost/TwilaDev.app"]);
        let h = Home {
            root: t.clone(),
            source: Source::Install,
        };
        assert_eq!(h.dev_host("ios"), Some(t.join(IOS_DEV_HOST)));
        assert_eq!(h.dev_host("android"), None);
        std::fs::write(t.join(ANDROID_DEV_HOST), "").unwrap();
        assert_eq!(h.dev_host("android"), Some(t.join(ANDROID_DEV_HOST)));
    }

    #[test]
    fn the_repository_this_twila_is_built_from_is_a_home() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let h = resolve(None, None, Some(&repo)).unwrap();
        assert!(h.root.join("hosts/ios/Sources/Twila").is_dir());
        assert!(h.root.join("hosts/android/twila").is_dir());
    }
}
