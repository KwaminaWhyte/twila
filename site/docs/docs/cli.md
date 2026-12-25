---
title: "The twila CLI"
description: "Every command and option."
lastUpdated: 1796774400000
prev: {"text":"Standard library","link":"/docs/standard-library"}
next: {"text":"Glossary","link":"/docs/glossary"}
---

# The twila CLI

Every `twila` command, grouped by what you're doing. `twila help` prints the same list. To build the CLI, see [Install and run](/docs/quick-start).

`twila` on its own says where to start: `twila new my-app`, `twila check`, `twila test` and `twila dev --web`. Every command has its own help, with its options and examples: `twila check --help` and `twila help check` print the same thing.

A mistyped command or option names the one you likely meant, and exits with code 1:

```text
error: `twila` has no command `chek`

help: did you mean `check`?
  │ twila check
```

`twila check --jsn` says ``did you mean `--json`?``, and `twila dev --wbe` says ``did you mean `--web`?``.

## Start an app

| Command | Does |
| --- | --- |
| `twila new <name>` | Makes a folder with a two-screen app in `app/` (`app/app.twl`, `app/model.twl`, `app/screens/` and `app/components/`), its tests, and beside `app/` a twila.toml, a README, an `AGENTS.md` for AI agents, a `CLAUDE.md` that imports it, a `.mcp.json` that registers `twila mcp`, and a `.gitignore` |
| `twila new <name> --template <t>` | The same, from a starter template: `app` (the default), `tabs`, `game`, `offline-first`, `auth` or `chat` |
| `twila new --list` | Lists the templates, one line each |

