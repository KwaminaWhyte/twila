# AGENTS.md: rules for AI agents working on Twila

Read `README.md`, then `docs/07-roadmap.md` to find the current phase. Only work on tasks in the current phase unless asked.

## Source of truth

- Language behaviour: `docs/02-language.md` + `examples/` (examples win if they disagree; then fix the doc)
- Architecture: `docs/03-architecture.md` and `docs/08-decisions.md`. Don't contradict an ADR; propose a new one instead
- Error message style: `docs/04-errors-and-dx.md` §1–2

## Rules

1. **Every new diagnostic** needs: an error code, a snapshot test in `tests/diagnostics/`, a fix-it where possible, and an `explain` entry.
2. **No `unsafe`** outside the FFI modules. Each `unsafe` block needs a `// SAFETY:` comment.
3. **Keep examples compiling.** `examples/*.twl` must pass `twila check` on every commit (from Phase 1).
4. **Performance budgets** in `docs/06-performance-and-reliability.md` are CI gates. Don't raise a limit without an ADR.
5. **Both backends** (VM and Rust codegen) must run every program in `examples/` and `bench/` alike (`crates/twila-native-tests`). A feature isn't done until it works on both.
6. Rust: edition 2024, `cargo fmt`, `cargo clippy -- -D warnings`, no new dependency without saying why in the PR.
7. Small commits; tick the roadmap checkbox in the same PR that completes a task. Commit completed, verified work automatically without waiting for a separate commit request. Include only changes belonging to the task.
8. When unsure about language design, **ask**. Don't invent syntax.

## Commands

```
cargo test --workspace          # all Rust tests
cargo insta review              # review diagnostic snapshots
scripts/fuzz.sh parser 600      # targets: lexer parser check fmt ui_proto
scripts/budgets.py              # performance budgets, as CI does (--apk: the APK too)
twila check examples/           # must pass on every commit (rule 3)
twila fmt --check examples/     # examples stay formatted
cargo run -p twila-syntax --example dump -- file.twl   # print a syntax tree
```

## Gotchas

- The `twila` on PATH is `~/.cargo/bin/twila`, not `target/release/twila`. After a CLI change the owner will use, run `cargo install -q --path crates/twila-cli --force`, or they get the old behaviour.
