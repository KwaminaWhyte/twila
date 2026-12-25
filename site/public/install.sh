#!/bin/sh
# Installs Twila, the `twila` command and what it needs, into ~/.twila.
#
#   curl -fsSL https://twila.dev/install.sh | sh
#   curl -fsSL https://twila.dev/install.sh | sh -s -- --version 0.1.0-alpha.10
#
# Options:
#   --version V        install release V (default: the latest)
#   --no-modify-path   don't add ~/.twila/bin to PATH in your shell's rc file
#   --help             this text
#
# Environment:
#   TWILA_HOME          where to install (default: ~/.twila)
#   TWILA_DOWNLOAD_URL  the folder holding the release files, instead of
#                       GitHub Releases (twila-<target>.tar.gz, SHA256SUMS)
#
# Runs on macOS (Apple silicon, Intel) and Linux (x86_64, arm64).
set -eu

repo="KwaminaWhyte/twila"
version=""
modify_path=1

say() { printf '%s\n' "$*"; }
fail() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      [ $# -ge 2 ] || fail "--version needs a value, like --version 0.1.0-alpha.10"
      version=${2#v}
      shift 2 ;;
    --version=*)
      version=${1#--version=}
      version=${version#v}
      shift ;;
    --no-modify-path)
      modify_path=0
      shift ;;
    -h | --help)
      say "Installs Twila into \$TWILA_HOME (default ~/.twila)."
      say ""
      say "  curl -fsSL https://twila.dev/install.sh | sh"
      say "  curl -fsSL https://twila.dev/install.sh | sh -s -- --version 0.1.0-alpha.10"
      say ""
      say "Options: --version V, --no-modify-path, --help"
      say "Environment: TWILA_HOME (where), TWILA_DOWNLOAD_URL (download from elsewhere)"
      exit 0 ;;
    *)
      fail "unknown option \`$1\` (try --help)" ;;
  esac
done

# What machine is this?
os=$(uname -s)
arch=$(uname -m)
case "$os" in
  Darwin)
    os=apple-darwin
    # A shell under Rosetta says x86_64 on Apple silicon: install the native one.
    if [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
      arch=arm64
    fi ;;
  Linux) os=unknown-linux-gnu ;;
  *) fail "Twila doesn't have a build for $os yet: it runs on macOS and Linux. Build it from source: https://twila.dev/install" ;;
esac
case "$arch" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x86_64 ;;
  *) fail "Twila doesn't have a build for $arch yet. Build it from source: https://twila.dev/install" ;;
esac
target="$arch-$os"
asset="twila-$target.tar.gz"

if [ -n "${TWILA_DOWNLOAD_URL:-}" ]; then
  base=${TWILA_DOWNLOAD_URL%/}
elif [ -n "$version" ]; then
  base="https://github.com/$repo/releases/download/v$version"
else
  base="https://github.com/$repo/releases/latest/download"
fi

home=${TWILA_HOME:-$HOME/.twila}

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL --retry 2 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
else
  fail "this needs curl or wget to download Twila"
fi

if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  fail "this needs sha256sum or shasum to check the download"
fi

tmp=$(mktemp -d 2>/dev/null || mktemp -d -t twila)
trap 'rm -rf "$tmp"' EXIT INT TERM

say "Downloading Twila${version:+ $version} for $target..."
fetch "$base/$asset" "$tmp/$asset" ||
  fail "couldn't download $base/$asset${version:+ (is $version a Twila release? https://github.com/$repo/releases)}"
fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" ||
  fail "couldn't download $base/SHA256SUMS"

want=$(awk -v f="$asset" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS")
[ -n "$want" ] || fail "SHA256SUMS has no line for $asset"
got=$(sha256 "$tmp/$asset")
[ "$got" = "$want" ] || fail "the download is damaged: $asset has SHA-256 $got, expected $want. Try again."
say "Checked its SHA-256."

mkdir -p "$tmp/x"
tar -xzf "$tmp/$asset" -C "$tmp/x"
src="$tmp/x/twila-$target"
[ -x "$src/bin/twila" ] || fail "$asset has no bin/twila"

mkdir -p "$home/bin" "$home/share"
rm -rf "$home/share/twila" "$home/bin/twila"
mv "$src/share/twila" "$home/share/twila"
mv "$src/bin/twila" "$home/bin/twila"
for f in "$src"/LICENSE*; do
  [ -f "$f" ] && mv "$f" "$home/"
done

installed=$("$home/bin/twila" --version 2>/dev/null) || fail "the installed twila doesn't run on this machine"
say "Installed $installed in $home"

bin="$home/bin"
# A path under $HOME reads better as $HOME/... in an rc file.
case "$bin" in
  "$HOME"/*) bin_rc="\$HOME/${bin#"$HOME"/}" ;;
  *) bin_rc=$bin ;;
esac

case ":${PATH:-}:" in
  *":$bin:"*)
    on_path=1 ;;
  *)
    on_path=0 ;;
esac

if [ "$on_path" = 0 ] && [ "$modify_path" = 1 ]; then
  shell=$(basename "${SHELL:-sh}")
  case "$shell" in
    zsh) rc="${ZDOTDIR:-$HOME}/.zshrc"; line="export PATH=\"$bin_rc:\$PATH\"" ;;
    bash)
      if [ "$(uname -s)" = Darwin ]; then rc="$HOME/.bash_profile"; else rc="$HOME/.bashrc"; fi
      line="export PATH=\"$bin_rc:\$PATH\"" ;;
    fish) rc="$HOME/.config/fish/conf.d/twila.fish"; line="fish_add_path \"$bin\"" ;;
    *) rc="$HOME/.profile"; line="export PATH=\"$bin_rc:\$PATH\"" ;;
  esac
  if [ -f "$rc" ] && grep -F "$line" "$rc" >/dev/null 2>&1; then
    say "$rc already adds $bin to PATH."
  else
    mkdir -p "$(dirname "$rc")"
    printf '\n# Twila (https://twila.dev)\n%s\n' "$line" >> "$rc"
    say "Added $bin to PATH in $rc."
  fi
  say ""
  say "Open a new terminal, or run this to use twila now:"
  say "  export PATH=\"$bin:\$PATH\""
elif [ "$on_path" = 0 ]; then
  say ""
  say "$bin isn't on your PATH. Add it:"
  say "  export PATH=\"$bin:\$PATH\""
fi

say ""
say "Make your first app:"
say "  twila new hello && cd hello && twila dev --web"
