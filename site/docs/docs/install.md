---
title: "Install"
description: "Install twila with Homebrew or one command, or build it from source."
lastUpdated: 1796774400000
prev: {"text":"What is Twila?","link":"/docs/introduction"}
next: {"text":"Install and run","link":"/docs/quick-start"}
---

# Install

The current release is [0.1.0-alpha.10](%GITHUB%/releases/tag/v0.1.0-alpha.10), for macOS (Apple silicon or Intel) and Linux (x86_64 or arm64). These docs follow the `main` branch, so a page can describe something newer than the release; the [changelog](%GITHUB%/blob/main/CHANGELOG.md) lists that under Unreleased. Pick one way. The first two need no Rust.

## Homebrew

```sh
brew install kwaminawhyte/twila/twila
```

`brew upgrade twila` updates it.

## The install script

```sh
curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh
```

Once twila.dev is live, `curl -fsSL https://twila.dev/install.sh | sh` runs the same script.

It downloads the release for your machine from GitHub, checks its SHA-256, and puts it in `~/.twila`. Then it adds `~/.twila/bin` to your `PATH` in your shell's file (`~/.zshrc`, `~/.bash_profile` or `~/.bashrc`, fish's `conf.d`, or `~/.profile`) and tells you which one. Open a new terminal and check it worked:

```sh
twila --version
```

```text
twila 0.1.0-alpha.10 (cc3f6ac)
```

The part in brackets is the commit it was built from.

To pin a release, pass `--version`:

```sh
curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh -s -- --version 0.1.0-alpha.10
```

| Option or variable | What it does |
| --- | --- |
| `--version V` | Install release V, not the latest |
| `--no-modify-path` | Leave your shell files alone |
| `TWILA_HOME` | Install somewhere else than `~/.twila` |
| `TWILA_DOWNLOAD_URL` | Download from this folder, not GitHub Releases (a mirror, or a local test) |

Run it again to update. To uninstall, delete `~/.twila` and the two lines it added to your shell file.

To install by hand, download the tarball for your machine and `SHA256SUMS` from the [release page](%GITHUB%/releases/tag/v0.1.0-alpha.10).

## From source

You need Rust 1.88 or newer, with Cargo, and a C compiler (on a Mac, the Xcode command-line tools).

```sh
git clone %GITHUB%.git
cd twila
cargo install --locked --path crates/twila-cli
```

The first build takes a few minutes. A `twila` built this way uses the repository for the dev hosts and the host sources, so keep the folder.

## What you get

A release is one folder:

```text
~/.twila/
  bin/twila                          the command
  share/twila/
    VERSION
    hosts/, crates/, Cargo.toml       the iOS and Android hosts and the runtime, for twila build
    devhost/TwilaDev.app             the dev host for the iOS simulator (macOS only)
    devhost/twila-devhost.apk        the dev host for Android phones and ARM emulators
```

`twila new`, `check`, `fmt`, `test`, `run --headless` and `dev --web` need only `bin/twila`. `twila dev --ios --simulator` and `twila dev --android` install the dev host from `devhost/` the first time, when the simulator or phone doesn't have it.

`twila` looks for these files in this order:

1. `TWILA_HOME`: an install folder (with `share/twila`) or a Twila source folder.
2. `share/twila` beside its own `bin` folder (Homebrew's too).
3. The repository it was built from.

## What still needs more

- **Release builds.** `twila build ios` and `twila build android` compile the runtime into your app, so they need Rust and the phone tools. `twila doctor` lists what's missing.
- **An iPhone.** The dev host for a real iPhone must be signed with your team, so build it from the host sources: `TWILA_TEAM=<team ID> bash ~/.twila/share/twila/hosts/ios/devhost/build.sh --device`. That needs Rust too.
- **Windows.** Not supported. Use WSL with the Linux release.

**Next:** [run an app](/docs/quick-start#run-an-app-in-the-browser) in your browser.
