---
title: "Device APIs"
description: "Sound, haptics, sharing text, files and pictures of views, the camera, notifications and Bluetooth; where to find location, pickers, scanning, audio, purchases, contacts and calendar."
lastUpdated: 1796947200000
prev: {"text":"Native modules","link":"/docs/native-modules"}
next: {"text":"Permissions and hand-offs","link":"/docs/permissions"}
---

# Device APIs

`Sound`, `Haptics`, `Share`, `Camera`, `Notifications` and `Bluetooth` are built in: call them from any handler, with no import and no native code of your own. Permissions, the clipboard, links, calls, texts and the store's rating prompt are in [Permissions and hand-offs](/docs/permissions); location, the photo and document pickers, filming, scanning and longer audio in [Location, photos, scanning and audio](/docs/location-media); Face ID and fingerprints in [Secure storage and biometrics](/docs/secure-storage#unlock-with-face-id-or-a-fingerprint); selling in the app, the contact picker and the calendar editor in [In-app purchases, contacts and calendar](/docs/purchases); card payments, Apple Pay, Google Pay and the in-app browser in [Card payments and the in-app browser](/docs/payments); installing an eSIM in [Travel eSIMs](/docs/esim); home screen widgets and Live Activities in [Widgets and Live Activities](/docs/widgets).

<<< @/snippets/standalone/device.twl

On Android and iOS, the phone answers each call. Headless runs, tests and the web preview log the call and answer it from mocks, or with an empty value. The camera is stood in for: it gives a small sample photo unless the test says what the person does, and `willPick([])` in this program's test closes it, so it gives `none`.

## Sound

<<< @/snippets/sound-api.twl

Put sound files in `assets/` in the app's [project folder](/docs/glossary#project-folder). For a voice note, a podcast or recording, use [`Audio`](/docs/location-media#longer-sound-and-recording). iOS plays them with AVAudioPlayer in an ambient session, which mixes with other audio and follows the silent switch. Android uses SoundPool, which loads each effect once and plays it when ready. This is for short effects, not music.

A missing or unreadable file plays nothing, with no error. If it's silent, check the file is in the built app and try it on the phone.

## Haptics

| Call | For |
| --- | --- |
| `Haptics.impact(.light)`, `.medium` (default), `.heavy` | A press, or something snapping into place |
| `Haptics.notify(.success)`, `.warning`, `.error` | How something turned out |
| `Haptics.selection()` | A choice moving, such as a picker's value |

The person may have haptics turned off, so always show the result on screen too.

## Share

<<< @/snippets/share-api.twl

`Share.text` opens the share sheet with your text and an optional link, `Share.file` with a file the app saved (a photo, a PDF, a CSV), and `Share.image` with a picture of a view (ADR-044). On iOS the result is `true` when the person shared. Android gives `true` once its chooser opens, because it can't tell whether they shared, so don't treat `true` as delivered. `false` means no sheet showed, or there was no such file.

`Share.image(text:) { view }` lays the view out off the screen, at most the screen's width (give it a `width:` to make it narrower), has the phone draw it into a PNG, and shares that with `text`. It never shows on the screen. Because the phone draws it, the picture is the real thing, in the app's fonts and theme, and differs a little between iOS and Android. It's drawn once the pictures inside it have loaded. Ridge Bank shares a receipt this way:

<<< @/snippets/examples/bank-send/share-receipt.twl

<<< @/snippets/examples/bank-send/receipt-card.twl

In tests nothing opens, on a phone too. `handedOff()` has `shared text: Paid https://ridge.example/r/1` for `Share.text("Paid", url: "https://ridge.example/r/1")` (the text, then the link), `shared statement.csv` for a file, and `shared a picture: ` with the picture's words for a view, so a test can check what it shows:

<<< @/snippets/examples/bank-send/test-share.twl

