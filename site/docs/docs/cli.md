---
title: "The kente CLI"
description: "Commands available in development today."
lastUpdated: 1796342400000
prev: {"text": "Tests", "link": "/docs/tests"}
next: {"text": "Dev mode and hot reload", "link": "/docs/dev-mode"}
---

# The kente CLI

## Check, format and test

```sh
kente check
kente check --json
kente fmt
kente test
kente explain E0204
kente doctor
```

## Run and build

```sh
kente dev --web app.kn
kente dev --android app.kn
kente run --headless
kente drive
kente build android app.kn
kente build android app.kn --aab
kente mock-server mocks.json
kente crashes
```

## Development options

`run` and `dev` accept `--api origin=url` for redirecting API requests. The redirect applies before the first screen launches in Android dev mode.

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

`--mocks file.json` selects a mock file. Without an explicit mock file, the CLI loads a companion `.mocks.json` beside the app when one exists. See [Dev mode](/docs/dev-mode) and [Driving an app](/docs/drive) for a complete session workflow.

## Coming later

`kente build ios`, `kente mcp`, `kente new`, `kente bench`, an install script and Homebrew.

<!-- TODO: Add complete command arguments from docs/04-errors-and-dx.md. -->
