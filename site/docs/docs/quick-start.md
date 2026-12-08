---
title: "Install and run"
description: "Build the CLI, run an app in the browser, check it and test it."
lastUpdated: 1796774400000
prev: {"text":"What is Kente?","link":"/docs/introduction"}
next: {"text":"Tutorial: a market list","link":"/docs/tutorial"}
---

# Install and run

This page gets the `kente` command onto your machine and runs the Counter app in your browser, with edits showing on save.

%STATUS% There is no installer yet, so you build the CLI from source. An install script and Homebrew are coming later.

## What you need

- Rust 1.88 or newer, with Cargo.
- A C compiler and linker. On a Mac, the Xcode command-line tools have both.
- A desktop browser.

Android and iOS need more tools. Their pages cover them: [Building for Android](/docs/android) and [Building for iOS](/docs/ios).

## Build the CLI

```sh
git clone %GITHUB%.git
cd kente
cargo install --locked --path crates/kente-cli
```

This puts `kente` on your `PATH`. The first build downloads and compiles dependencies, so it takes a few minutes. Check it worked:

```sh
kente --version
```

If you'd rather not install it, run `cargo run -p kente-cli --` from the repository wherever these docs say `kente`.

## Run an app in the browser

From the repository root:

```sh
kente dev --web examples/counter.kn
```

Open the URL it prints (port 7700 unless you pass `--port`). Tap the button a few times. Keep the terminal running.

Now open `examples/counter.kn` in your editor, change `"Tap me"` to `"Tap"`, and save. The preview reloads and the count stays where it was: hot reload keeps state that still fits the new code.

`kente dev` always needs a target: `--web` for the browser, `--android` for a phone or emulator, or `--ios` for an iPhone or the simulator.

## Check and test

```sh
kente check examples/counter.kn
kente test examples/counter.kn
```

`check` finds mistakes without running anything. `test` runs the file's `test` blocks on a headless host, with no window:

```text
examples/counter.kn
  ✓ tapping counts, and reset starts over (0 ms)
✓ 1 passed
```

`kente fmt examples/counter.kn` formats a file; `kente fmt --check` only reports. There are no formatter options.

## Start your own app

```sh
kente new market-list
```

```text
Created market-list/ with 11 files.

  cd market-list
  kente check       # no errors
  kente test        # its tests pass
  kente dev --web   # see it in the browser

README.md says how it's laid out; AGENTS.md is for AI agents.
```

You get a two-screen shopping list. Its code is in an `app/` folder: `app/app.kn`, `app/model.kn`, `app/screens/` and `app/components/`, with a test for each screen. `kente.toml` and the docs sit beside `app/`. Run the three commands it prints in `market-list/`; they find the app in `app/` with no file named:

```text
✓ checked 5 files: no errors
```

```text
app/app.kn
  screens/detail.kn
    ✓ an item can be done, then deleted (0 ms)
  screens/home.kn
    ✓ adding an item shows it, and counts it (0 ms)
✓ 2 passed
```

## What kente new makes

```text
market-list/
  README.md               how to run it, and how it's laid out
  AGENTS.md               rules and commands for AI agents
  CLAUDE.md               one line, @AGENTS.md, for Claude Code
  .mcp.json               registers `kente mcp` for agents that speak MCP
  .gitignore              .kente/, target/ and .env files
  kente.toml              name, id and version, with icon and [ios] team commented out
  app/                    all the Kente code
    app.kn                the app: shared state and the first screen
    model.kn              the Item type
    screens/
      home.kn             the list, and adding to it, with a test
      detail.kn           one item: done, or deleted, with a test
    components/
      item-row.kn         one row of the list
```

`market-list/` is the app's [project folder](/docs/glossary#project-folder): kente.toml, `assets/`, `locales/`, `mocks/`, `native/`, `stored.lock`, `kente.lock` and `.env` go there, beside `app/`, never in it. Commands run in it find the app: `kente dev`, `kente run`, `kente drive launch`, the builds and `kente publish-update` take `app/app.kn` when you don't name a file.

As the app grows, keep to the layout its README and `AGENTS.md` name, so every Kente app reads the same:

| Path | What goes there |
| --- | --- |
| `app/` | All the Kente code |
| `app/app.kn` | The app: state every screen shares (`app.items`), app events, `start` |
| `app/screens/` | One screen per file, with its tests at the bottom |
| `app/components/` | Views more than one screen uses |
| `app/model.kn` | The types (a `model/` folder once it grows) |
| `app/api.kn` | Calls to your server, when the app has one |
| `assets/` | The icon, pictures, fonts and sounds |
| `mocks/` | Canned server answers for `kente dev` and `kente test`: every `.json` file in it is read |
| `locales/` | Translations, one JSON file per language |
| `kente.toml` | Name, id, version, icon, signing team, permissions |

Make a folder only when you need it. For agents, see [Using Kente with an agent](/docs/agents). For errors as you type, see [Editor support](/docs/editor).

## Run on a phone

Run `kente doctor` to see which phone tools you have. It checks more than the browser needs, so a missing SDK doesn't stop anything above.

```sh
kente dev --android examples/counter.kn
kente dev --ios examples/counter.kn --simulator
```

In a project `kente new` made, leave the file out: `kente dev --ios --simulator` in `market-list/` runs `app/app.kn`.

Each needs its dev host installed once: see [Android](/docs/android#install-the-dev-host) and [iOS](/docs/ios#run-in-the-simulator). Both reload on save, like the browser. A dev host built before projects kept their code in `app/` looks for kente.toml beside the entry file and misses it there, so rebuild and install it again.

**Next:** build your own app in the [tutorial](/docs/tutorial).
