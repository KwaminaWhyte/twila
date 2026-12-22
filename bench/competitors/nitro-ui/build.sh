#!/bin/sh
# Builds one benchmark app: build.sh counter|list10k|chat. The three share
# this project; src/App.tsx is a copy of the one built. Needs Bun, JDK 17,
# NDK 29.0.14206865 and CMake 3.22.1 (its folder has Ninja too).
set -eu
cd "$(dirname "$0")"
export BENCH_APP=$1
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Library/Android/sdk}
export PATH="$ANDROID_HOME/cmake/3.22.1/bin:$ANDROID_HOME/platform-tools:$PATH"
[ -d node_modules ] || bun install --frozen-lockfile
cp "apps/$1.tsx" src/App.tsx
bun run android --build-only --release --abi arm64-v8a
mkdir -p build
cp "$(find android/app/build/outputs/apk -name '*release*.apk' | head -1)" "build/$1.apk"
