#!/usr/bin/env bash
# A copy of this extension that Zed can install before anything is pushed:
#   editors/zed/dev.sh
# then, in Zed, run "zed: install dev extension" and pick editors/zed/.dev/twila.
# Zed takes grammars from a git commit, so the grammar as it is now, committed
# or not, goes into a small repository of its own beside the copy.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dev="$here/.dev"
grammar="$dev/grammar"
ext="$dev/twila"

mkdir -p "$grammar" "$ext"
[ -d "$grammar/.git" ] || git -C "$grammar" init -q
rsync -a --delete --exclude .git "$here/../tree-sitter-twila/" "$grammar/"
git -C "$grammar" add -A
git -C "$grammar" diff --cached --quiet 2>/dev/null ||
  git -C "$grammar" -c user.name=twila -c user.email=dev@localhost -c commit.gpgsign=false \
    commit -qm "The grammar as it is now"
rev="$(git -C "$grammar" rev-parse HEAD)"

rsync -aL --delete --exclude .dev --exclude target --exclude grammars \
  --exclude extension.wasm "$here/" "$ext/"
# The grammar's own table only: the extension's `repository` stays.
awk -v repo="file://$grammar" -v rev="$rev" '
  /^\[/ { in_grammar = ($0 == "[grammars.twila]") }
  in_grammar && /^repository =/ { print "repository = \"" repo "\""; next }
  in_grammar && /^rev =/ { print "rev = \"" rev "\""; next }
  in_grammar && /^path =/ { next }
  { print }
' "$here/extension.toml" > "$ext/extension.toml"

echo "In Zed: \"zed: install dev extension\", then pick $ext"
