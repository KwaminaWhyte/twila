# Android host

- `jni/`: the Rust side (`kente-android`), a `cdylib` with the runtime, layout and (in dev builds) the compiler.
- `kente/`: the Kotlin library: `KenteActivity`, `ViewRenderer`, `KenteBox`, `TextMeasurer`.
- `devhost/`: the dev host app. It runs the VM on the phone and takes code from `kente dev --android`.

## Build the dev host

```
export ANDROID_NDK_HOME=$HOME/Library/Android/sdk/ndk/27.1.12297006
cargo ndk -t arm64-v8a -t armeabi-v7a -P 24 -o hosts/android/devhost/src/main/jniLibs build -p kente-android --release
cd hosts/android && ./gradlew :devhost:installDebug
```

Then `kente dev --android app.kn` with a phone or emulator connected: it runs `adb reverse tcp:7700 tcp:7700` and starts the dev host. Saves show on the device with state kept; `<app>.mocks.json` beside the app answers HTTP requests.

## How a frame works

One JNI call per event or frame (`KenteNative.tap`, `tick`, ...): Rust runs the handler, re-renders, lays out with taffy and returns the mount ops, `Frame`s included, in a direct `ByteBuffer`. Rust calls `TextMeasurer.measure` (`StaticLayout`) only for text it hasn't measured before.

## Games, device APIs and native code

The current dev host includes the wgpu canvas and the built-in sound, haptics, sharing, camera and local-notification bridge. Rebuild the host after updating native sources. Native dev sessions transfer top-level files from `assets/` beside the app; nested folders and whitespace in filenames are not in the dev transfer list.

Release builders detect game declarations, enable the renderer and package non-hidden assets recursively. App-specific native code lives beside the `.kn` file in `native/ios/*.swift` or `native/android/*.kt`. The builder generates protocols/interfaces and registration, then compiles that implementation into the app. The standard dev host cannot hot-load those Swift or Kotlin sources and falls back to native mocks or empty results for custom calls.

See the [games guide](../../site/docs/docs/games.md), [native module guide](../../site/docs/docs/native-modules.md) and [device APIs](../../site/docs/docs/device-apis.md) for source layout and platform differences. The [view interaction guide](../../site/docs/docs/platform-interactions.md) covers search, refresh and row actions.
