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
  kente check            # no errors
  kente test             # its tests pass
  kente dev --web app.kn # see it in the browser

README.md says how it's laid out; AGENTS.md is for AI agents.
```

You get a two-screen shopping list split into `app.kn`, `model.kn`, a `screens/` folder and a `components/` folder, with a test for each screen and a `kente.toml`. Run the three commands it prints:

```text
✓ checked 5 files: no errors
```

```text
app.kn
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
  app.kn                  the app: shared state and the first screen
  model.kn                the Item type
  screens/
    home.kn               the list, and adding to it, with a test
    detail.kn             one item: done, or deleted, with a test
  components/
    item-row.kn           one row of the list
```

As the app grows, keep to the layout its README and `AGENTS.md` name, so every Kente app reads the same:

| Path | What goes there |
| --- | --- |
| `app.kn` | The app: state every screen shares (`app.items`), app events, `start` |
| `screens/` | One screen per file, with its tests at the bottom |
| `components/` | Views more than one screen uses |
| `model.kn` | The types (a `model/` folder once it grows) |
| `api.kn` | Calls to your server, when the app has one |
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

Each needs its dev host installed once: see [Android](/docs/android#install-the-dev-host) and [iOS](/docs/ios#run-in-the-simulator). Both reload on save, like the browser.

**Next:** build your own app in the [tutorial](/docs/tutorial).
