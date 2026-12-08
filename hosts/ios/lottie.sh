#!/bin/sh
# Fetches Airbnb's lottie-ios as a static xcframework, once, into
# hosts/ios/vendor (ADR-026): the iOS host's `Lottie` view plays through it.
# Static, so apps link it into their binary with nothing to embed or sign.
# Pinned to a release and checked against its checksum. Prints the path.
set -eu
version=4.6.1
sum=88c63fefc9dc6f759fbe6da5292110170a16e1cbf3918c0205c7a7b26ae2eb4a
here=$(cd "$(dirname "$0")" && pwd)
vendor="$here/vendor"
out="$vendor/Lottie-Static.xcframework"
if [ -d "$out" ] && [ "$(cat "$vendor/lottie.version" 2>/dev/null)" = "$version" ]; then
  echo "$out"
  exit 0
fi
mkdir -p "$vendor"
zip="$vendor/lottie-$version.zip"
url="https://github.com/airbnb/lottie-ios/releases/download/$version/Lottie-Static.xcframework.zip"
echo "Fetching lottie-ios $version (once)..." >&2
curl -fsSL -o "$zip" "$url" || { echo "can't download $url" >&2; exit 1; }
got=$(shasum -a 256 "$zip" | cut -d' ' -f1)
if [ "$got" != "$sum" ]; then
  rm -f "$zip"
  echo "lottie-ios $version: checksum $got, expected $sum" >&2
  exit 1
fi
rm -rf "$out"
unzip -q -o "$zip" -d "$vendor"
rm -f "$zip"
echo "$version" > "$vendor/lottie.version"
echo "$out"
