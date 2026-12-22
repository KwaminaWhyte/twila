---
title: "Dev mode and hot reload"
description: "Edit and see the change on save, in the browser or on a phone."
lastUpdated: 1796774400000
prev: {"text":"Tests","link":"/docs/tests"}
next: {"text":"Driving an app","link":"/docs/drive"}
---

# Dev mode and hot reload

`twila dev` runs your app and reloads it every time you save, keeping its state, so you can change a label or a handler without tapping your way back to where you were.

```sh
twila dev --web
twila dev --android
twila dev --ios
twila dev --ios --simulator
```

In a [project folder](/docs/glossary#project-folder), leave the file out: the command finds `app/app.twl`. Name a file for a lone app, such as `examples/counter.twl`.

Pick one target per session:

| Target | Runs on | Needs |
| --- | --- | --- |
| `--web` | A browser preview at port 7700 (`--port` to change; a busy port moves to the next free one, and `dev` says which) | Nothing more |
| `--android` | A phone or emulator over USB, with `adb reverse` | The [Android dev host](/docs/android#install-the-dev-host) |
| `--ios` | A connected iPhone over Wi-Fi, or the simulator | The [iOS dev host](/docs/ios#run-in-the-simulator) |
| `--mac` | A window on this Mac (experimental) | Twila's source and Xcode: `bash hosts/ios/devhost/build.sh --mac` first |

`--ios` prefers a connected iPhone; `--simulator` picks the simulator. An iPhone and the Mac must be on the same network. A locked iPhone can't open the app, so `twila dev` prints "Unlock the iPhone: the app starts as soon as it's unlocked." and waits up to 2 minutes for it.

## A window on the Mac

`twila dev --mac` shows the app in a Mac window. It's the iOS app built for the Mac (Mac Catalyst), with the Mac's own controls and dialogs, and it's experimental: for development only, with no `twila build` for it, no menus and no keyboard shortcuts yet. Lay the screen out by [`device.window()`](/docs/views), as for a tablet; `examples/desk.twl` and `examples/folio.twl` in the repository show three panes that become one in a narrow window. There's no Windows or Linux version.

## Who can reach the dev server

The dev server hands out your app's code and its dev secrets, and drives the app, so it answers only you:

- **This computer.** It listens on `127.0.0.1`. Web pages you have open can't use it: it answers only to the names `localhost`, `127.0.0.1` and `[::1]`, and refuses requests other sites' pages make.
- **The iPhone it started.** With an iPhone on Wi-Fi, the server is on the network, and every request must carry a token made for this session, which `twila dev` hands the dev host when it starts it. Anyone else on the network gets `403 Forbidden`.

The code still travels over plain HTTP on your Wi-Fi, so use a network you trust.

## What a reload keeps

A save rebuilds the program and loads it into the running app. State that still fits the new code is kept, so you can try spacing, labels and handlers without starting over. If the source has errors, the terminal prints them and the line "The app keeps running the last code that built." A phone shows the same error, and the app on it goes on running that last code, so you can keep tapping around while you fix it. The next save that builds reloads as usual.

Hot reload doesn't restart the app, so it doesn't test `stored state`. To check that saved data loads, or that a changed stored type still reads old data, restart the app.

The browser preview draws HTML stand-ins for native controls, in your [theme's](/docs/theming) colors, sent again when you change the theme. An [`extern component`](/docs/native-modules#show-a-native-view) shows as a dashed placeholder with its name and "native view, shown on a phone". The preview follows the computer's location, opens a file chooser for the camera and the pickers, and asks for the text a scan reads; see [Location, photos, scanning and audio](/docs/location-media#in-the-web-preview). It's quick for logic and layout; check the look and feel on Android and iOS, and check a release build before shipping.

## Errors on the phone

In a dev build on Android or iOS, an error shows as one line at the bottom of the screen, over the app:

- **Show** expands it to the whole message. **Hide** folds it back to one line.
- **Dismiss** hides it until a different error comes. The same error coming back stays hidden. Once you fix it, the next error shows again.
- An error that stopped the app starting has no **Dismiss**: there's no app behind it to go back to. Fix the code and save.

## Turn the phone

The web preview shows your app in a phone frame. Its **Turn** button, in the bar above the frame, turns the phone on its side and back. The app sees the frame's size as [`device.window()`](/docs/views#fit-the-screen-tablets-and-turned-phones), so views that read it show again, and you can try a two-pane layout without a tablet. With `--android` or `--ios`, turn the phone itself. The dev hosts always turn; [`orientation`](/docs/app-configuration#turning-and-tablets) in twila.toml applies to release builds. The iOS dev host also runs on iPad.

## Light and dark

The preview follows the browser's light or dark setting, as a phone follows its own. The **Dark** button beside **Turn** flips it (it reads **Light** while dark is on), so you can check your [theme's dark colors](/docs/theming#light-and-dark) and [dark pictures](/docs/theming#a-picture-for-dark-mode) without changing the computer's setting. State is kept.

## Keep the phone dev hosts current

The Android and iOS dev hosts carry a stamp of the sources they were built from (unit test files aside). When one connects, `twila dev` compares it with its own, and warns about a host built from an older checkout or another branch, naming the command that rebuilds it: `bash hosts/android/devhost/build.sh`, `bash hosts/ios/devhost/build.sh`, or `TWILA_TEAM=<team ID> bash hosts/ios/devhost/build.sh --device` for an iPhone. `twila drive` and `twila test` refuse to drive a stale host. See [Android](/docs/android#a-dev-host-that-matches-your-twila) and [iOS](/docs/ios#keep-the-dev-host-current).

## Use a local API

`--api origin=url` sends requests for one origin somewhere else, such as a server on your machine. From the repository root, run Notes against the demo sync server:

```sh
python3 bench/syncserver.py
twila dev --android examples/notes.twl --api https://api.example.com=http://localhost:8788
```

Start the server in its own terminal. The redirect is in place before the first screen loads, so even the first request goes to it, and it applies before mocks are matched. On Android, `localhost` reaches your computer through `adb reverse`; on an iPhone, Twila rewrites `localhost` to the Mac's network address; the simulator shares the Mac's network. Without `--api`, the app's `.mocks.json` and the files in the project folder's `mocks/` answer requests; see [Mock requests](/docs/tests#mock-requests-and-native-calls).

## Drive the running app

While a dev session runs, `twila drive` commands from another terminal in the same folder use the app it started: tap, type, read the screen and more. See [Driving an app](/docs/drive).

Stop a session with Ctrl-C, or `twila drive stop` from the same folder.

## Native code and assets

The phone dev hosts include the game canvas, the built-in [device APIs](/docs/device-apis), the scanner and the Lottie player. They can't compile your own Swift or Kotlin during a reload, so [native module](/docs/native-modules) calls get mocks or empty values until you build a release app.

For games and sounds, the dev server sends the files at the top of the `assets/` folder in the [project folder](/docs/glossary#project-folder). It skips hidden files, subfolders and names with spaces, so keep development assets flat with simple names. The hosts compare cached files by size, so a replacement of exactly the same size may not update; clear the host's asset cache when that matters. Release builds copy the whole folder.

**Next:** use a running app from the terminal with [Driving an app](/docs/drive).
