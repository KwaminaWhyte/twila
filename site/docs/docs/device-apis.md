---
title: "Device APIs"
description: "Sound, haptics, sharing, photos and local notifications."
lastUpdated: 1796342400000
prev: {"text": "Native modules", "link": "/docs/native-modules"}
next: {"text": "Editor support", "link": "/docs/editor"}
---

# Device APIs

Built-in native modules provide sound, haptics, sharing, camera capture and local notifications. Android and iOS hosts implement these through the platform APIs. Headless runs and browser previews log the calls and use mocks or empty results instead of accessing a phone.

These APIs are available through the built-in names `Sound`, `Haptics`, `Share`, `Camera` and `Notifications`. You do not need to write custom Swift or Kotlin implementations for them.

## Play an effect

The standard library declares:

<<< @/snippets/sound-api.kn

Use the `Sound.play` call shown in [Dodge](%GITHUB%/blob/main/examples/dodge.kn), with an optional named `volume`. The default volume is 1.0. Place sound files in `assets/` beside the app's `.kn` file; native builders package that directory, and dev hosts receive updated assets.

On iOS, playback uses AVAudioPlayer with an ambient session that mixes with other audio and follows the silent switch. Android uses SoundPool, caching loaded effects and playing after loading finishes. This API is for effects; it is not a synthesis or music-sequencing interface.

A missing or unreadable sound file currently produces no sound rather than a typed error result. Check the packaged path and try the actual native host when diagnosing silence.

## Use touch feedback

`Haptics.impact` accepts `.light`, `.medium` or `.heavy`, defaulting to `.medium`. `Haptics.notify` accepts `.success`, `.warning` or `.error`. `Haptics.selection` gives feedback for a changing selection.

Feedback is platform-dependent and may be unavailable or disabled on the device. Keep visible success or error information alongside haptics instead of relying on vibration alone.

## Share and take a photo

`Share.text` is asynchronous and accepts text plus an optional URL. On iOS its boolean reflects whether the activity completed. Android currently returns true after opening its chooser because it does not report whether the user actually shared. Do not treat that Android result as delivery confirmation.

`Camera.takePhoto` is asynchronous and returns `String?`: the saved photo path or `none` when cancelled, unavailable or denied. Handle that optional before using the image path. The native builders include the camera host setup, including the iOS usage description and Android file provider.

Taking a photo does not upload it or grant access to arbitrary files. Use the returned path for the app's image flow and decide separately how to persist or send it.

## Schedule local notifications

`Notifications.ask` requests notification authorization and returns whether it is allowed. Ask before scheduling when the app needs to explain why a notification matters. Platform and device settings still govern presentation.

`Notifications.schedule` takes a title, body and `Duration` after which to deliver. It returns an ID for `cancel`; `cancelAll` removes pending notifications. These are local scheduled notifications, not a remote push service. The current hosts use at least a one-second delay; Android uses an inexact system alarm, so delivery timing is not an exact timer guarantee.

## Reference and testing

The current declarations are copied from the standard library below. They describe return types and defaults; they are API reference fragments rather than a standalone program.

<<< @/snippets/device-api.kn

Use native mocks in tests to cover permission denial, cancellation and successful replies without opening phone dialogs. The [native module guide](/docs/native-modules#mock-custom-calls) explains their JSON format. Built-in mock names use lowercase modules, such as `camera.takePhoto` and `share.text`.

A headless test confirms the app handles the chosen result. Verify actual permission prompts, system sheets, sound and notification behavior on Android and iOS before shipping.
