---
title: "Building for Android"
description: "Set up the tools, run on a phone and build an APK or AAB."
lastUpdated: 1796774400000
prev: {"text":"Analytics and flags","link":"/docs/analytics-flags"}
next: {"text":"Building for iOS","link":"/docs/ios"}
---

# Building for Android

This page sets up the Android tools, runs your app on a phone with hot reload, and builds an APK or App Bundle.

## Set up the tools

You need JDK 17, the Android SDK (platform 36 and platform tools) and the NDK, with `adb` on your `PATH`. `ANDROID_HOME` points at the SDK, and `ANDROID_NDK_HOME` can pick an NDK. Then add the Rust targets and the build helper:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo install cargo-ndk
kente doctor
```

`kente doctor` checks each tool and says how to fix what's missing (errors E0701 to E0706).

## Install the dev host

The dev host is an app on the phone that receives your code as you save. Build and install it once, and again after you pull or switch branches. Connect a phone with USB debugging on, or start an ARM emulator, then in the Kente repository:

```sh
bash hosts/android/devhost/build.sh
```

It builds the Rust library with `cargo ndk`, installs the app with Gradle and prints `Installed the dev host on the device`. It runs from any folder. With several devices connected, `ANDROID_SERIAL` picks one; `KENTE_NO_INSTALL=1` builds without installing.

It needs Android 7.0 (API 24) or newer. It contains ARM libraries only, so an x86 emulator won't run it.

### A dev host that matches your kente

Each dev host carries a stamp of the sources it was built from: the runtime and the host's own code, without the crates' unit test files (`tests.rs`, `tests_*.rs`), so a change to a test doesn't ask for a rebuild. When it connects, `kente` compares the stamp with its own. A host built from an older checkout or another branch may run your code differently, so `kente dev` warns and names the command that rebuilds it:

```text
warning: the Kente dev host on the device was built from other Kente sources (build <stamp>, this `kente` wants <stamp>), so it may not run this code as `kente` does. Rebuild and reinstall it:
  bash <repository>/hosts/android/devhost/build.sh
```

For a host from before stamps, the message says it "is older than this `kente` (it doesn't say what it was built from)" instead. `kente drive` and `kente test` refuse to drive a stale host and print the same message, since its results can't be trusted.

`kente test --android` waits up to 3 minutes for the dev host to start and connect, printing `waiting for the dev host to start and connect` with the seconds so far every 10 seconds, so a cold emulator isn't a failure. A `kente drive` command waits up to 60 seconds for a host that hasn't connected yet, and 10 seconds for one that was connected and went quiet.

## Run with hot reload

```sh
kente dev --android examples/todos.kn
```

Kente opens the dev host and connects it with `adb reverse`. Saves reload the app and keep its state. See [Dev mode](/docs/dev-mode) for local APIs, and run `kente test --android examples/` for [tests](/docs/tests) on the phone.

## Build a release

```sh
kente build android
kente build android --aab
```

Run them in the project folder: they find the app in `app/`. For a lone app file, name it: `kente build android examples/counter.kn`.

The first builds an APK per ABI, which you can install directly. `--aab` builds an Android App Bundle, the format Google Play takes. Both print where the files are and a size report. They read [kente.toml](/docs/app-configuration); `--id` overrides the application ID and `--out` picks the output folder.

Run it from any folder: the Rust part builds in the generated project, not where you started it. The release build shrinks the app with R8, and keeps the Kotlin classes Rust calls by name, so device APIs and native modules work in release apps as in the dev host.

The build is signed with a debug key so you can install it. Sign it with your own release key before publishing.

<!-- TODO: Document release-key configuration and store submission after the release workflow is verified. -->

## Widgets and Live Activities

An app with a home screen [`widget`](/docs/widgets) gets, for each one, a `KenteWidget_<Name>` provider class, its `res/xml/kente_widget_<name>.xml` info and a `<receiver>` in the manifest, with `assets/kente-widgets.json` holding each widget drawn from its defaults. A widget that's only a Live Activity gets no provider: it shows as an ongoing notification on the channel `kente.live`. The dev host has no receivers, so in `kente dev` a widget shows only as a preview on a screen. See [What kente build adds](/docs/widgets#what-kente-build-adds).

## Games and native code

The dev host includes the game canvas and the built-in [device APIs](/docs/device-apis). A release build also packages `assets/`, turns on the game renderer when the program has a `game`, and compiles your [native modules](/docs/native-modules) from `native/android/*.kt` (package `kente.app`) against generated bindings in `KenteNatives.kt`.

**Next:** [Building for iOS](/docs/ios).
