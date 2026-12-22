#!/usr/bin/env bash
# Checks the grammar: src/ is what grammar.js makes, the trees in test/corpus
# are as expected, every .twl file in the repository parses without an error,
# and Zed's queries match the grammar. Takes a few seconds.
set -euo pipefail
cd "$(dirname "$0")"
root="$(cd ../.. && pwd)"
# TREE_SITTER names a copy already installed.
ts() {
  if [ -n "${TREE_SITTER:-}" ]; then "$TREE_SITTER" "$@"; else npx -y tree-sitter-cli@0.27.3 "$@"; fi
}
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cp -R src "$tmp/before"
ts generate
diff -rq "$tmp/before" src ||
  { echo "src/ was out of date: it's made again now, commit it"; exit 1; }

ts test >"$tmp/trees" 2>&1 || { cat "$tmp/trees"; exit 1; }

find "$root/examples" "$root/bench" -name '*.twl' -not -path '*/node_modules/*' >"$tmp/files"
echo "$root/crates/twila-types/std/core.twl" >>"$tmp/files"
echo "$root/crates/twila-syntax/test_data/tour.twl" >>"$tmp/files"
if ! ts parse -q --stat --paths "$tmp/files" >"$tmp/out" 2>&1; then
  grep -E 'ERROR|MISSING' "$tmp/out" || cat "$tmp/out"
  exit 1
fi
grep 'Total parses' "$tmp/out"

for q in "$root"/editors/zed/languages/twila/*.scm; do
  ts query -q "$q" "$root/examples/bank/app/app.twl" >"$tmp/q" 2>&1 ||
    { echo "$q"; cat "$tmp/q"; exit 1; }
done
echo "ok"
