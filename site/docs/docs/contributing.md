---
title: "Contributing"
description: "Find the source, follow the rules and check your change."
lastUpdated: 1796601600000
prev: {"text":"Editor support","link":"/docs/editor"}
next: {"text":"Documentation","link":"/docs/"}
---

# Contributing

%PRODUCT% is built in the open on [GitHub](%GITHUB%), in alpha. The latest release is [0.1.0-alpha.3](%GITHUB%/releases/tag/v0.1.0-alpha.3). This page shows where to start and how to check a change.

## Start here

Read the repository's [README](%GITHUB%/blob/main/README.md), [roadmap](%GITHUB%/blob/main/docs/07-roadmap.md) and [AGENTS.md](%GITHUB%/blob/main/AGENTS.md). The roadmap shows the current phase and what's left in it; work there unless the maintainer asks otherwise. [Install and run](/docs/quick-start) builds the CLI.

## Where the truth lives

- **Language:** `docs/02-language.md` and `examples/`. When they disagree, the examples win, and the doc gets fixed.
- **Architecture:** the decisions in `docs/08-decisions.md`. Don't contradict one; propose a new one.
- **Error messages:** the style in `docs/04-errors-and-dx.md`.

## Check a compiler change

From the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
twila check examples/
twila fmt --check examples/
```

A new diagnostic needs an error code, a snapshot test, an `explain` entry and a fix-it where possible. A feature is done when it works on both the VM and the generated Rust backend. No `unsafe` outside the FFI modules, and no raised performance budget without a decision record.

## Check a docs change

The website is its own npm project in `site/`; its `README.md` and `AGENTS.md` explain the rules. Use verified examples, mark future features as coming later, and label performance numbers as goals. Then:

```sh
cd site
npm run check
```

Keep changes small. Tick a roadmap box only when the task is done, and say what you checked.

## Feedback, conduct and licence

- **Tried the alpha?** The [alpha feedback form](%GITHUB%/issues/new?template=alpha-feedback.yml) takes five minutes. Bugs go in a [bug report](%GITHUB%/issues/new?template=bug-report.yml); questions in [Discussions](%GITHUB%/discussions).
- **Conduct:** everyone follows the [Code of Conduct](%GITHUB%/blob/main/CODE_OF_CONDUCT.md), the Contributor Covenant 2.1.
- **Licence:** %PRODUCT% is dual-licensed under MIT OR Apache-2.0. A contribution you send is licensed the same way. [CONTRIBUTING.md](%GITHUB%/blob/main/CONTRIBUTING.md) has the details.

**Next:** back to the [documentation index](/docs/).
