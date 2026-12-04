#!/bin/sh
# Builds the Kente dev host for the iOS simulator and installs it on the
# booted one: hosts/ios/devhost/build/KenteDev.app. Run from anywhere.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
target=aarch64-apple-ios-sim
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --manifest-path "$repo/Cargo.toml" -p kente-ios --target $target --release
app="$here/build/KenteDev.app"
rm -rf "$app"
mkdir -p "$app"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc \
  -sdk "$sdk" -target arm64-apple-ios17.0-simulator -swift-version 5 -O \
  -I "$here/../ffi/include" \
  -L "$repo/target/$target/release" -lkente_ios \
  "$here/../Sources/Kente/"*.swift "$here/DevApp.swift" \
  -o "$app/KenteDev"
cp "$here/Info.plist" "$here/app.kn" "$app/"
codesign --force --sign - "$app" >/dev/null 2>&1 || true
if xcrun simctl list devices booted | grep -q Booted; then
  xcrun simctl install booted "$app"
  echo "Installed on the booted simulator: $app"
else
  echo "Built $app (no simulator is booted: \`xcrun simctl boot \"iPhone 17\"\`)"
fi