[`help.twl`](/docs/payments#show-a-page-over-the-app) shares a file it saved with `files.write`.

## Camera

`Camera.takePhoto()` gives the saved photo's path, ready for `Image`, or `none` if the person cancelled or didn't allow the camera. Handle the `none`. `Camera.recordVideo()` films, giving a path for `Video`; it needs a `microphone` reason as well as a `camera` one. To choose existing photos or documents, see [the pickers](/docs/location-media#photos-files-and-the-camera). Release builds add the iOS usage text and the Android file provider the camera needs. The photo stays on the phone until you send or save it yourself.

### A camera in your own screen

`Camera.takePhoto()` opens the phone's camera. `CameraView()` shows what the camera sees inside your own screen, and `await Camera.capture()` gives what it shows as a photo's path. The view takes the space left unless you give it a `height:`. It asks for `.camera` when it first shows, and is black until the camera is on; `front: true` is the camera facing the person.

This screen makes a sticker from what's in front of it:

<<< @/snippets/standalone/sticker.twl

- `Camera.capture()` is `none` before the camera is on. The photo is the size of the preview, so use `takePhoto()` when you want the phone's best picture.
- `Camera.available()` is `false` on the iOS simulator, which has no camera. Offer [`Photos.pick`](/docs/location-media#photos-files-and-the-camera) there.
- Name the reason in twila.toml: `[permissions] camera = "To make stickers"`.

## Pictures your app makes

Each call gives the path of a new PNG in the app's folder, or `none`:

| Call | Gives |
| --- | --- |
| `await Picture.of { Page(day: today) }` | The view, drawn as the phone draws it; see-through where nothing is |
| `await Picture.crop(path, x: 0.1, y: 0.2, width: 0.5, height: 0.5, radius: 0.5)` | A piece of a picture. Numbers are shares of the picture, from 0 to 1; `radius: 0.5` is a circle |
| `await Picture.cutout(path, border: 0.03)` | What the picture is of, without its background, with a white edge like a die-cut sticker |

Show one in an `Image`, send it with `http.upload`, or put it in a [widget](/docs/widgets#what-a-widget-can-show), which can't draw every view itself. `await files.delete(path)` takes away one you no longer show.

`cutout` runs on the phone. An iPhone finds people, animals and things against any background. Android needs a plain background: it takes away what matches the edges. When nothing stands out it gives `none`, not the photo as it was, so say so and let the person try again.

In tests `Camera.capture()` gives what `willPick([...])` says, else a sample file, and `Picture` calls give paths at once. The web preview uses the computer's camera; `Picture.of` is `none` there.

## Notifications

| Call | Does |
| --- | --- |
| `await Notifications.ask()` | Asks once to show notifications; later calls give the answer. The same as `Permissions.ask(.notifications)` |
| `Notifications.schedule(title:, body:, after:)` | Schedules a local notification after a `Duration`; gives an ID |
| `Notifications.schedule(title:, body:, after:, every: .day)` | The same, coming again at that time every `.hour`, `.day` or `.week` until cancelled |
| `Notifications.schedule(..., link: "shop://orders/7")` | Tapping it opens the app there, through its [`on open(link)`](/docs/links) |
| `Notifications.cancel(id)` | Cancels one |
| `Notifications.cancelAll()` | Cancels all pending ones |

These are local notifications, not push; for push, see [Push and background refresh](/docs/push). The delay is at least one second. Android may show one up to 10 minutes late, to save battery. Ask at a moment when the person can see why notifications help.

A repeating one keeps its clock time: one first shown at 8:00 in the evening comes at 8:00 each evening, across daylight saving changes, with the app closed and after the phone restarts. Keep `after` under one `every`; iOS shows the first one at the next matching time. The [Habits example](/examples/habits) sets a reminder for 8 each evening this way.

In tests, a repeating one reads `notified: Your habits (every day)` in `handedOff()`. `Notifications.cancel(id)` adds `cancelled notification: Your habits (every day)`, naming the one it cancelled, and `cancelAll()` adds `cancelled all notifications`.

## Bluetooth

`Bluetooth` talks to Bluetooth Low Energy devices nearby: heart rate straps, locks, scales and sensors, with no Swift or Kotlin (ADR-056).

<<< @/snippets/bluetooth-api.twl

`await Bluetooth.scan()` looks for devices; `services: ["180D"]` keeps only those that advertise one of them. Each device found runs `on found(device)` on the app or the screen showing, with its `id`, `name`, `rssi` and `services`: once each, and again if its name arrives later. The scan goes on until `Bluetooth.stopScan()`, or until nothing showing has `on found`, so a forgotten scan doesn't drain the battery. From [Pulse](/examples/pulse):

<<< @/snippets/bluetooth-found.twl

`connect` waits up to 10 seconds, then fails with `.notFound`. `read` gives a characteristic's value as bytes, a `List<Int>`, each 0 to 255. `write` waits for the device to confirm when the characteristic does that. After `subscribe`, each new value runs `on reading(r)`, with `r.device`, `r.service`, `r.characteristic` and `r.bytes`, until the device disconnects. `disconnect` drops the connection and its subscriptions. Pulse's strap screen connects, reads the battery and listens for the heart rate:

<<< @/snippets/bluetooth-strap.twl

UUIDs are text: the short form for the standard ones (`"180D"` heart rate, `"2A37"` its measurement), else the full one. Either way the runtime gives them back in one form, so `r.characteristic == "2A37"` holds on both phones. A device's `id` is an address on Android and a UUID on an iPhone, so a saved id only reconnects on the phone that found it.

Each call that waits can fail with a `BluetoothError`: `.off`, `.denied`, `.unsupported`, `.notFound`, `.disconnected` or `.failed`. `match` on it to tell the person what to do. The first scan or connect asks for `.bluetooth`; say why in twila.toml:

<<< @/snippets/examples/pulse/permissions.toml

The web preview has no Bluetooth: calls fail with `.unsupported`. Tests fake the devices:

<<< @/snippets/bluetooth-test.twl

`willFind` puts a device nearby, and `setCharacteristic` gives it a value: `read` returns it, and a subscription hears it at once. `setBluetooth(enabled: false)` turns the radio off and `loseDevice("hr-1")` takes a device out of range. `handedOff()` has `scanning for Bluetooth devices`, `connected to Polar H10`, `disconnected from Polar H10` and each write, as `wrote 01 to 2A39 on Polar H10`. [`twila drive`](/docs/drive) has the same commands for an app on a phone. The simulator has no Bluetooth: try it on a phone.

Left out for now: unsubscribing, an event when a device drops (the next call fails with `.disconnected`), background scanning and acting as a device yourself. An app that needs them can write an [`extern module`](/docs/native-modules).

## The window

`device.window()`, after `use device`, gives the app's width and height in points, and whether it's `wide` or `landscape`. Views that read it show again when the phone turns. See [Fit the screen](/docs/views#fit-the-screen-tablets-and-turned-phones).

## Every declaration

<<< @/snippets/device-api.twl

<<< @/snippets/notifications-api.twl

<<< @/snippets/picture-api.twl

## Test them

Mock device calls like [native calls](/docs/native-modules#mock-native-calls), with lowercase module names: `{"native": "share.text", "result": false}` for a closed share sheet. A mock wins over the stand-in, so `{"native": "camera.takePhoto", "result": null}` is a cancelled photo too; `willPick` is the shorter way, see [Test it](/docs/location-media#test-it). Tests stand in for the phone's permissions: set one with `setPermission`, as in [Permissions and hand-offs](/docs/permissions#test-it). Check real permission prompts, share sheets, sounds and notifications on the phones before you ship.

**Next:** look up every view and argument in [Built-in views](/docs/built-in-views).
