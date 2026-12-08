# AGENTS.md: rules for AI agents working on Kente

Read `README.md`, then `docs/07-roadmap.md` to find the current phase. Only work on tasks in the current phase unless asked.

## Source of truth

- Language behaviour: `docs/02-language.md` + `examples/` (examples win if they disagree; then fix the doc)
- Architecture: `docs/03-architecture.md` and `docs/08-decisions.md`. Don't contradict an ADR; propose a new one instead
- Error message style: `docs/04-errors-and-dx.md` §1–2

## Rules

1. **Every new diagnostic** needs: an error code, a snapshot test in `tests/diagnostics/`, a fix-it where possible, and an `explain` entry.
2. **No `unsafe`** outside the FFI modules. Each `unsafe` block needs a `// SAFETY:` comment.
3. **Keep examples compiling.** `examples/*.kn` must pass `kente check` on every commit (from Phase 1).
4. **Performance budgets** in `docs/06-performance-and-reliability.md` are CI gates. Don't raise a limit without an ADR.
5. **Both backends** (VM and Rust codegen) must run every program in `examples/` and `bench/` alike (`crates/kente-native-tests`). A feature isn't done until it works on both.
6. Rust: edition 2024, `cargo fmt`, `cargo clippy -- -D warnings`, no new dependency without saying why in the PR.
7. Small commits; tick the roadmap checkbox in the same PR that completes a task. Commit completed, verified work automatically without waiting for a separate commit request. Include only changes belonging to the task.
8. When unsure about language design, **ask**. Don't invent syntax.

## Commands

```
cargo test --workspace          # all Rust tests
cargo insta review              # review diagnostic snapshots
cd fuzz && cargo +nightly fuzz run parser -- -max_total_time=600   # targets: lexer parser check fmt ui_proto
kente check examples/           # must pass on every commit (rule 3)
kente fmt --check examples/     # examples stay formatted
cargo run -p kente-syntax --example dump -- file.kn   # print a syntax tree
```

## Gotchas

- The `kente` on PATH is `~/.cargo/bin/kente`, not `target/release/kente`. After a CLI change the owner will use, run `cargo install -q --path crates/kente-cli --force`, or they get the old behaviour.
