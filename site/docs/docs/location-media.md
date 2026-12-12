---
title: "Location, photos, scanning and audio"
description: "Where the phone is, the photo and document pickers, filming, QR and barcode scanning, and longer sound with recording."
lastUpdated: 1796688000000
prev: {"text":"Permissions and hand-offs","link":"/docs/permissions"}
next: {"text":"Watching places","link":"/docs/geofencing"}
---

# Location, photos, scanning and audio

`Location`, `Photos`, `files.pick`, `Camera`, `Scanner` and `Audio` are built-in modules: call them from a handler, with no native code of your own (ADR-032). The phone answers each call. Tests, `twila drive` and the web preview stand in for the phone, so a test of "nearest branch", "scan to pay" or "attach a receipt" never waits on a GPS fix, a camera or a picker.

| Call | Gives |
| --- | --- |
| `await Location.current(precise:, timeout:)` | Where the phone is, as a `Location`, or `none` |
| `on location(here)` | Where the phone is, again each time it moves |
| `await Photos.pick(.images, limit: 3)` | The paths of the photos picked; empty when cancelled |
| `await files.pick(types: [.pdf])` | The paths of the documents picked; empty when cancelled |
| `await Camera.takePhoto()`, `await Camera.recordVideo()` | One photo's or video's path, or `none` |
| `await Scanner.scan(kinds: [.qr])` | The code's text, or `none` when the person closes the scanner |
| `Link.parse(text)` | A link's `path` and `query`, as `on open(link)` gives them |
| `Audio.play(source)` and the rest | Longer sound with the phone's player, and recording |

