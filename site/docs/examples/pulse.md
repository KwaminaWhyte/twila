---
title: "Example: Pulse"
description: A heart rate strap over Bluetooth Low Energy, with no Swift or Kotlin. Scan for devices, connect, read the battery and hear the pulse, tested without hardware.
---

# Pulse

Pulse finds Bluetooth devices nearby, connects to a heart rate strap and shows its pulse as it beats, with the strap's battery level. It's a few dozen lines of Twila, with no Swift or Kotlin. Its tests fake the strap, so they need no hardware.

**Level:** next. **Files:** [`examples/pulse/app/app.twl`](%GITHUB%/blob/main/examples/pulse/app/app.twl) and [`examples/pulse/twila.toml`](%GITHUB%/blob/main/examples/pulse/twila.toml)

## What you'll learn

- `Bluetooth.scan`, `connect`, `read`, `subscribe` and `disconnect`.
- `on found(device)` for each device a scan finds, and `on reading(r)` for each value a device sends.
- Bytes as a `List<Int>`, and how to read a number from them.
- `BluetoothError` turned into messages the user can act on.
- A project folder with a permission reason in `twila.toml`.
- Tests that fake devices nearby with `willFind`, `setCharacteristic`, `setBluetooth` and `loseDevice`.

## Run it

Pulse is a [project folder](/docs/glossary#project-folder): the code is in `app/app.twl`, beside `twila.toml`. From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila check examples/pulse
twila test examples/pulse
```

```text
✓ checked 1 file: no errors
examples/pulse/app/app.twl
  ✓ a strap nearby shows, connects and sends its heart rate (0 ms)
  ✓ Bluetooth off says so (0 ms)
  ✓ a strap that goes out of range doesn't connect (0 ms)
  ✓ no permission, no scan (0 ms)
✓ 4 passed
```

The browser preview has no Bluetooth: Scan says "This phone has no Bluetooth Low Energy" there. The iOS simulator has none either. To find a real strap, run it on a phone with `twila dev --android examples/pulse` or `twila dev --ios examples/pulse` ([Dev mode](/docs/dev-mode)).

## Walk through the code

### Names for the strap's parts

<<< @/snippets/examples/pulse/app.twl

A Bluetooth device offers services, and each service has characteristics: values you can read, write or hear. The standard ones have short names. `180D` is the heart rate service and `2A37` its measurement; `180F` is the battery service and `2A19` its level. Giving them names at the top keeps the rest readable. The app starts on `Nearby`.

### Errors in words

<<< @/snippets/examples/pulse/said.twl

Every Bluetooth call that waits can fail with a `BluetoothError`. Each case needs something different from the user, such as turning Bluetooth on, allowing it or moving closer, so `said` gives each case its own sentence. Leave one out and `twila check` points at the `match`. See [Match](/docs/match).

### Reading the heart rate

<<< @/snippets/examples/pulse/beats.twl

A heart rate measurement arrives as bytes. The first byte holds flags; when its lowest bit is 0, the rate is the next byte, and when it's 1, the rate takes two bytes, low first. `beatsOf` returns `none` when there aren't enough bytes, so a short message can't crash the app. See [Optionals](/docs/optionals).

### The scan screen

<<< @/snippets/examples/pulse/nearby-state.twl

`devices` holds what the scan found, and `shown` sorts them strongest signal first. `on found(device)` runs once for each device found; taking out any earlier copy before adding it keeps one row per device, with its newest name and signal.

<<< @/snippets/examples/pulse/nearby-view.twl

A `Banner` shows the last problem. The button is Scan or Stop, and a `Spinner` shows while a scan has found nothing yet.

<<< @/snippets/examples/pulse/nearby-scan.twl

`await Bluetooth.scan()` asks for the `.bluetooth` permission the first time, then starts looking. If it fails, the `catch` turns the error into words and stops there. `stopScan()` ends it.

### A row per device

<<< @/snippets/examples/pulse/row.twl

Each row shows the device's name, or "Unnamed device" when it advertises none, its id and its signal strength in dBm (-40 is close, -90 far). Tapping a row opens `Strap` for that device. See [Your own views: components](/docs/views#your-own-views-components).

### Connect and listen

<<< @/snippets/examples/pulse/strap.twl

When the screen shows, it connects, then reads the battery level: one byte, 0 to 100. A strap without a battery service gives `[]`, and `level.first` is `none`. Then it subscribes to the heart rate, and each new measurement runs `on reading(r)`. The handler checks it's from this device and this characteristic, then works out the rate. Leaving the screen disconnects.

<<< @/snippets/examples/pulse/strap-view.twl

`bpm` and `battery` are optionals, so `if let` shows a value only once there is one.

### The permission reason

<<< @/snippets/examples/pulse/permissions.toml

The phone shows this sentence when the app first scans. `twila build` puts it in the app, with the Bluetooth permissions each platform needs. See [Permissions and hand-offs](/docs/permissions).

### The tests

<<< @/snippets/examples/pulse/tests.twl

- `willFind` puts devices nearby, with a name, services and signal strength. The scan finds them when the test taps Scan.
- `setCharacteristic` gives a device a value. The battery is set before connecting, so `read` gets it; the heart rate is set after subscribing, so `on reading` hears it at once.
- `handedOff()` lists what the app asked the phone to do: the permission, the scan and the connection.
- `setBluetooth(enabled: false)`, `loseDevice` and `setPermission(.bluetooth, to: .denied)` check that each failure shows the right words.

See [Tests](/docs/tests) and [Bluetooth](/docs/device-apis#bluetooth).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `Bluetooth.scan`, `stopScan` | The Scan and Stop buttons | [Device APIs](/docs/device-apis#bluetooth) |
| `on found(device)` | Each device the scan finds | [Device APIs](/docs/device-apis#bluetooth) |
| `connect`, `read`, `subscribe`, `disconnect` | `Strap` | [Device APIs](/docs/device-apis#bluetooth) |
| `on reading(r)` | Each heart rate measurement | [Device APIs](/docs/device-apis#bluetooth) |
| `match` on an enum | `said` | [Match](/docs/match) |
| Optionals and `if let` | `beatsOf`, `bpm`, `battery` | [Optionals](/docs/optionals) |
| `derived` | Devices sorted by signal | [State and stored state](/docs/state) |
| `[permissions]` in `twila.toml` | Why the app needs Bluetooth | [Permissions and hand-offs](/docs/permissions) |
| `willFind`, `setCharacteristic`, `setBluetooth`, `loseDevice` | Tests with no hardware | [Tests](/docs/tests) |

## Things to try

1. **Only straps.** Change the scan to `Bluetooth.scan(services: [heartRate])`. Run the tests: the first one fails at `expect(pulse.sees("Front door"))`, because the lock doesn't advertise the heart rate service any more.
2. **Leave out a case.** Delete the `.failed` line in `said` and run `twila check`. It's E0209, and the fix adds the missing case.
3. **Write to the strap.** Add a button to `Strap` that sends `[1]` to the heart rate control point, `2A39`, which resets the strap's energy count:

   ```twl
   Button("Reset") {
     await Bluetooth.write(device.id, service: heartRate, characteristic: "2A39", bytes: [1]) catch e {
       status = said(e)
     }
   }
   ```

   Add `pulse.tap("Reset")` to the end of the first test. Its last line now fails: `handedOff()` has a fourth entry, `wrote 01 to 2A39 on Polar H10`. Add it to the list.

## Full source

<<< @/snippets/examples/full/pulse/app.twl

<<< @/snippets/examples/full/pulse/twila.toml
