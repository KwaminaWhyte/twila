# iOS host

The Twila runtime on iOS: UIKit views placed where Rust's layout says,
through a plain C ABI (docs/03 §3).

| Path | What |
|---|---|
| `ffi/` | `twila-ios`: the C ABI over `twila-host` (static library), and `include/twila.h` |
| `Sources/Twila/` | `TwilaViewController`, `UIKitRenderer`, `TwilaList` (`UICollectionView`, rows filled synchronously), TextKit measurement, `URLSession` requests |
| `devhost/` | The dev host app: runs code from `twila dev --ios`, reloads on save, answers `twila drive`. `TwilaDev.xcodeproj` builds it for a phone; its build phase builds the Rust library |

## Dev mode in the simulator

```
rustup target add aarch64-apple-ios-sim
xcrun simctl boot "iPhone 17" && open -a Simulator
hosts/ios/devhost/build.sh            # builds and installs the dev host
twila dev --ios examples/todos.twl --simulator   # edits show on save, state kept
twila drive tree                              # reads the app in the simulator
```

The simulator shares the Mac's network, so `--api https://api.example.com=http://localhost:8788`
needs no port forwarding.

## A dev host that matches this `twila`

Each dev host is stamped with a hash of the sources it's built from: the runtime crates and this host's native code (`hosts/build_stamp.rs`). `twila` carries the same stamp, and when the host connects `twila dev` compares them. A host built from other sources (an older checkout, another branch, or one from before stamps) gets a warning that names the command to rebuild it; `twila drive` and `twila test` refuse to drive it, since its results can't be trusted. Rebuild after pulling or switching branches:

```
hosts/ios/devhost/build.sh                                 # the simulator
TWILA_TEAM=<team ID> hosts/ios/devhost/build.sh --device   # an iPhone
```

`twila test --ios` waits up to 3 minutes for the dev host to start and connect, saying so every 10 s. A driver command waits up to 60 s for a host that hasn't connected yet, and 10 s for one that was connected and went quiet.

## Applying ops

Each runtime call's ops are copied out of the runtime's buffer (`TwilaNative.Ops` is a `[UInt8]`), since the runtime reuses that buffer on its next call and applying ops can make one: laying out `Tabs` reports how much the bar covers (`tabCover`). Every call that applies ops goes through `TwilaViewController.run`: one made while ops are being applied waits until they're done, so updates reach the views in the order they were made. That covers the first frame, ticks, events and native replies alike.

## Dev mode on an iPhone

```
TWILA_TEAM=<team ID> hosts/ios/devhost/build.sh --device   # signs, registers and installs
twila dev --ios examples/todos.twl                          # a connected iPhone wins over the simulator
```

The first time, on the phone:
- Trust the developer profile: Settings > General > VPN & Device Management.
- Allow Twila Dev on the local network when it asks.

The phone reaches `twila dev` over Wi-Fi, so it must be on the Mac's network. Then the dev
server listens on the network, not only on localhost. `--api` targets on `localhost` are
rewritten to the Mac's address. `--simulator` uses the simulator even with a phone connected.

## UI tests on the phone

```
twila test --ios examples/               # the connected iPhone (or the simulator if none)
twila test --ios --simulator examples/   # the simulator
```

The `test` blocks run on the Mac, as in `twila test`, and drive the dev host on the phone.
Each `launch(...)` starts the app over there with empty storage, at the screen it names.
`twila test --android` does the same on an Android phone.

## Release builds

```
twila build ios examples/todos.twl --team <team ID>   # build/ios/todos/ipa/Todos.ipa
twila build ios examples/todos.twl --simulator        # no signing; installs on the booted simulator
```

The command generates `build/ios/<app>/` with these parts:
- A Rust crate with the program built in.
- `TwilaApp.xcframework`, for devices and the simulator.
- `App.xcodeproj`, using `Sources/Twila` where it is.
- `App/App.swift`.

It then archives the app and exports a development-signed `.ipa`.

`twila.toml` beside the app sets what the build calls it and shows on the home screen
(Android reads it too):

```toml
[app]
name = "Todos"
id = "com.example.todos"
version = "1.0.0"
icon = "icon.png"   # square PNG, 1024 x 1024; no transparency for the App Store
```

The generated build number uses the UTC time (`YYYYMMDDHHMM`), separately from
the configured version. Its precision is one minute; rebuilding within the
same minute can reuse the number.

### TestFlight

```
twila build ios app.twl --team <team ID> --store    # an App Store .ipa
twila build ios app.twl --team <team ID> --upload   # and send it to App Store Connect
```

These need a paid Developer Program team, an app created in App Store Connect with the same
bundle id, and either an Apple account in that team signed in to Xcode or an API key:
`TWILA_ASC_KEY_ID` and `TWILA_ASC_ISSUER_ID` (the `.p8` file is read from
`~/.appstoreconnect/private_keys/`, or `TWILA_ASC_KEY_PATH`). `twila doctor` checks that
Xcode is installed and that a valid Apple Development certificate is in the keychain.

## Not yet

- A TestFlight upload has been built and signed up to the App Store export, but not sent:
  the team's Account Holder must first accept Apple's latest Program License Agreement

## Games, device APIs and native code

The current dev host includes the wgpu canvas and the built-in sound, haptics, sharing, camera and local-notification bridge. Rebuild the host after updating native sources. Native dev sessions transfer top-level files from `assets/` beside the app; nested folders and whitespace in filenames are not in the dev transfer list.

Release builders detect game declarations, enable the renderer and package non-hidden assets recursively. App-specific native code lives beside the `.twl` file in `native/ios/*.swift` or `native/android/*.kt`. The builder generates protocols/interfaces and registration, then compiles that implementation into the app. The standard dev host cannot hot-load those Swift or Kotlin sources and falls back to native mocks or empty results for custom calls.

See the [games guide](../../site/docs/docs/games.md), [native module guide](../../site/docs/docs/native-modules.md) and [device APIs](../../site/docs/docs/device-apis.md) for source layout and platform differences. The [view interaction guide](../../site/docs/docs/platform-interactions.md) covers search, refresh and row actions.

## Labelled tabs and icons

`Tab(title, icon:)` gives each destination an explicit label and optional SF Symbol name. Rebuild the dev host after pulling renderer changes; reloading only the `.twl` file does not replace its native view implementation. See [Tabs and icons](../../site/docs/docs/tabs-icons.md) and the [Bank example](../../examples/bank/README.md).

The current host uses UITabBarController. On iOS 26 its Liquid Glass bar floats above the home indicator; tab content extends underneath it with host-managed scroll insets, and toolbar shading follows scrolled content.
