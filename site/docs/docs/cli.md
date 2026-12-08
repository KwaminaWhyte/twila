---
title: "The kente CLI"
description: "Every command and option."
lastUpdated: 1796688000000
prev: {"text":"Standard library","link":"/docs/standard-library"}
next: {"text":"Glossary","link":"/docs/glossary"}
---

# The kente CLI

Every `kente` command, grouped by what you're doing. `kente help` prints the same list. To build the CLI, see [Install and run](/docs/quick-start).

## Check and format

| Command | Does |
| --- | --- |
| `kente check [paths]` | Checks `.kn` files for errors and warnings; the current folder if none given. Only errors fail it |
| `kente check --json [paths]` | The same, as JSON for tools and agents |
| `kente fmt [paths]` | Formats files in place |
| `kente fmt --check [paths]` | Only reports files that need formatting |
| `kente explain E0204` | Explains an error code at length; see the [error index](/docs/error-index) |
| `kente i18n extract [paths] --locale fr` | Writes every string the views show into `locales/fr.json` beside the app, keeping translations and adding new strings empty; see [Localization](/docs/localization#write-the-files-with-kente-i18n-extract) |

Given a folder, `check` checks each app in it with the files it imports. Given one file in a folder with a `kente.toml`, it checks that whole app.

## Run and develop

| Command | Does |
| --- | --- |
| `kente dev --web app.kn [--port 7700]` | Browser preview with hot reload |
| `kente dev --android app.kn` | Phone or emulator with hot reload |
| `kente dev --ios app.kn [--simulator]` | iPhone over Wi-Fi, or the simulator, with hot reload |
| `kente run --headless app.kn [--mocks m.json]` | Runs without a screen and prints what it shows |
| `kente drive <command>` | Uses a running app like a person: taps, typing, gestures (`drag`, `pinch`, `swipe`, `longPress`, `doubleTap`) and context menus (`menu`), with `offline`, `pass`, `receive`, `locale`, `permission`, `handedOff`, `tracked`, `flags`, `location`, `pick` and `scan`; see [Driving an app](/docs/drive#commands) |

`run` and `dev` take `--api https://api.example.com=http://localhost:8788` to send one origin's requests elsewhere, before mocks are matched. Without `--mocks`, a `.mocks.json` beside the app is used when there is one. See [Dev mode](/docs/dev-mode).

## Test

| Command | Does |
| --- | --- |
| `kente test [paths]` | Runs `test` blocks headless |
| `kente test --android <paths>` | Runs them on an Android phone or emulator |
| `kente test --ios [--simulator] <paths>` | Runs them on an iPhone or the simulator |
| `kente test --update [paths]` | Runs them and saves their snapshots again |

`--filter text` runs only tests whose name contains the text. `--mocks file.json` picks a mock file. `--update` saves every [snapshot](/docs/tests#snapshots) the tests take again, after a change you meant. See [Tests](/docs/tests).

## Build

| Command | Does |
| --- | --- |
| `kente build android app.kn` | An APK per ABI, with a size report |
| `kente build android app.kn --aab` | An Android App Bundle |
| `kente build ios app.kn --simulator` | Builds and installs on the booted simulator |
| `kente build ios app.kn --team ID` | A development-signed `.ipa` |
| `kente build ios app.kn --team ID --store` | An App Store export |
| `kente build ios app.kn --team ID --upload` | Exports and uploads to App Store Connect |

All builds take `--id` to override the app ID, `--out` to pick the output folder and `--env staging` to build another environment than `production`, and read [kente.toml](/docs/app-configuration). A release build stops when a [secret](/docs/environments#secrets) has no value. They make the icon and splash screen from one image, generate [native module](/docs/native-modules) bindings, compile your `native/` code, copy `assets/` and include the game renderer when the program has a `game`. They write the reasons in `[permissions]` into Info.plist and the Android manifest. See [Android](/docs/android) and [iOS](/docs/ios).

## Tools

| Command | Does |
| --- | --- |
| `kente doctor [--json]` | Checks the tools for Android and iOS builds, with fixes |
| `kente crashes [--clear]` | Prints crash reports from the connected Android phone; see [Crash reports and logs](/docs/crashes) |
| `kente mock-server mocks.json [--port 7701]` | A real HTTP server that answers from a mock file |
| `kente --version` | Prints the version |

## Coming later

`kente new`, `kente mcp`, `kente bench`, `kente add`, an install script and Homebrew.

**Next:** the words these docs use, in the [Glossary](/docs/glossary).
