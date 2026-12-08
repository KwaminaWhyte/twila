//! Stamps the build with what it's built from (`hosts/build_stamp.rs`):
//! the dev host reports it, and `kente dev` says when it doesn't match.

include!("../../build_stamp.rs");

fn main() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    println!("cargo:rustc-env=KENTE_BUILD={}", stamp(&repo, "android"));
    stamp_rerun(&repo, "android");
    println!("cargo:rerun-if-changed=../../build_stamp.rs");
}
