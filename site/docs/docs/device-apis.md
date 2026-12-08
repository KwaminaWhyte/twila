---
title: "Device APIs"
description: "Sound, haptics, sharing, the camera and notifications."
lastUpdated: 1796601600000
prev: {"text":"Native modules","link":"/docs/native-modules"}
next: {"text":"Permissions and hand-offs","link":"/docs/permissions"}
---

# Device APIs

`Sound`, `Haptics`, `Share`, `Camera` and `Notifications` are built in: call them from any handler, with no import and no native code of your own. Permissions, the clipboard, links, calls, texts and the store's rating prompt are in [Permissions and hand-offs](/docs/permissions); Face ID and fingerprints in [Secure storage and biometrics](/docs/secure-storage#unlock-with-face-id-or-a-fingerprint).

<<< @/snippets/standalone/device.kn

On Android and iOS, the phone answers each call. Headless runs, tests and the web preview log the call and answer it from mocks, or with an empty value: in the test, the camera gives `none`, as if the person cancelled.

## Sound

<<< @/snippets/sound-api.kn

Put sound files in `assets/` beside the app. iOS plays them with AVAudioPlayer in an ambient session, which mixes with other audio and follows the silent switch. Android uses SoundPool, which loads each effect once and plays it when ready. This is for short effects, not music.

A missing or unreadable file plays nothing, with no error. If it's silent, check the file is in the built app and try it on the phone.

## Haptics

| Call | For |
| --- | --- |
| `Haptics.impact(.light)`, `.medium` (default), `.heavy` | A press, or something snapping into place |
| `Haptics.notify(.success)`, `.warning`, `.error` | How something turned out |
| `Haptics.selection()` | A choice moving, such as a picker's value |

The person may have haptics turned off, so always show the result on screen too.

## Share

`Share.text` opens the share sheet with your text and an optional link. On iOS the result is `true` when the person shared. Android gives `true` once its chooser opens, because it can't tell whether they shared, so don't treat `true` as delivered.

## Camera

`Camera.takePhoto()` gives the saved photo's path, ready for `Image`, or `none` if the person cancelled or didn't allow the camera. Handle the `none`. Release builds add the iOS usage text and the Android file provider the camera needs. The photo stays on the phone until you send or save it yourself.

## Notifications

| Call | Does |
| --- | --- |
| `await Notifications.ask()` | Asks once to show notifications; later calls give the answer. The same as `Permissions.ask(.notifications)` |
| `Notifications.schedule(title:, body:, after:)` | Schedules a local notification after a `Duration`; gives an ID |
| `Notifications.cancel(id)` | Cancels one |
| `Notifications.cancelAll()` | Cancels all pending ones |

These are local notifications, not push. The delay is at least one second. Android uses an inexact alarm, so the time is approximate. Ask at a moment when the person can see why notifications help.

## The window

`device.window()`, after `use device`, gives the app's width and height in points, and whether it's `wide` or `landscape`. Views that read it show again when the phone turns. See [Fit the screen](/docs/views#fit-the-screen-tablets-and-turned-phones).

## Every declaration

<<< @/snippets/device-api.kn

## Test them

Mock device calls like [native calls](/docs/native-modules#mock-native-calls), with lowercase module names: `{"native": "camera.takePhoto", "result": null}` for a cancelled photo, or `share.text`. That covers a cancel without opening a dialog. Tests stand in for the phone's permissions: set one with `setPermission`, as in [Permissions and hand-offs](/docs/permissions#test-it). Check real permission prompts, share sheets, sounds and notifications on the phones before you ship.

**Next:** look up every view and argument in [Built-in views](/docs/built-in-views).
