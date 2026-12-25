#!/bin/sh
# Checks a release tarball works on its own, with no Twila repository:
#
#   scripts/smoke-tarball.sh dist/twila-aarch64-apple-darwin.tar.gz
#
# Extracts it into a temporary folder, puts its bin first on PATH, and
# from another temporary folder runs `twila new demo`, `twila check` and
# `twila test`. TWILA_NO_REPO=1 stops `twila` from falling back to the
# repository it was built from, so only the tarball's files are used.
set -eu
[ $# -eq 1 ] || { echo "usage: $0 <twila-TARGET.tar.gz>" >&2; exit 2; }
tarball=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
name=$(basename "$tarball" .tar.gz)

tmp=$(mktemp -d 2>/dev/null || mktemp -d -t twila-smoke)
trap 'rm -rf "$tmp"' EXIT INT TERM
mkdir -p "$tmp/install" "$tmp/work"
tar -xzf "$tarball" -C "$tmp/install"
root="$tmp/install/$name"
[ -x "$root/bin/twila" ] || { echo "$name.tar.gz has no $name/bin/twila" >&2; exit 1; }
[ -d "$root/share/twila/hosts" ] || { echo "$name.tar.gz has no share/twila/hosts" >&2; exit 1; }
stray=$(find "$root" -name '._*' | head -n 1)
[ -z "$stray" ] || { echo "$name.tar.gz has macOS's own files in it: $stray" >&2; exit 1; }

unset TWILA_HOME
export TWILA_NO_REPO=1
PATH="$root/bin:$PATH"
export PATH
[ "$(command -v twila)" = "$root/bin/twila" ] || { echo "PATH finds another twila" >&2; exit 1; }

cd "$tmp/work"
twila --version
twila new demo >/dev/null
cd demo
twila check
twila test
for d in "$root"/share/twila/devhost/*; do
  [ -e "$d" ] && echo "dev host: ${d##*/}"
done
echo "ok: $name works on its own"
