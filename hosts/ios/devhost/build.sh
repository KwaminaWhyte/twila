#!/bin/sh
# Builds the Twila dev host and installs it. Run from anywhere.
#
#   build.sh            the booted iOS simulator (no signing needed);
#                       TWILA_NO_INSTALL=1 only builds
#   build.sh --mac      this Mac (Mac Catalyst): `twila dev --mac` opens it
#   build.sh --device   the connected iPhone; TWILA_TEAM=<your team ID> signs it
#                       (Xcode registers the app and the phone the first time)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
# The `Lottie` view plays through lottie-ios (ADR-031): fetched once.
lottie=$("$here/../lottie.sh")

if [ "${1:-}" = "--device" ]; then
  : "${TWILA_TEAM:?set TWILA_TEAM to your Apple Developer team ID (Xcode > Settings > Accounts)}"
  phone=$(xcrun devicectl list devices 2>/dev/null | awk '/physical/ && /iPhone/ && (/available/ || /connected/) {for (i=1;i<=NF;i++) if (length($i) >= 25 && $i ~ /^[0-9A-F-]+$/) {print $i; exit}}')
  [ -n "$phone" ] || { echo "No iPhone is connected: plug it in and unlock it." >&2; exit 1; }
  xcodebuild -project "$here/TwilaDev.xcodeproj" -scheme TwilaDev -destination "id=$phone" \
    -derivedDataPath "$here/build/dd" DEVELOPMENT_TEAM="$TWILA_TEAM" \
    -allowProvisioningUpdates -allowProvisioningDeviceRegistration -quiet build
  app="$here/build/dd/Build/Products/Debug-iphoneos/TwilaDev.app"
  xcrun devicectl device install app --device "$phone" "$app" >/dev/null
  echo "Installed on the iPhone. The first time, trust it: Settings > General > VPN & Device Management."
  exit 0
fi

if [ "${1:-}" = "--mac" ]; then
  arch=$(uname -m)
  case "$arch" in
    x86_64) target=x86_64-apple-ios-macabi swift_arch=x86_64 ;;
    *) target=aarch64-apple-ios-macabi swift_arch=arm64 ;;
  esac
  rustup target list --installed | grep -q "^$target\$" || rustup target add "$target"
  IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --manifest-path "$repo/Cargo.toml" -p twila-ios --target "$target" --release
  app="$here/build/mac/Twila Dev.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  sdk=$(xcrun --sdk macosx --show-sdk-path)
  # UIKit for the Mac is in the macOS SDK's iOSSupport.
  xcrun --sdk macosx swiftc \
    -sdk "$sdk" -target "$swift_arch-apple-ios17.0-macabi" -swift-version 5 -O \
    -I "$here/../ffi/include" \
    -I "$sdk/System/iOSSupport/usr/lib/swift" -L "$sdk/System/iOSSupport/usr/lib/swift" \
    -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" \
    -F "$lottie/ios-arm64_x86_64-maccatalyst" \
    -L "$repo/target/$target/release" -ltwila_ios \
    "$here/../Sources/Twila/"*.swift "$here/DevApp.swift" \
    -o "$app/Contents/MacOS/TwilaDev"
  plist="$app/Contents/Info.plist"
  cp "$here/Info.plist" "$plist"
  cp "$here/app.twl" "$app/Contents/Resources/"
  edit() { /usr/libexec/PlistBuddy -c "$1" "$plist"; }
  edit "Set :CFBundleIdentifier dev.twila.devhost.mac"
  edit "Delete :MinimumOSVersion"
  edit "Delete :UIRequiresFullScreen"
  edit "Add :LSMinimumSystemVersion string 14.0"
  # 6: the Mac's own look and size, not an iPad app scaled down.
  edit "Delete :UIDeviceFamily"
  edit "Add :UIDeviceFamily array"
  edit "Add :UIDeviceFamily:0 integer 6"
  codesign --force --sign - "$app" >/dev/null 2>&1 || true
  echo "Built $app"
  exit 0
fi

# The simulator runs the Mac's architecture; TWILA_SIM_ARCH=x86_64 builds
# for an Intel Mac's simulator from Apple silicon (releases do).
case "${TWILA_SIM_ARCH:-$(uname -m)}" in
  x86_64) target=x86_64-apple-ios swift_target=x86_64-apple-ios17.0-simulator ;;
  *) target=aarch64-apple-ios-sim swift_target=arm64-apple-ios17.0-simulator ;;
esac
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --manifest-path "$repo/Cargo.toml" -p twila-ios --target $target --release
app="$here/build/TwilaDev.app"
rm -rf "$app"
mkdir -p "$app"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc \
  -sdk "$sdk" -target "$swift_target" -swift-version 5 -O \
  -I "$here/../ffi/include" \
  -F "$lottie/ios-arm64_x86_64-simulator" \
  -L "$repo/target/$target/release" -ltwila_ios \
  "$here/../Sources/Twila/"*.swift "$here/DevApp.swift" \
  -o "$app/TwilaDev"
cp "$here/Info.plist" "$here/app.twl" "$app/"
codesign --force --sign - "$app" >/dev/null 2>&1 || true
if [ -n "${TWILA_NO_INSTALL:-}" ]; then
  echo "Built $app (TWILA_NO_INSTALL: not installed)"
elif xcrun simctl list devices booted | grep -q Booted; then
  xcrun simctl install booted "$app"
  echo "Installed on the booted simulator: $app"
else
  echo "Built $app (no simulator is booted: \`xcrun simctl boot \"iPhone 17\"\`)"
fi
