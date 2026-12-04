# iOS host

The Kente runtime on iOS: UIKit views placed where Rust's layout says,
through a plain C ABI (docs/03 §3).

| Path | What |
|---|---|
| `ffi/` | `kente-ios`: the C ABI over `kente-host` (static library), and `include/kente.h` |
| `Sources/Kente/` | `KenteViewController`, `UIKitRenderer`, `KenteList` (`UICollectionView`, rows filled synchronously), TextKit measurement, `URLSession` requests |
| `devhost/` | The dev host app: runs code from `kente dev --ios`, reloads on save, answers `kente drive`. `KenteDev.xcodeproj` builds it for a phone; its build phase builds the Rust library |

## Dev mode in the simulator

```
rustup target add aarch64-apple-ios-sim
xcrun simctl boot "iPhone 17" && open -a Simulator
hosts/ios/devhost/build.sh            # builds and installs the dev host
kente dev --ios examples/todos.kn     # edits show on save, state kept
kente drive tap "Add"                 # drives the app in the simulator
```

The simulator shares the Mac's network, so `--api https://api.example.com=http://localhost:8788`
needs no port forwarding.

## Dev mode on an iPhone

```
KENTE_TEAM=<team ID> hosts/ios/devhost/build.sh --device   # signs, registers and installs
kente dev --ios examples/todos.kn                          # a connected iPhone wins over the simulator
```

The first time, on the phone:
- Trust the developer profile: Settings > General > VPN & Device Management.
- Allow Kente Dev on the local network when it asks.

The phone reaches `kente dev` over Wi-Fi, so it must be on the Mac's network. Then the dev
server listens on the network, not only on localhost. `--api` targets on `localhost` are
rewritten to the Mac's address. `--simulator` uses the simulator even with a phone connected.

## UI tests on the phone

```
kente test --ios examples/               # the connected iPhone (or the simulator if none)
kente test --ios --simulator examples/   # the simulator
```

The `test` blocks run on the Mac, as in `kente test`, and drive the dev host on the phone.
Each `launch(...)` starts the app over there with empty storage, at the screen it names.
`kente test --android` does the same on an Android phone.

## Release builds

```
kente build ios examples/todos.kn --team <team ID>   # build/ios/todos/ipa/Todos.ipa
kente build ios examples/todos.kn --simulator        # no signing; installs on the booted simulator
```

The command generates `build/ios/<app>/` with these parts:
- A Rust crate with the program built in.
- `KenteApp.xcframework`, for devices and the simulator.
- `App.xcodeproj`, using `Sources/Kente` where it is.
- `App/App.swift`.

It then archives the app and exports a development-signed `.ipa`. `kente doctor` checks that
Xcode is installed and that a valid Apple Development certificate is in the keychain.

## Not yet

- `kente drive` can't switch tabs (on Android either): the selected tab lives in the native
  tab bar, and `sees` also finds text on tabs that aren't showing
- App icons and App Store export (TestFlight)
- Scrolling measurements for the chat benchmark (see `bench/results/2026-12-04-iphone-17.md`)
