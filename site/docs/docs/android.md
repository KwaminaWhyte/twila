---
title: "Building for Android"
description: "Build a release APK or Android App Bundle."
lastUpdated: 1796342400000
prev: {"text": "App configuration", "link": "/docs/app-configuration"}
next: {"text": "Building for iOS", "link": "/docs/ios"}
---

# Building for Android

Android release builds produce APKs per ABI, or an Android App Bundle, with a size report.

## Prepare the tools

The current host uses JDK 17, Android SDK 36 and an NDK. Install the SDK, platform tools and NDK through your Android toolchain, then make `adb` available on PATH. `ANDROID_HOME` selects the SDK and `ANDROID_NDK_HOME` can select a specific installed NDK.

Add the Rust targets and the Android build helper:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo install cargo-ndk
```

Use `kente doctor` to inspect these tools. Its diagnostics include commands or paths for missing components.

```sh
kente doctor
```

## Install the development host

The dev host contains the runtime that receives source updates. Build it once before starting an Android dev session. From the repository root, after setting `ANDROID_NDK_HOME` to your installed NDK:

```sh
cargo ndk -t arm64-v8a -t armeabi-v7a -P 24 -o hosts/android/devhost/src/main/jniLibs build -p kente-android --release
cd hosts/android
./gradlew :devhost:installDebug
```

Connect a phone with USB debugging enabled or start a compatible emulator before the Gradle install step. The host includes ARM64 and ARMv7 libraries and requires Android API 24 or newer; use an ARM emulator for these binaries. An x86 emulator needs a separately supported ABI build.

Return to the repository root and run:

```sh
kente dev --android examples/todos.kn
```

The command launches the host and forwards its dev-server port with `adb reverse`. Saves hot-reload into the app while keeping compatible state. Rebuild the host when its native runtime or Kotlin code changes. See [Dev mode](/docs/dev-mode) for APIs and [Tests](/docs/tests) for device testing.

## Release build

```sh
kente build android app.kn
kente build android app.kn --aab
```

An APK can be installed directly; an AAB is the bundle format used for store delivery. The command prints output paths and a size report.

Both read the app name, ID, version and icon from [kente.toml](/docs/app-configuration) beside the app file. `--id` overrides the application ID and `--out` chooses an output directory.

## Signing

The generated build uses a debug key so it can be installed for development. Sign with your own release key before publishing to a store.

<!-- TODO: Document release-key configuration and store submission after the release workflow is verified. -->

## Games and custom native code

The native host includes the game canvas and built-in sound, haptics, sharing, camera and notification modules. Rebuild an older dev host after updating its native sources. See [Games](/docs/games) for canvas and asset setup and [Device APIs](/docs/device-apis) for system behavior.

Release builds package the `assets/` folder beside the app and enable the game renderer when the program contains a game. Custom native declarations generate contracts and include implementations from the app's platform-specific `native/` directory. Standard dev hosts use mocks or empty values for custom calls unless rebuilt with that implementation. See [Native modules](/docs/native-modules).

Android native sources belong in `native/android/*.kt`, in package `kente.app`. Use `[android] compose = true` in `kente.toml` when a native view uses ComposeView. The generated bindings are written as `KenteNatives.kt` in the generated application sources.
