---
title: "Install and run"
description: "Build the CLI, run an app in the browser, check it and test it."
lastUpdated: 1796774400000
prev: {"text":"What is Twila?","link":"/docs/introduction"}
next: {"text":"Tutorial: a market list","link":"/docs/tutorial"}
---

# Install and run

This page gets the `twila` command onto your machine and runs the Counter app in your browser, with edits showing on save.

%STATUS% There is no installer yet, so you build the CLI from source. An install script and Homebrew are coming later.

## What you need

- Rust 1.88 or newer, with Cargo.
- A C compiler and linker. On a Mac, the Xcode command-line tools have both.
- A desktop browser.

Android and iOS need more tools. Their pages cover them: [Building for Android](/docs/android) and [Building for iOS](/docs/ios).

## Build the CLI

```sh
git clone %GITHUB%.git
cd twila
cargo install --locked --path crates/twila-cli
```

This puts `twila` on your `PATH`. The first build downloads and compiles dependencies, so it takes a few minutes. Check it worked:

```sh
twila --version
```

If you'd rather not install it, run `cargo run -p twila-cli --` from the repository wherever these docs say `twila`.

## Run an app in the browser

From the repository root:

```sh
twila dev --web examples/counter.twl
```

Open the URL it prints (port 7700 unless you pass `--port`). Tap the button a few times. Keep the terminal running.

Now open `examples/counter.twl` in your editor, change `"Tap me"` to `"Tap"`, and save. The preview reloads and the count stays where it was: hot reload keeps state that still fits the new code.

`twila dev` always needs a target: `--web` for the browser, `--android` for a phone or emulator, or `--ios` for an iPhone or the simulator.

## Check and test

```sh
twila check examples/counter.twl
twila test examples/counter.twl
```

`check` finds mistakes without running anything. `test` runs the file's `test` blocks on a headless host, with no window:

```text
examples/counter.twl
  ✓ tapping counts, and reset starts over (0 ms)
✓ 1 passed
```

`twila fmt examples/counter.twl` formats a file; `twila fmt --check` only reports. There are no formatter options.

## Start your own app

```sh
twila new market-list
```

```text
Created market-list/ from the `app` template, with 11 files.

  cd market-list
  twila check       # no errors
  twila test        # its tests pass
  twila dev --web   # see it in the browser

README.md says what it does and how to change it; AGENTS.md is for AI agents.
```

For a bigger start, pick a [template](/docs/templates): `twila new my-app --template tabs`
(or `game`, `offline-first`, `auth`, `chat`). `twila new --list` lists them.

You get a two-screen shopping list. Its code is in an `app/` folder: `app/app.twl`, `app/model.twl`, `app/screens/` and `app/components/`, with a test for each screen. `twila.toml` and the docs sit beside `app/`. Run the three commands it prints in `market-list/`; they find the app in `app/` with no file named:

```text
✓ checked 5 files: no errors
```

```text
app/app.twl
  screens/detail.twl
    ✓ an item can be done, then deleted (0 ms)
  screens/home.twl
    ✓ adding an item shows it, and counts it (0 ms)
✓ 2 passed
```

## What twila new makes

```text
market-list/
  README.md               what it does, how to change it, run it and lay it out
  AGENTS.md               rules and commands for AI agents
  CLAUDE.md               one line, @AGENTS.md, for Claude Code
  .mcp.json               registers `twila mcp` for agents that speak MCP
  .gitignore              .twila/, target/ and .env files
  twila.toml              name, id and version, with icon and [ios] team commented out
  app/                    all the Twila code
    app.twl                the app: shared state and the first screen
    model.twl              the Item type
    screens/
      home.twl             the list, and adding to it, with a test
      detail.twl           one item: done, or deleted, with a test
    components/
      item-row.twl         one row of the list
```

`market-list/` is the app's [project folder](/docs/glossary#project-folder): twila.toml, `assets/`, `locales/`, `mocks/`, `native/`, `stored.lock`, `twila.lock` and `.env` go there, beside `app/`, never in it. Commands run in it find the app: `twila dev`, `twila run`, `twila drive launch`, the builds and `twila publish-update` take `app/app.twl` when you don't name a file.

As the app grows, keep to the layout its README and `AGENTS.md` name, so every Twila app reads the same:

| Path | What goes there |
| --- | --- |
| `app/` | All the Twila code |
| `app/app.twl` | The app: state every screen shares (`app.items`), app events, `start` |
| `app/screens/` | One screen per file, with its tests at the bottom |
| `app/components/` | Views more than one screen uses |
| `app/model.twl` | The types (a `model/` folder once it grows) |
| `app/api.twl` | Calls to your server, when the app has one |
| `assets/` | The icon, pictures, fonts and sounds |
| `mocks/` | Canned server answers for `twila dev` and `twila test`: every `.json` file in it is read |
| `locales/` | Translations, one JSON file per language |
| `twila.toml` | Name, id, version, icon, signing team, permissions |

Make a folder only when you need it. For agents, see [Using Twila with an agent](/docs/agents). For errors as you type, see [Editor support](/docs/editor).

## Run on a phone

Run `twila doctor` to see which phone tools you have. It checks more than the browser needs, so a missing SDK doesn't stop anything above.

```sh
twila dev --android examples/counter.twl
twila dev --ios examples/counter.twl --simulator
```

In a project `twila new` made, leave the file out: `twila dev --ios --simulator` in `market-list/` runs `app/app.twl`.

Each needs its dev host installed once: see [Android](/docs/android#install-the-dev-host) and [iOS](/docs/ios#run-in-the-simulator). Both reload on save, like the browser. A dev host built before projects kept their code in `app/` looks for twila.toml beside the entry file and misses it there, so rebuild and install it again.

**Next:** build your own app in the [tutorial](/docs/tutorial).
