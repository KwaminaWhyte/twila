---
title: "The kente CLI"
description: "Commands available in development today."
lastUpdated: 1796342400000
prev: {"text": "Tests", "link": "/docs/tests"}
next: {"text": "Dev mode and hot reload", "link": "/docs/dev-mode"}
---

# The kente CLI

%STATUS% The commands below are implemented in the source tree.

## Check, format and explain

```sh
kente check examples/
kente check --json examples/
kente fmt --check examples/
kente explain E0204
kente explain E0708
kente doctor
```

## Run and develop

```sh
kente dev --web app.kn
kente dev --android app.kn
kente dev --ios app.kn
kente dev --ios app.kn --simulator
kente run --headless app.kn
kente drive help
```

## Test

```sh
kente test examples/
kente test --android examples/
kente test --ios examples/
kente test --ios --simulator examples/
```

`--filter text` selects test names. `--mocks file.json` selects a mock file. See [Tests](/docs/tests).

## Build and configure

```sh
kente build android app.kn
kente build android app.kn --aab
kente build ios app.kn --simulator
kente build ios app.kn --team ABCDE12345
kente build ios app.kn --team ABCDE12345 --store
kente build ios app.kn --team ABCDE12345 --upload
```

The team ID above is a placeholder. The iOS store and upload options require the account, signing and icon setup in [Building for iOS](/docs/ios). Both release builders read [kente.toml](/docs/app-configuration) beside the app. `--id` overrides the application or bundle ID; `--out` chooses an output directory.

Both release builders also generate [native module contracts](/docs/native-modules), compile the app's platform-specific native sources and package its non-hidden assets. A program containing a game automatically includes the renderer. Android Compose integration uses `[android] compose = true`; see [App configuration](/docs/app-configuration).

## Development options

`run` and `dev` accept `--api origin=url` to redirect requests. Android installs the redirect before the first screen launches. On an iPhone, localhost destinations are rewritten to the Mac's network address.

```sh
kente dev --ios examples/notes.kn --api https://api.example.com=http://localhost:8788
```

Without `--mocks`, a companion `.mocks.json` file is loaded when present. Redirects apply before mock matching. See [Dev mode](/docs/dev-mode) and [Driving an app](/docs/drive).

## Other tools

```sh
kente mock-server mocks.json
kente crashes
```

`kente crashes` currently reads Android crash reports through `adb`; it does not collect reports from iOS. See [Crash reports](/docs/crashes).

## Coming later

`kente mcp`, `kente new`, `kente bench`, an install script and Homebrew.
