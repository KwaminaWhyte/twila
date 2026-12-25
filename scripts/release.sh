#!/bin/sh
# Builds the release tarballs into dist/, with SHA256SUMS. Run from anywhere.
#
#   scripts/release.sh                  every target this machine can build
#   scripts/release.sh aarch64-apple-darwin x86_64-unknown-linux-gnu
#
# Targets: aarch64-apple-darwin, x86_64-apple-darwin (macOS: the CLI and
# the iOS simulator dev host), x86_64-unknown-linux-gnu,
# aarch64-unknown-linux-gnu (Linux: the CLI for check, test, web preview
# and Android builds). A target whose Rust target isn't installed is
# skipped with a message (`rustup target add <target>`). Linux targets
# build from macOS with cargo-zigbuild.
#
# Each tarball, twila-<target>.tar.gz, holds one folder, twila-<target>/:
#   bin/twila
#   share/twila/VERSION            what `twila --version` prints
#   share/twila/Cargo.toml, crates/, hosts/
#                                  host and runtime sources: `twila build
#                                  ios|android` compiles them into the app
#   share/twila/devhost/TwilaDev.app        simulator dev host (macOS)
#   share/twila/devhost/twila-devhost.apk   Android dev host
#
# TWILA_NO_DEVHOSTS=1 skips building the dev hosts (faster; the tarballs
# then have none). TWILA_ANDROID_APK=path uses an Android dev host built
# already. TWILA_DIST picks the output folder (default dist/).
# scripts/smoke-tarball.sh checks a tarball works on its own.
set -eu

# All in a function: sh reads the whole of it before running any, so an
# edit to this file mid-run can't change what runs.
main() {
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
dist=${TWILA_DIST:-$repo/dist}
work="$dist/.work"

say() { printf '%s\n' "$*" >&2; }

host_os=$(uname -s)
installed=$(rustup target list --installed 2>/dev/null || true)
has_target() { printf '%s\n' "$installed" | grep -qx "$1"; }

if [ $# -eq 0 ]; then
  set -- aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
fi

# macOS's tar keeps a file's attributes in a `._` file beside it, which on
# Linux is one more source file for Gradle and cargo to trip on.
export COPYFILE_DISABLE=1

rm -rf "$work"
mkdir -p "$work" "$dist"

# The sources every tarball ships: tracked files only, as they are now.
src="$work/share"
mkdir -p "$src"
git ls-files -z -- Cargo.toml Cargo.lock 'LICENSE*' crates hosts |
  tar --no-xattrs --null -T - -cf - | tar -xf - -C "$src"

# The Android dev host: one APK for every tarball.
# TWILA_ANDROID_APK names one built already (the release workflow builds
# it once for every platform).
apk=${TWILA_ANDROID_APK:-}
if [ -n "$apk" ]; then
  [ -f "$apk" ] || { say "TWILA_ANDROID_APK: no file $apk"; exit 1; }
elif [ -z "${TWILA_NO_DEVHOSTS:-}" ]; then
  if command -v cargo-ndk >/dev/null 2>&1 && command -v java >/dev/null 2>&1; then
    say "Building the Android dev host..."
    if TWILA_NO_INSTALL=1 sh hosts/android/devhost/build.sh >&2; then
      apk="$repo/hosts/android/devhost/build/outputs/apk/debug/devhost-debug.apk"
    else
      say "skipped the Android dev host: its build failed (see above)"
    fi
  else
    say "skipped the Android dev host: it needs cargo-ndk and a JDK (\`twila doctor\` checks)"
  fi
fi

built=""
for target in "$@"; do
  case "$target" in
    *-apple-darwin)
      if [ "$host_os" != Darwin ]; then
        say "skipped $target: macOS builds need a Mac"
        continue
      fi
      build="cargo build" ;;
    *-unknown-linux-gnu)
      if [ "$host_os" = Linux ] && [ "$target" = "$(uname -m)-unknown-linux-gnu" ]; then
        build="cargo build"
      elif command -v cargo-zigbuild >/dev/null 2>&1; then
        build="cargo zigbuild"
      else
        say "skipped $target: building it here needs cargo-zigbuild (\`cargo install cargo-zigbuild\`, and zig)"
        continue
      fi ;;
    *)
      say "skipped $target: not a release target"
      continue ;;
  esac
  if ! has_target "$target"; then
    say "skipped $target: its Rust target isn't installed (\`rustup target add $target\`)"
    continue
  fi

  say "Building twila for $target..."
  $build -q --release --locked -p twila-cli --target "$target"
  name="twila-$target"
  out="$work/$name"
  mkdir -p "$out/bin" "$out/share"
  cp "target/$target/release/twila" "$out/bin/twila"
  cp -R "$src" "$out/share/twila"
  for f in LICENSE-MIT LICENSE-APACHE; do
    [ -f "$f" ] && cp "$f" "$out/"
  done

  # What `twila --version` says, read from the binary when it runs here.
  if version=$("$out/bin/twila" --version 2>/dev/null); then :; else
    version="twila $(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
    hash=$(git rev-parse --short=7 HEAD 2>/dev/null || true)
    [ -n "$hash" ] && version="$version ($hash)"
  fi
  printf '%s\n' "$version" > "$out/share/twila/VERSION"

  if [ -n "$apk" ]; then
    mkdir -p "$out/share/twila/devhost"
    cp "$apk" "$out/share/twila/devhost/twila-devhost.apk"
  fi

  # The simulator dev host runs the Mac's architecture.
  case "$target" in
    *-apple-darwin)
      arch=${target%%-*}
      [ "$arch" = aarch64 ] && arch=arm64
      sim=aarch64-apple-ios-sim
      [ "$arch" = x86_64 ] && sim=x86_64-apple-ios
      if [ -n "${TWILA_NO_DEVHOSTS:-}" ]; then :
      elif ! has_target "$sim"; then
        say "skipped the iOS dev host for $target: \`rustup target add $sim\`"
      elif ! xcrun --sdk iphonesimulator --show-sdk-path >/dev/null 2>&1; then
        say "skipped the iOS dev host for $target: it needs Xcode"
      else
        say "Building the iOS simulator dev host ($arch)..."
        TWILA_NO_INSTALL=1 TWILA_SIM_ARCH=$arch sh hosts/ios/devhost/build.sh >&2
        mkdir -p "$out/share/twila/devhost"
        cp -R hosts/ios/devhost/build/TwilaDev.app "$out/share/twila/devhost/TwilaDev.app"
      fi ;;
  esac

  tar --no-xattrs -czf "$dist/$name.tar.gz" -C "$work" "$name"
  built="$built $name.tar.gz"
  say "Wrote $dist/$name.tar.gz ($version)"
done

rm -rf "$work"
if [ -z "$built" ]; then
  say "Built no tarballs."
  exit 1
fi
cd "$dist"
# shellcheck disable=SC2086
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum $built > SHA256SUMS
else
  shasum -a 256 $built > SHA256SUMS
fi
say "Wrote $dist/SHA256SUMS:"
cat SHA256SUMS
}

main "$@"
