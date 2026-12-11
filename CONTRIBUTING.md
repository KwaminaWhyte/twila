# Contributing to Twila

Thanks for helping. Twila is in alpha, so the most useful thing you can do is build something small and tell us what happened. Code is welcome too.

## Tell us how it went

- **You built something:** fill in the [alpha feedback form](https://github.com/KwaminaWhyte/twila/issues/new?template=alpha-feedback.yml). Five minutes, and it shapes what we fix first.
- **Something broke:** open a [bug report](https://github.com/KwaminaWhyte/twila/issues/new?template=bug-report.yml). The smallest `.twl` file that shows it is worth more than a long story.
- **A question or an idea:** start a thread in [Discussions](https://github.com/KwaminaWhyte/twila/discussions).

## Build it

To use Twila without building it, install the release: `brew install kwaminawhyte/twila/twila`, or `curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh`.

You need Rust 1.88 or newer and a C compiler (on a Mac, the Xcode command-line tools).

```sh
git clone https://github.com/KwaminaWhyte/twila.git
cd twila
cargo install --locked --path crates/twila-cli
twila dev --web examples/counter.twl
```

Android and iOS need more tools; `twila doctor` says what's missing. The [Install and run](https://twila-lang.vercel.app/docs/quick-start) page has the details.

## Before you write code

1. Read [AGENTS.md](AGENTS.md). Its rules apply to people too.
2. Find the current phase in [docs/07-roadmap.md](docs/07-roadmap.md). Work there unless we've agreed otherwise.
3. For a language change, open a Discussion first. We don't add syntax without a decision record in [docs/08-decisions.md](docs/08-decisions.md).

Where the truth lives: the language is `docs/02-language.md` plus `examples/` (the examples win if they disagree). Architecture is `docs/08-decisions.md`. Error style is `docs/04-errors-and-dx.md`.

## Check your change

From the repository root:

```sh
cargo fmt --check
cargo clippy -q --workspace --all-targets -- -D warnings
cargo test -q --workspace
cargo build -q --release -p twila-cli
target/release/twila check examples/
target/release/twila fmt --check examples/
target/release/twila test examples/
```

If you touched `site/`:

```sh
cd site && npm ci && npm run check
```

The rules that trip people up:

- **A new error** needs a code, a snapshot test in `tests/diagnostics/`, a fix where one makes sense, and an `explain` entry.
- **A feature works on both backends**, the VM and the generated Rust, or it isn't done.
- **No `unsafe`** outside the FFI modules, and each block gets a `// SAFETY:` comment.
- **No new dependency** without saying why in the PR.
- **No raised performance budget** without a decision record.
- **Docs move with the code.** Update the site page and the roadmap checkbox in the same PR.
- **Plain words.** Short sentences, no em or en dashes.

## Send it

Small PRs, one idea each. Say what you changed, why, and how you checked it. A maintainer reviews every PR.

## Licence

Twila is dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Unless you say otherwise, any contribution you send for inclusion in Twila, as defined in the Apache-2.0 licence, is dual-licensed the same way, with no extra terms or conditions.

## Conduct

Be kind. Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).
