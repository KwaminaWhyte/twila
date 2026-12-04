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

## iOS

On a Mac with Xcode and the [iOS dev host](/docs/ios) installed:

```sh
kente dev --ios app.kn
kente dev --ios app.kn --simulator
```

A connected iPhone is preferred by default. `--simulator` explicitly selects the simulator. Both reload on save and keep compatible state. The phone and Mac must share a network; the phone reaches the dev server over Wi-Fi.

Driver commands control the app on the platform started by the dev session. Use another terminal in the same directory.

## Use a local API

From the repository root, run the Notes example against a local server:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

Start the server in another terminal with `python3 bench/syncserver.py`. The Android dev command sets up `adb reverse` for localhost destinations. The redirect is installed before the first screen launches, so its first request goes to the local server too.

The same `--api origin=url` option is available for browser preview, iOS and headless runs. An iOS simulator shares the Mac's network. For an iPhone, localhost API destinations are rewritten to the Mac's network address. Requests are redirected before matching mocks. With no redirect, a companion `.mocks.json` file is loaded automatically if present.

See [Driving an app](/docs/drive) for commands to use with this session.

## Understand reload and state

A save rebuilds the source and loads the updated program into the active dev host. Compatible state is retained so changes to spacing, labels and handlers can be tried without repeating the same setup. Invalid source reports diagnostics; fix those before expecting the next reload.

Hot reload is a development aid, not a persistence test. Use a full restart to check `stored state`, and test changes to saved data models with existing app data. Transient screen state is only expected to live with its owner.

The browser preview uses HTML to represent views. It is useful for logic and layout iteration, while Android and iOS runs verify actual native controls. A release build uses packaged assets and its own app identity; confirm important behavior in that environment too.

Stop the session with Ctrl-C in its terminal or `kente drive stop` from the same directory. Starting a new driver launch replaces the session associated with that directory.

## Native code and game assets

Current phone hosts include the GPU canvas and built-in [device APIs](/docs/device-apis). A standard dev host still cannot compile an app's own Swift or Kotlin during hot reload. Custom native calls use mocks or empty values until you build a host or release app with those implementations. See [Native modules](/docs/native-modules) for the source layout and generated contracts.

For games and sound, the dev server lists top-level files in `assets/` beside the app. Hidden files, subfolders and whitespace in filenames are excluded from that transfer list. The hosts currently compare cached asset sizes, so same-size replacements may remain cached; use a fresh host asset cache when verifying those changes. Release builders copy non-hidden asset files recursively. See [Games](/docs/games) for native commands and packaging.
