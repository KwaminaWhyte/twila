---
title: "Permissions and hand-offs"
description: "Ask for the camera, notifications and more; copy, open links, call, text and ask for a rating."
lastUpdated: 1796688000000
prev: {"text":"Device APIs","link":"/docs/device-apis"}
next: {"text":"Location, photos, scanning and audio","link":"/docs/location-media"}
---

# Permissions and hand-offs

To ask for a permission or hand something to the phone, call a built-in module. Permissions need a reason in `twila.toml`, and a test can read each request and hand-off as a line of text. None of this needs an import or native code of your own.

## Permissions

A `Permission` is `.camera`, `.photos`, `.notifications`, `.microphone`, `.location`, `.locationAlways`, `.contacts`, `.calendar` or `.bluetooth`. `.locationAlways` is location with the app behind or closed too, which [watching places](/docs/geofencing#location-all-the-time) needs; asking for it asks for `.location` first.

| Call | Does |
| --- | --- |
| `await Permissions.status(.camera)` | Where it stands, without asking: a `PermissionStatus` |
| `await Permissions.ask(.camera)` | The phone's prompt the first time, the answer given after that; `true` when it's allowed |
| `Permissions.openSettings()` | Opens the app's page in the phone's Settings |

`PermissionStatus` is `.granted`, `.denied`, `.notAsked` (the app hasn't asked yet) or `.restricted` (the user can't allow it, as with parental controls). `Notifications.ask()` is the same as `Permissions.ask(.notifications)`. Location asks for access while the app is in use. `Location.current()`, the camera, the scanner and `Audio.record()` ask by themselves the first time; see [Location, photos, scanning and audio](/docs/location-media).

After a no, only Settings can change the answer, so the usual pattern is to ask, then offer Settings if the answer is no. Ridge Bank's Profile tab warns when payment alerts are on but the phone blocks notifications:

<<< @/snippets/bank-alerts-banner.twl

Its Turn on button asks, then opens Settings after a no:

<<< @/snippets/bank-allow-alerts.twl

## Check again when the person comes back

`on resume` runs when the app comes back to the front, and `on background` when it goes behind. They run on the `app` and on the screen showing, on iOS and Android. Ridge Bank checks notifications at launch and again when the app comes back, for example from Settings:

<<< @/snippets/bank-check-alerts.twl

<<< @/snippets/bank-check-alerts-fn.twl

## Say why in twila.toml

The phone shows your reason in its prompt. Add one per permission the app asks for:

```toml
[permissions]
camera = "To scan a merchant's QR code to pay"
contacts = "To pick who to send money to"
```

The iOS build writes the reasons into Info.plist, and the Android build adds the matching `<uses-permission>` entries. iOS leaves out the code for photos, contacts and location an app doesn't name, as the App Store wants. Asking for a permission that isn't named counts as a no. It doesn't crash, and the log says what to add. See [App configuration](/docs/app-configuration#permissions).

`Calendar.events` reads the phone's calendars, so it needs `.calendar` and a `calendar` reason; see [Read the calendar](/docs/purchases#read-the-calendar).

The contact picker and the calendar editor need no permission and no reason here: the system shows them, and the app sees only what the user picks or saves. The iOS build writes their Info.plist reasons itself (`NSContactsUsageDescription`, `NSCalendarsWriteOnlyAccessUsageDescription`), as App Store checks look for one. See [In-app purchases, contacts and calendar](/docs/purchases#what-the-builds-add).

## Hand off to the phone

| Call | Does |
| --- | --- |
| `Clipboard.copy(text)` | Puts text on the clipboard |
| `await Clipboard.text()` | What's on the clipboard, or `none`; the phone may say the app pasted |
| `Link.open(url)` | Opens a web page, or another app by its link: `https://wa.me/233500000000`, `mailto:`, `tel:` |
| `Phone.call(number)` | Opens the phone app with the number in; the user taps to call |
| `Phone.text(to:, body:)` | Opens a new text message with the body written in; the user sends it |
| `Store.askForReview()` | Shows the App Store's or Google Play's rating prompt, without leaving the app |

`Link.open` does what a [`Link`](/docs/views) view does when tapped. Nothing is called or sent by itself: the user always taps. The web preview copies, and opens links, calls and texts in the browser.

Ridge Bank copies an account number and says so with a [toast](/docs/views#toasts):

<<< @/snippets/bank-copy-number.twl

The store decides whether its rating prompt shows, a few times a year at most, so ask after something has gone well, never from a button. Ridge Bank asks after the first transfer that goes through:

<<< @/snippets/bank-review.twl

On Android, the rating prompt needs Google Play's review library. `twila build android` adds it only to apps that call `Store.askForReview`.

## A whole example

This program asks for notifications, opens Settings after a no, checks again on resume, and hands off a copy, a link, a call, a text and a rating prompt. Its tests check each:

<<< @/snippets/standalone/handoffs.twl

## Test it

Tests stand in for the phone, so nothing is dialled, opened or asked for real, even on a phone. Each permission starts `.notAsked`, and when the app asks, the user allows it.

| Call | Does |
| --- | --- |
| `setPermission(.notifications, to: .denied)` | Sets where the user stands, as if they changed it in Settings and came back: the app's `on resume` runs |
| `handedOff()` | What the app handed to the phone, oldest first |

The lines `handedOff()` gives:

| Line | From |
| --- | --- |
| `asked for camera` | `Permissions.ask(.camera)` showing the prompt |
| `opened settings` | `Permissions.openSettings()` |
| `copied 1020 4471 0063` | `Clipboard.copy` |
| `opened https://ridge.example/fees` | `Link.open`, or a `Link` view tapped |
| `called 0302000000` | `Phone.call` |
| `texted 1515: BAL` | `Phone.text` |
| `shared text: Paid https://ridge.example/r/1` | `Share.text("Paid", url: "https://ridge.example/r/1")`: the text, then the link; see [Share](/docs/device-apis#share) |
| `asked for a review` | `Store.askForReview()` |
| `sign in with google` | `Auth.signIn("google")`; see [Sign-in](/docs/sign-in#test-it) |
| `bought ridge.premium.monthly`, `restored purchases` | `Store.buy`, `Store.restore()`; see [In-app purchases](/docs/purchases#test-it) |
| `picked Akua Sarpong`, `added Pay Electricity: Prepaid meter 0417 to the calendar` | `Contacts.pick()`, `Calendar.add`; see [Contacts](/docs/purchases#pick-a-contact) |

Ridge Bank's Profile tab calls the bank, shares a message to start a chat, and opens its fees page:

<<< @/snippets/bank-call-test.twl

The camera, the pickers, the scanner, location and audio add their own lines, such as `took a photo` and `scanned ridge://pay?...`; see [Location, photos, scanning and audio](/docs/location-media#test-it).

A test sees that a prompt showed, not the prompt itself. Check the real prompts, Settings and the store sheet on both phones before you ship.

## Drive it

```sh
twila drive permission notifications denied
twila drive handedOff
```

`permission <kind> <status>` sets a permission in a [driven app](/docs/drive), as `setPermission` does, and `handedOff` prints one hand-off per line.

**Next:** where the phone is, the pickers, scanning and audio in [Location, photos, scanning and audio](/docs/location-media).
