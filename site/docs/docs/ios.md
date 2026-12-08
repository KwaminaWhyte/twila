---
title: "Building for iOS"
description: "Set up Xcode, run on an iPhone and export for the App Store."
lastUpdated: 1796774400000
prev: {"text":"Building for Android","link":"/docs/android"}
next: {"text":"Over-the-air updates","link":"/docs/updates"}
---

# Building for iOS

This page sets up Xcode, runs your app on the simulator or an iPhone with hot reload, and builds a signed app for testing or the App Store.

## Set up the tools

You need a Mac with Xcode, and the iOS Rust targets:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
twila doctor
```

The simulator needs no signing. An iPhone build needs your Apple Developer team and an Apple Development certificate. Put the team's ID under `[ios]` in [twila.toml](/docs/app-configuration#signing-team-for-ios) (`team = "ABCDE12345"`), or pass it with `--team` or the `TWILA_TEAM` environment variable, which win over twila.toml. `twila doctor` checks for it; see [E0708](/docs/e0708) if it's missing, revoked or expired.

## Run in the simulator

Boot a simulator that your Xcode has, install the dev host, and run. From the repository root:

```sh
xcrun simctl boot "iPhone 17"
open -a Simulator
hosts/ios/devhost/build.sh
twila dev --ios examples/todos.twl --simulator
```

A [release of twila](/docs/install) carries the simulator's dev host, so skip `build.sh`: the first `twila dev --ios --simulator` installs it.

Saves reload the app and keep its state.

## Run on an iPhone

Build the dev host with your team ID (`ABCDE12345` here is a placeholder), then run without `--simulator`:

```sh
TWILA_TEAM=ABCDE12345 hosts/ios/devhost/build.sh --device
twila dev --ios examples/todos.twl
```

The first time, trust the developer profile in Settings > General > VPN & Device Management, and let the dev host use the local network. iOS won't open an app on a locked iPhone, so when it's locked `twila dev` prints this and waits up to 2 minutes:

```text
Unlock the iPhone: the app starts as soon as it's unlocked.
```

If it stays locked, unlock it and run `twila dev` again. The iPhone reaches the dev server over Wi-Fi, so it must share a network with the Mac. `twila test --ios examples/` runs [tests](/docs/tests) on it.

## Keep the dev host current

Each dev host carries a stamp of the sources it was built from: the runtime and the host's own code, without the crates' unit test files (`tests.rs`, `tests_*.rs`), so a change to a test doesn't ask for a rebuild. When it connects, `twila` compares the stamp with its own. A host built from an older checkout or another branch may run your code differently, so `twila dev` warns and names the command that rebuilds it:

```text
warning: the Twila dev host in the simulator was built from other Twila sources (build <stamp>, this `twila` wants <stamp>), so it may not run this code as `twila` does. Reinstall it:
  bash <repository>/hosts/ios/devhost/build.sh
```

On an iPhone it says "on the iPhone" and names `TWILA_TEAM=<team ID> bash <repository>/hosts/ios/devhost/build.sh --device`. `twila drive` and `twila test` refuse to drive a stale host and print the same message, since its results can't be trusted. Rebuild after you pull or switch branches. With a release of twila, the simulator's message names `xcrun simctl install booted` with the release's dev host instead.

`twila test --ios` waits up to 3 minutes for the dev host to start and connect, printing `waiting for the dev host to start and connect` with the seconds so far every 10 seconds, so a cold simulator isn't a failure. A `twila drive` command waits up to 60 seconds for a host that hasn't connected yet, and 10 seconds for one that was connected and went quiet.

## Build a release

```sh
twila build ios --simulator
twila build ios --team ABCDE12345
```

Run them in the project folder: they find the app in `app/`. For a lone app file, name it: `twila build ios examples/counter.twl --simulator`. With `team` under `[ios]` in twila.toml, the second line is `twila build ios`.

The builder makes an Xcode project for your program. `--simulator` builds and installs on the booted simulator. With a team it archives the app and exports a development-signed `.ipa`, with a size report. It reads [twila.toml](/docs/app-configuration); `--id` overrides the bundle ID and `--out` picks the output folder.

## Widgets and Live Activities

An app with a [`widget`](/docs/widgets) gets a WidgetKit extension in the same build: a second target, `<app id>.widgets`, embedded in the app, with each widget drawn from its defaults for the widget gallery. Both targets get the App Group `group.<app id>`, which carries the app's drawings to the extension. An app that calls `LiveActivity.start` also gets `NSSupportsLiveActivities` in its Info.plist. Live Activities need iOS 16.2 or later. An app without widgets gets none of these.

An App Group needs a paid Apple Developer Program team: the free personal team can't make one, so sign an app with widgets for an iPhone with a paid team. The simulator needs no signing. With automatic signing, Xcode makes the extension's provisioning profile alongside the app's. The dev host has no extension, so in `twila dev` a widget shows only as a preview on a screen. See [What twila build adds](/docs/widgets#what-twila-build-adds).

## Export for the App Store

```sh
twila build ios --team ABCDE12345 --store
twila build ios --team ABCDE12345 --upload
```

`--store` exports for the App Store, and `--upload` also sends the build to App Store Connect for TestFlight. Neither works with `--simulator`. You need:

- A paid Apple Developer Program team.
- An app in App Store Connect with the same bundle ID.
- A 1024 x 1024 icon with no transparency, set in `twila.toml`.
- Either an Apple account of that team signed in to Xcode, or an App Store Connect API key: set `TWILA_ASC_KEY_ID` and `TWILA_ASC_ISSUER_ID`, and put the `.p8` file in `~/.appstoreconnect/private_keys/` or point `TWILA_ASC_KEY_PATH` at it.

## Where it stands

View mappings, release builds and the example tests are recorded as working on an iPhone. The recorded launch time misses its goal, and a TestFlight upload hasn't been recorded yet, so the iOS phase is still open on the [roadmap](%GITHUB%/blob/main/docs/07-roadmap.md).

## Games and native code

The dev host includes the game canvas and the built-in [device APIs](/docs/device-apis). A release build also packages `assets/`, turns on the game renderer when the program has a `game`, and compiles your [native modules](/docs/native-modules) from `native/ios/*.swift`, registered by the generated `App/TwilaNatives.swift` before your program starts.

**Next:** ship a fix to installed apps with [Over-the-air updates](/docs/updates).
