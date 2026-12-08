//! Stamps the build with what a matching dev host is built from
//! (`hosts/build_stamp.rs`), one stamp per platform.

include!("../../hosts/build_stamp.rs");

fn main() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (platform, var) in [("ios", "TWILA_HOST_IOS"), ("android", "TWILA_HOST_ANDROID")] {
        println!("cargo:rustc-env={var}={}", stamp(&repo, platform));
        stamp_rerun(&repo, platform);
    }
    println!("cargo:rerun-if-changed=../../hosts/build_stamp.rs");
}
