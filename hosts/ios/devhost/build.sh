#!/bin/sh
# Builds the Kente dev host and installs it. Run from anywhere.
#
#   build.sh            the booted iOS simulator (no signing needed);
#                       KENTE_NO_INSTALL=1 only builds
#   build.sh --device   the connected iPhone; KENTE_TEAM=<your team ID> signs it
#                       (Xcode registers the app and the phone the first time)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
# The `Lottie` view plays through lottie-ios (ADR-031): fetched once.
lottie=$("$here/../lottie.sh")

if [ "${1:-}" = "--device" ]; then
  : "${KENTE_TEAM:?set KENTE_TEAM to your Apple Developer team ID (Xcode > Settings > Accounts)}"
  phone=$(xcrun devicectl list devices 2>/dev/null | awk '/physical/ && /iPhone/ && (/available/ || /connected/) {for (i=1;i<=NF;i++) if (length($i) >= 25 && $i ~ /^[0-9A-F-]+$/) {print $i; exit}}')
  [ -n "$phone" ] || { echo "No iPhone is connected: plug it in and unlock it." >&2; exit 1; }
  xcodebuild -project "$here/KenteDev.xcodeproj" -scheme KenteDev -destination "id=$phone" \
    -derivedDataPath "$here/build/dd" DEVELOPMENT_TEAM="$KENTE_TEAM" \
    -allowProvisioningUpdates -allowProvisioningDeviceRegistration -quiet build
  app="$here/build/dd/Build/Products/Debug-iphoneos/KenteDev.app"
  xcrun devicectl device install app --device "$phone" "$app" >/dev/null
  echo "Installed on the iPhone. The first time, trust it: Settings > General > VPN & Device Management."
  exit 0
fi

target=aarch64-apple-ios-sim
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --manifest-path "$repo/Cargo.toml" -p kente-ios --target $target --release
app="$here/build/KenteDev.app"
rm -rf "$app"
mkdir -p "$app"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc \
  -sdk "$sdk" -target arm64-apple-ios17.0-simulator -swift-version 5 -O \
  -I "$here/../ffi/include" \
  -F "$lottie/ios-arm64_x86_64-simulator" \
  -L "$repo/target/$target/release" -lkente_ios \
  "$here/../Sources/Kente/"*.swift "$here/DevApp.swift" \
  -o "$app/KenteDev"
cp "$here/Info.plist" "$here/app.kn" "$app/"
codesign --force --sign - "$app" >/dev/null 2>&1 || true
if [ -n "${KENTE_NO_INSTALL:-}" ]; then
  echo "Built $app (KENTE_NO_INSTALL: not installed)"
elif xcrun simctl list devices booted | grep -q Booted; then
  xcrun simctl install booted "$app"
  echo "Installed on the booted simulator: $app"
else
  echo "Built $app (no simulator is booted: \`xcrun simctl boot \"iPhone 17\"\`)"
fi
