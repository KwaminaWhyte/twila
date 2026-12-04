# iOS host

The Kente runtime on iOS: UIKit views placed where Rust's layout says,
through a plain C ABI (docs/03 §3).

| Path | What |
|---|---|
| `ffi/` | `kente-ios`: the C ABI over `kente-host` (static library), and `include/kente.h` |
| `Sources/Kente/` | `KenteViewController`, `UIKitRenderer`, `KenteList` (`UICollectionView`, rows filled synchronously), TextKit measurement, `URLSession` requests |
| `devhost/` | The dev host app: runs code from `kente dev --ios`, reloads on save, answers `kente drive` |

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

## Not yet

- A real iPhone (signing), the `.xcframework`, a generated Xcode project and `kente build ios`
- Release builds (`kente_start_embedded` is in the ABI; nothing generates the app yet)
- The chat benchmark on iOS
