---
title: "The kente CLI"
description: "Every command and option."
lastUpdated: 1796774400000
prev: {"text":"Standard library","link":"/docs/standard-library"}
next: {"text":"Glossary","link":"/docs/glossary"}
---

# The kente CLI

Every `kente` command, grouped by what you're doing. `kente help` prints the same list. To build the CLI, see [Install and run](/docs/quick-start).

## Start an app

| Command | Does |
| --- | --- |
| `kente new <name>` | Makes a folder with a two-screen app in `app/` (`app/app.kn`, `app/model.kn`, `app/screens/` and `app/components/`), its tests, and beside `app/` a kente.toml, a README, an `AGENTS.md` for AI agents, a `CLAUDE.md` that imports it, a `.mcp.json` that registers `kente mcp`, and a `.gitignore` |

The new app checks and its tests pass. See [What kente new makes](/docs/quick-start#what-kente-new-makes) and [Using Kente with an agent](/docs/agents#_1-start-the-app-with-kente-new).

## Check and format

| Command | Does |
| --- | --- |
| `kente check [paths]` | Checks `.kn` files for errors and warnings; the current folder if none given. Only errors fail it |
| `kente check --json [paths]` | The same, as JSON for tools and agents |
| `kente fix [paths]` | Applies the `high` confidence fixes `check` suggests, then checks again |
| `kente fix --all [--json] [paths]` | Applies the `medium` ones too, such as a misspelled name; `--json` gives the fixes applied and the new check |
| `kente fmt [paths]` | Formats files in place |
| `kente fmt --check [paths]` | Only reports files that need formatting |
| `kente explain E0204` | Explains an error code at length; see the [error index](/docs/error-index) |
| `kente i18n extract [paths] --locale fr` | Writes every string the views show into `locales/fr.json` in the project folder, keeping translations and adding new strings empty; see [Localization](/docs/localization#write-the-files-with-kente-i18n-extract) |

Given a folder, `check` checks each app in it with the files it imports. Given one file in a folder with a `kente.toml`, it checks that whole app.

## Run and develop

| Command | Does |
| --- | --- |
| `kente dev --web [app] [--port 7700]` | Browser preview with hot reload |
| `kente dev --android [app]` | Phone or emulator with hot reload |
| `kente dev --ios [app] [--simulator]` | iPhone over Wi-Fi, or the simulator, with hot reload |
| `kente run --headless [app] [--mocks m.json]` | Runs without a screen and prints what it shows |
| `kente drive <command>` | Uses a running app like a person: taps, typing, gestures (`drag`, `pinch`, `swipe`, `longPress`, `doubleTap`) and context menus (`menu`), with `offline`, `pass`, `receive`, `locale`, `permission`, `handedOff`, `tracked`, `flags`, `location`, `pick`, `scan`, `willSignIn`, `products`, `willBuy`, `completePurchase`, `willPickContact`, `willPay`, `willCheckout`, `willInstallESim`, `visit`, `push`, `backgroundRefresh`, `widget` and `liveActivities`, and `scrollToEnd` for a list's `more:`; see [Driving an app](/docs/drive#commands) |

`[app]` is the app's entry file, or a folder. Leave it out in a project folder. In a folder, a command takes `app/app.kn`, then `<folder>.kn`, then `app.kn`, so `kente dev --web` in a folder `kente new` made runs `app/app.kn`, and `kente dev --web examples/counter.kn` runs a lone file. The same goes for `kente drive launch`, the builds, `publish-update` and `updates`.

With `--android` or `--ios`, `dev` warns when the phone's dev host was built from other Kente sources than this `kente`, and names the command that rebuilds it (`bash hosts/android/devhost/build.sh`, `bash hosts/ios/devhost/build.sh`); `drive` refuses such a host. See [Keep the phone dev hosts current](/docs/dev-mode#keep-the-phone-dev-hosts-current). In the web preview, the **Dark** button beside **Turn** switches light and dark.

`run` and `dev` take `--api https://api.example.com=http://localhost:8788` to send one origin's requests elsewhere, before mocks are matched. Without `--mocks`, they answer from the `.mocks.json` named for the app beside its entry file (`app.mocks.json` for `app.kn`), then from every `.json` file in the project folder's `mocks/`, by name. See [Dev mode](/docs/dev-mode).

## Test

| Command | Does |
| --- | --- |
| `kente test [paths]` | Runs `test` blocks headless |
| `kente test --android <paths>` | Runs them on an Android phone or emulator |
| `kente test --ios [--simulator] <paths>` | Runs them on an iPhone or the simulator |
| `kente test --update [paths]` | Runs them and saves their snapshots again |

On a phone, `test` waits up to 3 minutes for the dev host to connect, and refuses one built from other Kente sources. `--filter text` runs only tests whose name contains the text. `--mocks file.json` picks one mock file in place of `app.mocks.json` and `mocks/`. `--update` saves every [snapshot](/docs/tests#snapshots) the tests take again, after a change you meant. See [Tests](/docs/tests).

## Build

| Command | Does |
| --- | --- |
| `kente build android [app]` | An APK per ABI, with a size report |
| `kente build android [app] --aab` | An Android App Bundle |
| `kente build ios [app] --simulator` | Builds and installs on the booted simulator |
| `kente build ios [app] --team ID` | A development-signed `.ipa`; `team` under `[ios]` in kente.toml saves `--team` |
| `kente build ios [app] --team ID --store` | An App Store export |
| `kente build ios [app] --team ID --upload` | Exports and uploads to App Store Connect |

All builds take `--id` to override the app ID, `--out` to pick the output folder and `--env staging` to build another environment than `production`, and read [kente.toml](/docs/app-configuration). A release build stops when a [secret](/docs/environments#secrets) has no value. They make the icon and splash screen from one image, generate [native module](/docs/native-modules) bindings, compile your `native/` code, copy `assets/` and include the game renderer when the program has a `game`. They write the reasons in `[permissions]` into Info.plist and the Android manifest, compile each [package's](/docs/packages) native code, register [sign-in](/docs/sign-in#name-the-providers-in-kente-toml) redirect schemes and the Sign in with Apple capability, add push and background refresh for an app that [uses them](/docs/push#kente-toml), add Google Play Billing, the contact picker and the event editor only for an app that [calls them](/docs/purchases#what-the-builds-add), and, with `[updates]`, carry what the app needs to take [over-the-air updates](/docs/updates). See [Android](/docs/android) and [iOS](/docs/ios).

## Packages

| Command | Does |
| --- | --- |
| `kente add <name>[@range]` | Adds a package from the registry, or changes its range, and writes kente.toml and kente.lock |
| `kente add <name> --git URL [--tag T \| --rev R]` | From a git repository; `kente add <git URL>` takes the package's own name |
| `kente add <name> --path DIR` | From a folder on this computer |
| `kente remove <name>` | Takes a package out of kente.toml and kente.lock |
| `kente install` | Fetches every package kente.toml asks for and writes kente.lock |

Run them in the app's [project folder](/docs/glossary#project-folder), or below it, `app/` included: they find the nearest kente.toml. See [Packages](/docs/packages).

## Over-the-air updates

| Command | Does |
| --- | --- |
| `kente publish-update --new-key [app]` | Makes a signing key: the public half into kente.toml, the private half into `.env` |
| `kente publish-update [app]` | Signs the program and assets as the next update and points a channel at it |
| `kente updates list [app]` | Every update, and what each channel runs |
| `kente updates promote <version> --to <channel> [app]` | Points a channel at an update |
| `kente updates rollout <pct> [app]` | Changes how many phones take the channel's update |
| `kente updates rollback [app] [--to VERSION]` | Goes back to the update before, or to one; `--to 0` is the program built into the app |

`publish-update` takes `--channel`, `--rollout`, `--min-host`, `--env` and `--out`; `promote` takes `--rollout`, and `rollout` and `rollback` take `--channel` (`production` unless you say). All take `--out`, `build/updates/<app>` by default. Upload the folder after each. See [Over-the-air updates](/docs/updates).

## Tools

| Command | Does |
| --- | --- |
| `kente doctor [--json]` | Checks the tools for Android and iOS builds, with fixes |
| `kente crashes [--clear]` | Prints crash reports from the connected Android phone; see [Crash reports and logs](/docs/crashes) |
| `kente mock-server mocks.json [--port 7701]` | A real HTTP server that answers from a mock file |
| `kente --version` | Prints the version |

## Editors and agents

| Command | Does |
| --- | --- |
| `kente lsp` | The language server, over stdin and stdout; see [Editor support](/docs/editor) |
| `kente lsp --bench` | Times errors after a keystroke on a generated 10,000-line project |
| `kente mcp` | The MCP server for AI agents, over stdio: `claude mcp add kente -- kente mcp`; see [The MCP server](/docs/mcp) |
| `kente docs --llm` | Prints the whole reference for agents as one Markdown file, about 21,000 tokens |
| `kente docs --llm --out DIR` | Writes it as `DIR/llms-full.txt`, with an index in `DIR/llms.txt` |

## Coming later

`kente bench` on real phones, an install script and Homebrew.

**Next:** the words these docs use, in the [Glossary](/docs/glossary).