The new app checks and its tests pass, with no server: `mocks/` answers its requests. See [Starter templates](/docs/templates), [What twila new makes](/docs/quick-start#what-twila-new-makes) and [Using Twila with an agent](/docs/agents#_1-start-the-app-with-twila-new).

## Check and format

| Command | Does |
| --- | --- |
| `twila check [paths]` | Checks `.twl` files for errors and warnings; the current folder if none given. Only errors fail it, with exit code 1 |
| `twila check --json [paths]` | The same, as JSON for tools and agents |
| `twila fix [paths]` | Applies the `high` confidence fixes `check` suggests, then checks again |
| `twila fix --all [--json] [paths]` | Applies the `medium` ones too, such as a misspelled name; `--json` gives the fixes applied and the new check |
| `twila fmt [paths]` | Formats files in place |
| `twila fmt --check [paths]` | Only reports files that need formatting |
| `twila explain E0204` | Explains an error code at length; see the [error index](/docs/error-index) |
| `twila i18n extract [paths] --locale fr` | Writes every string the views show into `locales/fr.json` in the project folder, keeping translations and adding new strings empty; see [Localization](/docs/localization#write-the-files-with-twila-i18n-extract) |

Given a folder, `check` checks each app in it with the files it imports. Given one file in a folder with a `twila.toml`, it checks that whole app.

`check`, `fmt` and `run` refuse a file that isn't `.twl`, such as ``error: `notes.md` isn't a .twl file``, rather than reading it as Twila. Run in a folder with no `.twl` files, `check`, `fmt` and `test` say so and point at `twila new my-app`.

## Run and develop

| Command | Does |
| --- | --- |
| `twila dev --web [app] [--port 7700]` | Browser preview with hot reload |
| `twila dev --android [app]` | Phone or emulator with hot reload |
| `twila dev --ios [app] [--simulator]` | iPhone over Wi-Fi, or the simulator, with hot reload |
| `twila dev --mac [app]` | A window on this Mac, with hot reload (experimental: build its host first, `bash hosts/ios/devhost/build.sh --mac` in Twila's source) |
| `twila run --headless [app] [--mocks m.json] [--env E]` | Runs without a screen and prints its first screen as a tree of views |
| `twila drive <command>` | Uses a running app like a person: taps, typing, gestures (`drag`, `pinch`, `swipe`, `longPress`, `doubleTap`) and context menus (`menu`), with `offline`, `pass`, `receive`, `locale`, `permission`, `handedOff`, `tracked`, `flags`, `location`, `pick`, `scan`, `willSignIn`, `products`, `willBuy`, `completePurchase`, `willPickContact`, `willPay`, `willCheckout`, `willInstallESim`, `visit`, `push`, `backgroundRefresh`, `widget` and `liveActivities`, and `scrollToEnd` for a list's `more:`; see [Driving an app](/docs/drive#commands) |

`[app]` is the app's entry file, or a folder. Leave it out in a project folder. In a folder, a command takes `app/app.twl`, then `<folder>.twl`, then `app.twl`. In a folder `twila new` made, `twila dev --web` runs `app/app.twl`; `twila dev --web examples/counter.twl` runs a lone file. The same goes for `twila drive launch`, the builds, `publish-update` and `updates`.

With `--android` or `--ios`, `dev` warns when the phone's dev host was built from other Twila sources than this `twila`, and names the command that rebuilds it (`bash hosts/android/devhost/build.sh`, `bash hosts/ios/devhost/build.sh`). `drive` refuses such a host. See [Keep the phone dev hosts current](/docs/dev-mode#keep-the-phone-dev-hosts-current). In the web preview, the **Dark** button beside **Turn** switches light and dark.

When the `--port` you ask for is busy, say with another `twila dev` running, `dev --web` takes the next free one and says so:

```text
Port 7700 is busy (another `twila dev`?), so this one uses 7701.
```

`run` and `dev` take `--env` to pick an [environment](/docs/environments) (`dev --env production` uses twila.toml's values and the real servers), and `--api https://api.example.com=http://localhost:8788` to send one origin's requests elsewhere, before mocks are matched. Without `--mocks`, they answer from the `.mocks.json` named for the app beside its entry file (`app.mocks.json` for `app.twl`), then from every `.json` file in the project folder's `mocks/`, by name. See [Dev mode](/docs/dev-mode).

## Test

| Command | Does |
| --- | --- |
| `twila test [paths]` | Runs `test` blocks headless |
| `twila test --android <paths>` | Runs them on an Android phone or emulator |
| `twila test --ios [--simulator] <paths>` | Runs them on an iPhone or the simulator |
| `twila test --update [paths]` | Runs them and saves their snapshots again |

On a phone, `test` waits up to 3 minutes for the dev host to connect, and refuses one built from other Twila sources. `--filter text` runs only tests whose name contains the text. When none does, the run fails with ``error: no test's name contains `text` ``, so a typo can't pass as a green run. A failing test prints its screen as a tree of views and where it failed, under its name. `--mocks file.json` picks one mock file in place of `app.mocks.json` and `mocks/`. `--update` saves every [snapshot](/docs/tests#snapshots) the tests take again, after a change you meant. See [Tests](/docs/tests).

## Build

| Command | Does |
| --- | --- |
| `twila build android [app]` | An APK per ABI, with a size report |
| `twila build android [app] --aab` | An Android App Bundle |
| `twila build android [app] --release` | The App Bundle for Google Play, signed with your [upload key](/docs/android#sign-for-google-play) |
| `twila build ios [app] --simulator` | Builds and installs on the booted simulator |
| `twila build ios [app] --team ID` | A development-signed `.ipa`; `team` under `[ios]` in twila.toml saves `--team` |
| `twila build ios [app] --team ID --store` | An App Store export |
| `twila build ios [app] --team ID --upload` | Exports and uploads to App Store Connect |

All builds read [twila.toml](/docs/app-configuration). They take `--id` to override the app ID, `--out` to pick the output folder and `--env staging` to build another environment than `production`. A release build stops when a [secret](/docs/environments#secrets) has no value. They make the icon and splash screen from one image, generate [native module](/docs/native-modules) bindings, compile your `native/` code, copy `assets/` and include the game renderer when the program has a `game`. They write the reasons in `[permissions]` into Info.plist and the Android manifest, compile each [package's](/docs/packages) native code, and register [sign-in](/docs/sign-in#name-the-providers-in-twila-toml) redirect schemes and the Sign in with Apple capability. They add push and background refresh for an app that [uses them](/docs/push#twila-toml), and Google Play Billing, the contact picker and the event editor only for an app that [calls them](/docs/purchases#what-the-builds-add). With `[updates]`, they carry what the app needs to take [over-the-air updates](/docs/updates). See [Android](/docs/android) and [iOS](/docs/ios).

## Packages

| Command | Does |
| --- | --- |
| `twila add <name>[@range]` | Adds a package from the registry, or changes its range, and writes twila.toml and twila.lock |
| `twila add <name> --git URL [--tag T \| --rev R]` | From a git repository; `twila add <git URL>` takes the package's own name |
| `twila add <name> --path DIR` | From a folder on this computer |
| `twila remove <name>` | Takes a package out of twila.toml and twila.lock |
| `twila install` | Fetches every package twila.toml asks for and writes twila.lock |

Run them in the app's [project folder](/docs/glossary#project-folder), or below it, `app/` included: they find the nearest twila.toml. See [Packages](/docs/packages).

## Over-the-air updates

| Command | Does |
| --- | --- |
| `twila publish-update --new-key [app]` | Makes a signing key: the public half into twila.toml, the private half into `.env` |
| `twila publish-update [app]` | Signs the program and assets as the next update and points a channel at it |
| `twila updates list [app]` | Every update, and what each channel runs |
| `twila updates promote <version> --to <channel> [app]` | Points a channel at an update |
| `twila updates rollout <pct> [app]` | Changes how many phones take the channel's update |
| `twila updates rollback [app] [--to VERSION]` | Goes back to the update before, or to one; `--to 0` is the program built into the app |

`publish-update` takes `--channel`, `--rollout`, `--min-host`, `--env` and `--out`; `promote` takes `--rollout`, and `rollout` and `rollback` take `--channel` (`production` unless you say). All take `--out`, `build/updates/<app>` by default. Upload the folder after each. See [Over-the-air updates](/docs/updates).

## Tools

| Command | Does |
| --- | --- |
| `twila doctor [--json]` | Checks the tools for Android and iOS builds, with fixes |
| `twila crashes [--clear]` | Prints crash reports from the connected Android phone; see [Crash reports and logs](/docs/crashes) |
| `twila bench [app] [--android \| --ios [--simulator]] [--runs 10]` | Release build on the connected phone: launch time, size, memory and frames while flinging. `--minute` measures memory after 60 seconds, `--no-build` skips the build, `--out file.md` picks where the results go; see [Performance and benchmarks](/docs/performance) |
| `twila mock-server mocks.json [--port 7701]` | A real HTTP server that answers from a mock file |
| `twila help [command]` | Every command, or one command's help; `twila <command> --help` is the same |
| `twila --version` | Prints the version |

## Editors and agents

| Command | Does |
| --- | --- |
| `twila lsp` | The language server, over stdin and stdout; see [Editor support](/docs/editor) |
| `twila dap` | The debugger, which editors start; see [Debugging](/docs/editor#debugging) |
| `twila lsp --bench [lines]` | Times errors after a keystroke on a generated project, 10,000 lines unless you say |
| `twila mcp` | The MCP server for AI agents, over stdio: `claude mcp add twila -- twila mcp`; see [The MCP server](/docs/mcp) |
| `twila docs --llm` | Prints the whole reference for agents as one Markdown file, about 25,000 tokens |
| `twila docs --llm --out DIR` | Writes it as `DIR/llms-full.txt`, with an index in `DIR/llms.txt` |

**Next:** the words these docs use, in the [Glossary](/docs/glossary).
