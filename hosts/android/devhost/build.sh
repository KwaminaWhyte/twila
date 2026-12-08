#!/bin/sh
# Builds the Twila dev host and installs it on the connected phone or
# emulator (`ANDROID_SERIAL` picks one when there are several). Run from
# anywhere. Needs `cargo ndk` and an NDK (`ANDROID_NDK_HOME`, or Android
# Studio's); TWILA_NO_INSTALL=1 only builds.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
cd "$repo"
cargo ndk -t arm64-v8a -t armeabi-v7a -P 24 -o "$here/src/main/jniLibs" build -q -p twila-android --release
cd "$repo/hosts/android"
if [ -n "${TWILA_NO_INSTALL:-}" ]; then
  ./gradlew -q :devhost:assembleDebug
  echo "Built the dev host (TWILA_NO_INSTALL: not installed)"
else
  ./gradlew -q :devhost:installDebug
  echo "Installed the dev host on the device"
fi
