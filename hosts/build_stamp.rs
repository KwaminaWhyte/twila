// The build stamp of a dev host: a hash of the sources it's built from.
// Included (`include!`) by the build scripts of twila-cli, twila-ios and
// twila-android, so `twila dev` and `twila test` can tell a dev host built
// from other sources (an older checkout, another branch) from one that
// matches them. Paths are from the repository's root.

/// The runtime crates a dev host links (`cargo tree -p twila-ios`).
const STAMP_CRATES: &[&str] = &[
    "twila-bytecode",
    "twila-canvas",
    "twila-diagnostics",
    "twila-hir",
    "twila-host",
    "twila-layout",
    "twila-mir",
    "twila-reactive",
    "twila-runtime",
    "twila-std",
    "twila-syntax",
    "twila-types",
    "twila-ui-proto",
    "twila-vm",
];

/// Folders that never go into a host: tests, and what builds make.
const STAMP_SKIP: &[&str] = &[
    "tests",
    "test_data",
    "fixtures",
    "benches",
    "examples",
    "snapshots",
    "target",
    "build",
    "jniLibs",
];

/// What a platform's dev host is built from, beside the runtime crates.
fn stamp_platform(platform: &str) -> &'static [&'static str] {
    match platform {
        "ios" => &[
            "hosts/ios/ffi/src",
            "hosts/ios/ffi/include",
            "hosts/ios/ffi/Cargo.toml",
            "hosts/ios/Sources",
            "hosts/ios/devhost/DevApp.swift",
            "hosts/ios/devhost/app.twl",
            "hosts/ios/devhost/Info.plist",
        ],
        _ => &[
            "hosts/android/jni/src",
            "hosts/android/jni/Cargo.toml",
            "hosts/android/twila/src",
            "hosts/android/devhost/src",
        ],
    }
}

/// The files and folders a platform's stamp hashes, for `rerun-if-changed`.
fn stamp_roots(repo: &std::path::Path, platform: &str) -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = STAMP_CRATES
        .iter()
        .map(|c| repo.join("crates").join(c))
        .collect();
    roots.extend(stamp_platform(platform).iter().map(|p| repo.join(p)));
    roots
}

/// The stamp: 16 hex digits of an FNV-1a hash over each file's path and
/// bytes, in path order.
fn stamp(repo: &std::path::Path, platform: &str) -> String {
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            return;
        }
        // A crate's unit tests (`src/tests.rs`, `src/tests_rich.rs`) aren't
        // in a host either.
        if p.is_file() && (name == "tests.rs" || name.starts_with("tests_")) {
            return;
        }
        if p.is_dir() {
            if STAMP_SKIP.contains(&name) {
                return;
            }
            if let Ok(entries) = std::fs::read_dir(p) {
                for e in entries.flatten() {
                    walk(&e.path(), out);
                }
            }
        } else if p.is_file() {
            out.push(p.to_path_buf());
        }
    }
    let mut files = Vec::new();
    for root in stamp_roots(repo, platform) {
        walk(&root, &mut files);
    }
    let mut named: Vec<(String, std::path::PathBuf)> = files
        .into_iter()
        .map(|f| {
            let rel = f.strip_prefix(repo).unwrap_or(&f).to_string_lossy();
            (rel.replace('\\', "/"), f)
        })
        .collect();
    named.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (rel, f) in &named {
        let bytes = std::fs::read(f).unwrap_or_default();
        eat(rel.as_bytes());
        eat(&[0]);
        eat(&(bytes.len() as u64).to_le_bytes());
        eat(&bytes);
    }
    format!("{h:016x}")
}

/// Tell cargo to run the build script again when any stamped file changes.
fn stamp_rerun(repo: &std::path::Path, platform: &str) {
    for root in stamp_roots(repo, platform) {
        println!("cargo:rerun-if-changed={}", root.display());
    }
}
