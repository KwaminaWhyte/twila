---
title: "Building for iOS"
description: "Dev mode, signing, release builds and App Store export."
lastUpdated: 1796342400000
prev: {"text": "Building for Android", "link": "/docs/android"}
next: {"text": "Games", "link": "/docs/games"}
---

# Building for iOS

iOS dev mode, UI tests and release builds are available in the source tree. There is no public release yet.

## Prepare the toolchain

Use macOS with Xcode and the iOS Rust targets. Run `kente doctor` to check the tools and the Apple Development certificate used for phone builds.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
kente doctor
```

A simulator build needs no signing. For a phone build, use your Apple Developer team through `--team` or the `KENTE_TEAM` environment variable. See [E0708](/docs/e0708) if a certificate is missing, revoked or expired.

## Run in the simulator

From the repository root, boot an available simulator and install the dev host. The recorded setup uses an iPhone 17 simulator:

```sh
xcrun simctl boot "iPhone 17"
open -a Simulator
hosts/ios/devhost/build.sh
kente dev --ios examples/todos.kn --simulator
```

Choose a simulator installed with your Xcode. Edits reload on save and keep compatible state. A connected phone is preferred unless `--simulator` is set.

## Run on an iPhone

Build and install the dev host with your actual team ID:

```sh
KENTE_TEAM=ABCDE12345 hosts/ios/devhost/build.sh --device
kente dev --ios examples/todos.kn
```

`ABCDE12345` is a placeholder. Replace it with your team ID. On first use, trust the developer profile under Settings > General > VPN & Device Management and allow the dev host to use the local network.

The iPhone and Mac must share a network. The device reaches the dev server over Wi-Fi; localhost API targets are rewritten to the Mac's address. The simulator shares the Mac's network. See [Dev mode](/docs/dev-mode) for local APIs.

## Release builds

```sh
kente build ios app.kn --simulator
kente build ios app.kn --team ABCDE12345
```

The builder generates the Rust program, an `.xcframework` and an Xcode project. The simulator option builds and installs on the booted simulator. A phone build archives the app, exports a development-signed `.ipa` and prints a size report.

Use `--id` to override the bundle ID and `--out` to choose an output directory. Set the display name, ID, version and icon in [kente.toml](/docs/app-configuration).

## App Store export and TestFlight tooling

```sh
kente build ios app.kn --team ABCDE12345 --store
kente build ios app.kn --team ABCDE12345 --upload
```

`--store` exports for the App Store. `--upload` also sends the build to App Store Connect for TestFlight. These options need a paid Developer Program team, an app in App Store Connect with the same bundle ID, and the required signing and account setup. They cannot be combined with `--simulator`.

Use an Apple account in the team signed in to Xcode, or an App Store Connect API key. For the key path, the CLI reads `KENTE_ASC_KEY_ID` and `KENTE_ASC_ISSUER_ID`, with the `.p8` file in `~/.appstoreconnect/private_keys/` or a path supplied through `KENTE_ASC_KEY_PATH`.

An App Store export requires a 1024 x 1024 PNG icon without transparency. See [App configuration](/docs/app-configuration).

## Current limits

The recorded iPhone work covers view mappings, release builds and example UI tests. Phase 5 is still open: the recorded launch result misses its exit target, and a successful TestFlight upload has not yet been recorded. Tooling availability does not mean those release checks are complete.

## Games and custom native code

The native host includes the game canvas and built-in sound, haptics, sharing, camera and notification modules. Rebuild an older dev host after updating its native sources. See [Games](/docs/games) for canvas and asset setup and [Device APIs](/docs/device-apis) for system behavior.

Release builds package the `assets/` folder beside the app and enable the game renderer when the program contains a game. Custom native declarations generate contracts and include implementations from the app's platform-specific `native/` directory. Standard dev hosts use mocks or empty values for custom calls unless rebuilt with that implementation. See [Native modules](/docs/native-modules).

iOS native sources belong in `native/ios/*.swift`. The generated Xcode project includes these files and `App/KenteNatives.swift`, which registers implementations before the Kente program starts.
