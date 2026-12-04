---
title: "Quick start"
description: "Start with the tools available today."
lastUpdated: 1796342400000
prev: {"text": "Introduction", "link": "/docs/introduction"}
next: {"text": "Key ideas", "link": "/docs/key-ideas"}
---

# Quick start

Run the Counter app in a browser, change its source and see the update. A browser preview needs the CLI and a desktop browser; native targets need their additional platform tools.

%STATUS% The install script, Homebrew and `kente new` are coming later.

## Build the CLI from source

Install Rust 1.88 or newer with Cargo and a native C/C++ build toolchain. The repository uses Rust edition 2024 and bundled SQLite, so building needs a system linker and C compiler. On a Mac, these come with the Xcode command-line tools. Android and iOS builds require the additional SDKs in their platform guides.

Clone the repository and run from its root:

```sh
git clone %GITHUB%.git
cd kente
cargo build --locked -p kente-cli
cargo run -p kente-cli -- check examples/counter.kn
cargo run -p kente-cli -- dev --web examples/counter.kn
```

Open the preview URL printed by the CLI. Keep that terminal running. The first build downloads and compiles dependencies, so it takes longer than subsequent edits.

These commands run directly from the checkout. If you want the `kente` command on your PATH, install the local package:

```sh
cargo install --locked --path crates/kente-cli
```

The remaining guides use `kente` as that installed command. You can also replace it with `cargo run -p kente-cli --` while working in the repository.

## Understand the app

<<< @/snippets/counter.kn

The app owns a count, displays it in a label and increments it from a button handler. Tap the button a few times. In `examples/counter.kn`, change the label text or the column gap and save. The preview reloads and keeps compatible state, so your count should remain.

The repository's Counter also includes a Reset button and a UI test. The compact excerpt above focuses on the first interaction.

## Check and test

```sh
kente check examples/counter.kn
kente fmt --check examples/counter.kn
kente test examples/counter.kn
```

`check` reports source errors, `fmt --check` reports formatting differences and `test` drives the Counter UI headlessly. A passing headless test verifies app behavior; inspect a native target for its platform appearance.

## Run on a device

Run `kente doctor` to inspect the installed tools. It checks more than the browser preview needs, so a missing Android or iOS SDK does not prevent the web-only steps above.

After following [Android setup](/docs/android), run:

```sh
kente dev --android examples/counter.kn
```

On a Mac with Xcode and the [iOS dev host](/docs/ios) installed, use `kente dev --ios examples/counter.kn` for a connected iPhone or append `--simulator` for a simulator. Native dev sessions also reload on save. See [dev mode](/docs/dev-mode) for state preservation and local APIs, or continue to [Key ideas](/docs/key-ideas).

<!-- TODO: Add installation steps when the alpha is available. -->