Location, the camera and the microphone need a reason in [twila.toml](/docs/app-configuration#permissions). The photo and document pickers don't.

## Where the phone is

`await Location.current()` asks for `.location` the first time and gives a `Location`. It gives `none` when the person says no, or when the phone can't tell within `timeout:` seconds (15 unless you say). `precise: false` is quicker and kinder to the battery, within a few hundred metres.

| Member | Gives |
| --- | --- |
| `latitude`, `longitude` | Degrees; north and east are positive |
| `accuracy` | How far off the reading may be, in metres; 0 for a place the app made |
| `distance(to:)` | How far it is to another `Location`, in metres, over the Earth's surface |

`await Location.name(of: here)` says what's there, in the person's language: a `PlaceName` with `name` (a shop, building or street, if the phone knows one), `area` ("Osu"), `city`, `region`, `country` and `countryCode` ("GH"). Only `country` and `countryCode` are always there. It needs no permission, because the app says where, and is `none` at sea or offline. In a test, `setPlace(city: "Accra", country: "Ghana", countryCode: "GH")` is the answer everywhere.

A screen, or the `app`, with `on location(here)` hears where the phone is, then again each time it moves 10 m or so, while it shows. It never asks by itself: updates start once `Location.current()` or `Permissions.ask(.location)` has been allowed. So ask where the person can see why, from a button. A screen that appears hears the last place at once.

This program shows how far a shop is, and keeps the distance up to date as the person walks. Its tests move the phone:

<<< @/snippets/standalone/nearby.twl

`.location` is only for while the app is in use. To be told when the person walks into a place, even with the app closed, or to keep hearing `on location` with the app behind, see [Watching places](/docs/geofencing).

### Ridge Bank's nearest branch

Ridge Bank's Branches screen shows its branches on a [map](/docs/views#maps). While it shows, `on location` keeps "nearest" following the person:

<<< @/snippets/bank-branches-location.twl

Only the "Find the nearest branch" button asks. Each branch's distance comes from `distance(to:)`:

<<< @/snippets/bank-find-nearest.twl

<<< @/snippets/bank-nearest-distance.twl

The test puts the phone near Osu, then walks it to Makola market; the screen follows without asking again:

<<< @/snippets/bank-nearest-test.twl

## Photos, files and the camera

| Call | Shows |
| --- | --- |
| `Photos.pick(.images, limit: 3)` | The phone's photo picker: `.images` (the default), `.videos` or `.any`. A list of paths |
| `files.pick(types: [.pdf, .image], limit: 1)` | The phone's document picker (Files on iOS, the system picker on Android). `FileKind` is `.any` (the default), `.pdf`, `.image`, `.video`, `.audio` or `.text` (plain text, CSV and JSON). A list of paths; needs `use files` |
| `Camera.takePhoto()` | The camera. One photo's path, or `none` |
| `Camera.recordVideo()` | The camera, filming. One video's path, or `none` |
| `CameraView()` | The camera, in your own screen; see [A camera in your own screen](/docs/device-apis#a-camera-in-your-own-screen) |

What the person picks, takes or films is copied into the app's folder and keeps its name. The paths are full paths, so they work with `Image`, `Video`, `Audio.play`, `files.read` and `http.upload`. The photo pickers are the system's own (PHPicker on iOS, the photo picker on Android): they show the app only what the person picks, so they need no permission. HEIC photos and HEVC videos come as JPEG and H.264. `await files.delete(path)` takes one away again. The camera needs a `camera` reason; filming needs a `microphone` reason too.

<<< @/snippets/standalone/attach.twl

### Ridge Bank's receipt photo

After a transfer, Ridge Bank's receipt can carry a photo of the paper receipt, taken or chosen:

<<< @/snippets/bank-receipt-photo.twl

`attach` sends it with `http.upload` and keeps it with the payment on the phone, even when the upload fails. The test picks a photo that can't be sent:

<<< @/snippets/bank-receipt-pick-test.twl

## Scan a code

`await Scanner.scan(kinds: [.qr])` shows the camera full screen, with a close button, until it reads a code of one of `kinds`. It gives the code's text, or `none` when the person closes it or doesn't allow the camera.

| `CodeKind` | |
| --- | --- |
| Two-dimensional | `.qr` (the default), `.pdf417`, `.aztec`, `.dataMatrix` |
| Barcodes | `.ean13`, `.ean8`, `.upcE`, `.code128`, `.code39` |

`Link.parse(text)` splits a link into its parts, as [`on open(link)`](/docs/links) gives them: `ridge://pay?to=0244123456` has `path` `"pay"` and `query["to"]` `"0244123456"`.

<<< @/snippets/standalone/tickets.twl

iOS reads codes with AVFoundation, on every iPhone. Android uses ZXing, which `twila build android` adds only to apps that call `Scanner.scan`. ZXing reads damaged or steeply angled codes less well than Google's ML Kit would, but needs no Play services.

### Ridge Bank's scan to pay

A shop's QR code fills in its mobile money number and network. The name the person sees still comes from the network's lookup, as when the number is typed:

<<< @/snippets/bank-scan-qr.twl

<<< @/snippets/bank-scan-test.twl

## Longer sound and recording

`Sound.play` is for [short effects](/docs/device-apis#sound). `Audio` plays longer sound, such as a voice note or a podcast, with the phone's player (AVPlayer on iOS, MediaPlayer on Android). It plays with the silent switch on, as voice notes do.

| Call | Does |
| --- | --- |
| `Audio.play(source)` | Plays a file from the app's assets, a full path or a web address. One plays at a time: a new one takes the place of the one playing, and it keeps on as screens change |
| `Audio.pause()`, `Audio.resume()`, `Audio.stop()` | Pauses, goes on from where it paused, stops |
| `Audio.seek(to: 30)` | Jumps to that many seconds from the start |
| `Audio.position()`, `Audio.duration()` | How far it has played, and how long it is, in seconds; 0 when nothing plays |
| `await Audio.record()` | Records from the microphone, asking the first time; `true` when it started |
| `await Audio.stopRecording()` | Stops recording: the recording's path (AAC in an `.m4a`), or `none` |

<<< @/snippets/standalone/voice.twl

Recording needs a `microphone` reason in twila.toml.

## Test it

Tests stand in for the phone, on a phone too (`twila test --ios`, `--android`):

| Call | From then on |
| --- | --- |
| `setLocation(Location(latitude: 5.556, longitude: -0.182))` | The phone is there: `Location.current()` gives it, and each `on location` showing hears it. Call it again to move the phone. Until a test calls it, the phone can't tell where it is |
| `willPick(["/tmp/invoice.jpg"])` | The next photo picker, document picker, camera or recorder gives these paths; `[]` cancels. Without it, each gives a small sample file (`photo-1.png`, `document-2.pdf`) |
| `willScan("ridge://pay?to=0244123456")` | The scanner reads this code. Without it, the scanner is closed unread |

`handedOff()` adds a line for each:

| Line | From |
| --- | --- |
| `asked for location`, `asked for camera`, `asked for microphone` | The first ask |
| `took a photo`, `recorded a video`, `closed the camera` | `Camera.takePhoto`, `Camera.recordVideo` |
| `picked 2 images`, `picked 1 file`, `closed the picker` | `Photos.pick`, `files.pick` |
| `scanned ridge://pay?...`, `closed the scanner` | `Scanner.scan` |
| `playing x.m4a`, `paused audio`, `stopped audio` | `Audio.play`, `pause`, `stop` |
| `recording audio`, `recorded audio` | `Audio.record`, `stopRecording` |

`setPermission(.location, to: .denied)` makes `Location.current()` give `none`, as when the person says no.

## Drive it

```sh
twila drive location 5.556 -0.182
twila drive pick a.jpg b.jpg
twila drive scan "ridge://pay?to=0244123456"
twila drive handedOff
```

`location <lat> <lng> [metres]` puts the phone there, with that accuracy. `pick` sets what the camera and pickers give from now on; `pick` with no files cancels. `scan` sets the code the scanner reads; `scan` with no code closes it. See [Driving an app](/docs/drive).

On a phone, move the simulator or emulator instead: `xcrun simctl location booted set 5.556,-0.182` on iOS, `adb emu geo fix -0.182 5.556` on Android (longitude first).

## In the web preview

`twila dev --web` follows the computer's location, opens a file chooser for the camera and the pickers, and asks for the text of the code a scan reads. It serves the chosen files back, so `Image` and `Video` show them.

## What tests don't prove

A test shows the app asked, picked or scanned, not what the phone did. Check the real prompts, the pickers, the scanner in poor light and a recording on both phones before you ship.

**Next:** be told when the person walks into a place with [Watching places](/docs/geofencing).
