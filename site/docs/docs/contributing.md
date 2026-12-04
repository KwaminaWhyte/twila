---
title: "Contributing"
description: "Help build the language and its tools."
lastUpdated: 1796342400000
prev: {"text": "GitHub", "link": "/docs/github"}
next: {"text": "Documentation", "link": "/docs/"}
---

# Contributing

Start with the repository [README](%GITHUB%/blob/main/README.md), [roadmap](%GITHUB%/blob/main/docs/07-roadmap.md) and [AGENTS.md](%GITHUB%/blob/main/AGENTS.md). The roadmap identifies the current phase and its remaining exit checks. Work in that phase unless the maintainer asks for another scope.

## Find the source of truth

Language behavior is described by `docs/02-language.md` and `examples/`; compiling examples take precedence if they disagree, and the doc should then be corrected. Architecture changes must respect the ADRs in `docs/08-decisions.md`. Follow the existing diagnostic style rather than inventing a new one.

Use [Quick start](/docs/quick-start) to build the CLI from source. The website is an independent npm project in `site/`; its README and AGENTS.md describe its content and build rules.

## Verify a compiler change

Run these checks from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p kente-cli -- check examples/
cargo run -p kente-cli -- fmt --check examples/
```

New diagnostics need an error code, a snapshot test, an explain entry and a fix-it where possible. Language features must work in the VM and generated Rust backend. Do not add unsafe code outside FFI modules or relax performance gates without the required ADR.

## Verify a documentation change

Explain the behavior, show a verified example and distinguish current support from planned design. Preserve the supplied examples and attribute device results to their records. For website changes run `npm run check` in `site/`; update `TODOS.md` with `npm run report:todos` after changing content TODOs.

Keep changes focused. Tick a roadmap checkbox only when its task is actually complete, and describe what was checked in the contribution. A compiler implementation is separate from a device exit criterion or a successful store upload.
