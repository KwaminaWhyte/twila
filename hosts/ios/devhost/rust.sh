#!/bin/sh
# Xcode build phase: the Rust runtime for the platform being built.
set -eu
repo=$(cd "$PROJECT_DIR/../../.." && pwd)
case "$PLATFORM_NAME" in
  iphonesimulator) target=aarch64-apple-ios-sim ;;
  *) target=aarch64-apple-ios ;;
esac
export PATH="$HOME/.cargo/bin:$PATH"
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --manifest-path "$repo/Cargo.toml" -p twila-ios --target $target --release
