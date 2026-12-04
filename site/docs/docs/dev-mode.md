---
title: "Dev mode and hot reload"
description: "Keep state while you edit."
lastUpdated: 1796342400000
prev: {"text": "The kente CLI", "link": "/docs/cli"}
next: {"text": "Driving an app", "link": "/docs/drive"}
---

# Dev mode and hot reload

## Browser preview

```sh
kente dev --web app.kn
```

Edits appear on save and state is kept.

## Android

```sh
kente dev --android app.kn
```

Run on a phone or emulator with hot reload. While this session is running, `kente drive` commands control the app on the phone. Run them from another terminal in the same directory.

## Use a local API

From the repository root, run the Notes example against a local server:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

Start the server in another terminal with `python3 bench/syncserver.py`. The Android dev command sets up `adb reverse` for localhost destinations. The redirect is installed before the first screen launches, so its first request goes to the local server too.

The same `--api origin=url` option is available for browser preview and headless runs. Requests are redirected before matching mocks. With no redirect, a companion `.mocks.json` file is loaded automatically if present.

See [Driving an app](/docs/drive) for commands to use with this session.

## Reference details

<!-- TODO: Add verified API details from the relevant specification and CLI documentation. -->
