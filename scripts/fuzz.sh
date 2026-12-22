#!/bin/sh
# Fuzz one part of the compiler: scripts/fuzz.sh parser 60
# Targets: lexer parser check fmt ui_proto. Needs nightly Rust and cargo-fuzz.
# Starts from the examples, the tests' programs and past finds, and what
# earlier runs kept in fuzz/corpus. A crash is saved in fuzz/artifacts; once
# fixed, keep its input in crates/twila-syntax/test_data/fuzz.
set -eu
cd "$(dirname "$0")/.."
target=$1
seconds=${2:-600}
mkdir -p "fuzz/corpus/$target"
seeds=
if [ "$target" != ui_proto ]; then
  seeds="examples tests/diagnostics crates/twila-syntax/test_data crates/twila-native-tests/cases"
fi
# shellcheck disable=SC2086
exec cargo +nightly fuzz run "$target" "fuzz/corpus/$target" $seeds -- \
  -max_total_time="$seconds" -timeout=10
