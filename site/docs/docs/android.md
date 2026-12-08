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
twila doctor
```

`twila doctor` checks each tool and says how to fix what's missing (errors E0701 to E0706).

## Install the dev host

The dev host is an app on the phone that receives your code as you save. A [release of twila](/docs/install) carries one: the first `twila dev --android` installs it when the phone doesn't have it, and the stale-host warning below names `adb install -r` with its path.

With `twila` built from source, build and install it once, and again after you pull or switch branches. Connect a phone with USB debugging on, or start an ARM emulator, then in the Twila repository:

```sh
bash hosts/android/devhost/build.sh
```

It builds the Rust library with `cargo ndk`, installs the app with Gradle and prints `Installed the dev host on the device`. It runs from any folder. With several devices connected, `ANDROID_SERIAL` picks one; `TWILA_NO_INSTALL=1` builds without installing.

It needs Android 7.0 (API 24) or newer. It contains ARM libraries only, so an x86 emulator won't run it.

### A dev host that matches your twila

Each dev host carries a stamp of the sources it was built from: the runtime and the host's own code, without the crates' unit test files (`tests.rs`, `tests_*.rs`), so a change to a test doesn't ask for a rebuild. When it connects, `twila` compares the stamp with its own. A host built from an older checkout or another branch may run your code differently, so `twila dev` warns and names the command that rebuilds it:

```text
warning: the Twila dev host on the device was built from other Twila sources (build <stamp>, this `twila` wants <stamp>), so it may not run this code as `twila` does. Reinstall it:
  bash <repository>/hosts/android/devhost/build.sh
```

For a host from before stamps, the message says it "is older than this `twila` (it doesn't say what it was built from)" instead. `twila drive` and `twila test` refuse to drive a stale host and print the same message, since its results can't be trusted.

`twila test --android` waits up to 3 minutes for the dev host to start and connect, printing `waiting for the dev host to start and connect` with the seconds so far every 10 seconds, so a cold emulator isn't a failure. A `twila drive` command waits up to 60 seconds for a host that hasn't connected yet, and 10 seconds for one that was connected and went quiet.

## Run with hot reload

```sh
twila dev --android examples/todos.twl
```

Twila opens the dev host and connects it with `adb reverse`. Saves reload the app and keep its state. See [Dev mode](/docs/dev-mode) for local APIs, and run `twila test --android examples/` for [tests](/docs/tests) on the phone.

## Build a release

```sh
twila build android
twila build android --aab
twila build android --release
```

Run them in the project folder: they find the app in `app/`. For a lone app file, name it: `twila build android examples/counter.twl`.

The first builds an APK per ABI, which you can install directly. `--aab` builds an Android App Bundle, the format Google Play takes. Both print where the files are and a size report. They read [twila.toml](/docs/app-configuration); `--id` overrides the application ID and `--out` picks the output folder.

Run it from any folder: the Rust part builds in the generated project, not where you started it. The release build shrinks the app with R8, and keeps the Kotlin classes Rust calls by name, so device APIs and native modules work in release apps as in the dev host.

### Sign for Google Play

`--release` builds the App Bundle you upload to Google Play, signed with your upload key, and stops if there's no key. The other two are signed with your upload key when twila.toml names one, and with a debug key when not: those install, but Play refuses them.

Make an upload key once per app, outside the project:

```sh
mkdir -p ~/.twila-keys/jotter
keytool -genkeypair -v -keystore ~/.twila-keys/jotter/upload.jks \
  -alias upload -keyalg RSA -keysize 2048 -validity 10000
```

Then name it in twila.toml's [`[android]`](/docs/app-configuration#the-upload-key) and give its password as `TWILA_KEYSTORE_PASSWORD`, or in a file `password` beside it (`chmod 600`). Gradle gets the password in its environment; it's never written into the generated project. Back the keystore and its password up somewhere safe: Play only takes updates signed with the same upload key, unless you ask Play Console to reset it.

What a release bundle has for Google Play:

| Play wants | The build |
| --- | --- |
| A recent target SDK (35 or later) | Targets API 36, and runs from API 24 |
| A version code that grows | Minutes since 1970, so each build is higher than the last; the store shows twila.toml's `version` |
| Small, shrunk code | R8 shrinks and obfuscates the Kotlin, and removes unused resources |
| 16 KB memory pages (Android 15 and later) | Native libraries are linked with `max-page-size=16384` |
| An adaptive icon | From `icon` or `logo` on `background`, with the splash screen ([App configuration](/docs/app-configuration)) |

The [showcase apps](/showcase/) are built this way, each with its own key.

## Widgets and Live Activities

An app with a home screen [`widget`](/docs/widgets) gets, for each one, a `TwilaWidget_<Name>` provider class, its `res/xml/twila_widget_<name>.xml` info and a `<receiver>` in the manifest, with `assets/twila-widgets.json` holding each widget drawn from its defaults. A widget that's only a Live Activity gets no provider: it shows as an ongoing notification on the channel `twila.live`. The dev host has no receivers, so in `twila dev` a widget shows only as a preview on a screen. See [What twila build adds](/docs/widgets#what-twila-build-adds).

## Games and native code

The dev host includes the game canvas and the built-in [device APIs](/docs/device-apis). A release build also packages `assets/`, turns on the game renderer when the program has a `game`, and compiles your [native modules](/docs/native-modules) from `native/android/*.kt` (package `twila.app`) against generated bindings in `TwilaNatives.kt`.

**Next:** [Building for iOS](/docs/ios).
