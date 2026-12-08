---
title: "Ridge Bank: sending money"
description: The send-money flow, screen by screen. Saved recipients in a local database, a contact or a QR code, a name check, an amount with a fee, a review step, four outcomes, and a receipt shared as a picture, with a photo and a calendar reminder.
---

# Sending money

The flow a person follows to send mobile money: pick who to pay, check the name on their wallet, type an amount, review it, send, and get a receipt. It's four screens in one file, and it handles what goes wrong: no wallet on that number, a declined transfer, no answer, or no connection at all.

**Files:** [`screens/send.twl`](%GITHUB%/blob/main/examples/bank/app/screens/send.twl), parts of [`model.twl`](%GITHUB%/blob/main/examples/bank/app/model.twl), [`mocks/bank.json`](%GITHUB%/blob/main/examples/bank/mocks/bank.json) and [`stored.lock`](%GITHUB%/blob/main/examples/bank/stored.lock)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-send.webp" alt="Send to: a search field, a mobile number field, Choose from contacts, MTN, Telecel and AirtelTigo, Continue, Scan a merchant's QR code, and the saved recipients." width="390" height="848" loading="lazy"><figcaption>1. Recipients</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-amount.webp" alt="Send to Ama Mensah: amount 200, from Savings, available balance, a note, the fee GHS 2.00 and the total GHS 202.00, and a Review button." width="390" height="848" loading="lazy"><figcaption>2. Amount</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-review.webp" alt="Review: GHS 200.00 to Ama Mensah, MTN 0244 123 456, the details, a warning that mobile money can't be pulled back, and Send GHS 200.00." width="390" height="848" loading="lazy"><figcaption>3. Review</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-receipt.webp" alt="Sent: a green tick, GHS 200.00 is on its way to Ama Mensah, the reference TX-830301, photo buttons, Share receipt and Done." width="390" height="848" loading="lazy"><figcaption>4. Receipt</figcaption></figure>
</div>

## Try it

In the preview (`twila dev --web examples/bank`), sign in with `1234`, tap **Send** on Home, pick **Ama Mensah**, type an amount and follow the screens. Type a new number such as `024 498 7654` and tap **Continue** to see the name check: the mock answers "Akua Sarpong".

## 1. Recipients

<<< @/snippets/examples/bank-send/recipients-state.twl

<<< @/snippets/examples/bank-send/recipients-view.twl

`Screen(title:, search: $query)` adds the platform's search field to the title bar, bound to `query`. Below the new-number form, the saved recipients are filtered by it. `List(matches())` shows them, and each `PayeeRow` (in `components.twl`) goes to the amount screen when tapped.

### Saved recipients are records

<<< @/snippets/examples/bank-send/payee.twl

`stored entity Payee` is a table in SQLite on the phone. Records are saved when you `insert` them and when you change a `var` field. `indexed var name` makes searching by name fast. The app saves four sample recipients on first launch (in `app.twl`), and the screens use:

<<< @/snippets/examples/bank-send/matches.twl

`Payee.filter { ... }` runs the query. Elsewhere the app uses `Payee.all`, `Payee.count`, `Payee.find`, `Payee.contains`, `Payee.insert` and `Payee.remove`.

`twila check` keeps `stored.lock` up to date with the fields as phones store them, so a later change to `Payee` can be checked against records already saved:

<<< @/snippets/examples/bank-send/stored.lock{text}

See [Local database](/docs/local-database).

### A number from the phone's contacts

<<< @/snippets/examples/bank-send/contacts.twl

<<< @/snippets/examples/bank-send/local-phone.twl

`Contacts.pick()` opens the phone's own contact picker and gives back the one picked, or `none`. The app sees only that contact, so it needs no contacts permission. `localPhone` turns `+233 24 498 7654` into `0244987654`. See [Pick a contact](/docs/purchases#pick-a-contact).

### Scan a shop's QR code

<<< @/snippets/examples/bank-send/scan.twl

`Scanner.scan(kinds: [.qr])` opens the camera scanner and gives back the code's text, or `none` if the person closes it. `Link.parse(text)` splits a link into its path and query. A code that isn't a `ridge://pay?to=...` link with a ten-digit number gets a clear message. A good one fills the form and looks the number up. The camera permission's message is in `twila.toml` under `[permissions]`. See [Scan a code](/docs/location-media#scan-a-code).

### Check the name before money moves

<<< @/snippets/examples/bank-send/look-up.twl

Before any money moves, the app asks the network whose wallet this is. A mistyped number then shows a stranger's name, or none. `api.get(..., query: [...])` adds `?phone=...&network=...` to the URL. In the `catch`, `e.status` tells "no such wallet" (404) from "couldn't reach the network". On success, `go Amount(payee: ...)` opens the next screen with a new `Payee` that isn't saved yet.

The mock file answers by URL. A number with no wallet gets a 404, other lookups get a name, and two numbers get a failed transfer:

<<< @/snippets/examples/bank-send/mocks.json

## 2. Amount

<<< @/snippets/examples/bank-send/amount.twl

<<< @/snippets/examples/bank-send/fee.twl

- `derived value` parses the typed text, or `0.0` if it isn't a number. `fee`, `account` and `available` follow from it.
- The amount field's `error:` shows when the amount plus the fee is more than the chosen account holds, and **Review** is disabled then.
- A large amount gets a warning banner, but isn't blocked.
- `confirmLeave:` asks "Discard this payment?" if the person goes back with an amount typed. See [Ask before leaving](/docs/navigation#ask-before-leaving).
- **Review** passes a `Payment` value to the next screen.

## 3. Review

<<< @/snippets/examples/bank-send/send-status.twl

<<< @/snippets/examples/bank-send/review-status.twl

The review screen shows the payment, a warning that mobile money can't be pulled back, and then whatever `status` is. Each case of `SendStatus` gets its own view, and `match` makes sure none is forgotten.

### Send, and its four outcomes

<<< @/snippets/examples/bank-send/send.twl

One request, four ways it can end:

| What happened | Status | What the person sees |
| --- | --- | --- |
| Offline, or the server can't be reached | `.queued` | With `queue: true`, a write that can't go is kept and sent later, even if the app is closed. `res.queued` is true. |
| No status (`0`), or a 5xx | `.unknown` | "We don't know yet if this went through. Don't send it again." The money may have moved. |
| A 4xx | `.failed(...)` | "Not sent ... No money left your account." with **Try again**. |
| 200 | Receipt | The balance drops, the payment is added to activity, the balance widget is drawn again, a new recipient is saved, and `replace Receipt(...)` shows the receipt. |

While it goes, `LiveActivity.start` shows the transfer on the lock screen, and each outcome ends it; see [Widgets and Live Activities](/examples/ridge-bank/widgets#the-transfer-live-activity).

The `Idempotency-Key` header carries the same `key` for every try of this payment, so a queued transfer sent later can't be paid twice. `Haptics.notify` buzzes for success or failure. `track(...)` records an analytics event. And the first transfer that goes through asks for an App Store or Play rating, once: the store decides if the prompt shows. See [Writes made offline](/docs/realtime#writes-made-offline) and [Errors](/docs/errors).

## 4. Receipt

The receipt screen shows the amount, the reference and the status. A fresh one plays a tick: `Lottie("success.json", ...)` plays `assets/success.json`, and `says: "Payment sent"` is what a screen reader hears. See [Play a Lottie animation](/docs/animation#play-a-lottie-animation).

### Share a receipt as a picture

<<< @/snippets/examples/bank-send/share-receipt.twl

<<< @/snippets/examples/bank-send/receipt-card.twl

**Share receipt** shares a picture of the receipt, not only words. `Share.image` lays `ReceiptCard` out off the screen, 320 points wide, has the phone draw it into a PNG in the app's theme, and opens the share sheet with it and the text, for apps that only take text. The card never shows on the screen. See [Share](/docs/device-apis#share).

### A photo of the paper receipt

<<< @/snippets/examples/bank-send/receipt-photo.twl

<<< @/snippets/examples/bank-send/attach.twl

`Camera.takePhoto()` and `Photos.pick(.images)` give back a file path, or nothing if the person cancels. `api.upload` sends it as a form with the reference. If the upload fails, the photo is still kept on the phone with the payment. See [Photos, files and the camera](/docs/location-media#photos-files-and-the-camera).

### A reminder for the next bill

<<< @/snippets/examples/bank-send/calendar.twl

For a bill, `Calendar.add(...)` opens the phone's own calendar editor filled in with the next bill, 30 days on. It gives back `true` if the person saved it. No calendar permission is needed, since the person adds the event themselves. See [Add to the calendar](/docs/purchases#add-to-the-calendar).

## The tests

<<< @/snippets/examples/bank-send/test-new-number.twl

`tracked()` lists the analytics events. The outcomes each have a test, driven by which number the mock answers with which status:

<<< @/snippets/examples/bank-send/test-outcomes.twl

<<< @/snippets/examples/bank-send/test-offline.twl

`wait(3)` lets three seconds pass at once, so the queued transfer goes. Leaving a half-typed payment:

<<< @/snippets/examples/bank-send/test-leave.twl

The phone's pickers and scanner are answered by the test. With nothing set, a picker is closed:

<<< @/snippets/examples/bank-send/test-contacts.twl

<<< @/snippets/examples/bank-send/test-scan.twl

<<< @/snippets/examples/bank-send/test-photo.twl

A shared picture shows in `handedOff()` with its words, so a test can check what it shows, and that it never showed on the screen:

<<< @/snippets/examples/bank-send/test-share.twl

Run them:

```sh
twila test examples/bank/app/screens/send.twl
```

```text
examples/bank/app/app.twl
  screens/send.twl
    ✓ sending to a new number shows the wallet's name first (8 ms)
    ✓ the first transfer that goes through asks for a rating, once (2 ms)
    ✓ a number with no wallet stops before any money moves (0 ms)
    ✓ a declined transfer says no money left (0 ms)
    ✓ no answer from the network means don't send it again (0 ms)
    ✓ a transfer made offline waits, then goes when back online (4 ms)
    ✓ more than the balance can't be reviewed (0 ms)
    ✓ leaving a half-typed payment asks first (4 ms)
    ✓ a recipient can come from the phone's contacts (0 ms)
    ✓ a bill's receipt adds the next one to the calendar (0 ms)
    ✓ a receipt shares as a picture (0 ms)
    ✓ a merchant's QR code fills in the shop and confirms the name (0 ms)
    ✓ a QR code that isn't a merchant's says so (0 ms)
    ✓ closing the scanner changes nothing (0 ms)
    ✓ a receipt photo is kept with the payment (1 ms)
    ✓ a receipt photo that can't be sent stays on the phone (1 ms)
    ✓ cancelling the photo picker keeps the receipt as it was (1 ms)
    ✓ a transfer shows on the lock screen until it goes (4 ms)
✓ 18 passed
```

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `stored entity`, `indexed`, `stored.lock` | `Payee` | [Local database](/docs/local-database) |
| `Screen(search:)` | Recipients | [Search, refresh and input](/docs/platform-interactions) |
| `Contacts.pick` | Choose from contacts | [In-app purchases, contacts and calendar](/docs/purchases#pick-a-contact) |
| `Scanner.scan`, `Link.parse` | QR codes | [Location, photos, scanning and audio](/docs/location-media#scan-a-code) |
| `api.get` with `query:`, `e.status` | Name check | [HTTP and JSON](/docs/http-json) |
| `derived`, `error:`, `confirmLeave:` | Amount | [Navigation and screens](/docs/navigation#ask-before-leaving) |
| `enum` and `match` | `SendStatus` | [Match](/docs/match) |
| `queue: true`, idempotency key | Sending | [Realtime and offline](/docs/realtime#writes-made-offline) |
| `LiveActivity.start`, `end` | The transfer on the lock screen | [Widgets and Live Activities](/docs/widgets#live-activities) |
| `Haptics`, `Share.text`, `Share.image` | Feedback, and sharing a receipt as a picture | [Device APIs](/docs/device-apis#share) |
| `Store.askForReview` | The rating prompt | [Permissions and hand-offs](/docs/permissions) |
| `track` | Analytics | [Analytics and flags](/docs/analytics-flags) |
| `Lottie` | The tick | [Animation](/docs/animation#play-a-lottie-animation) |
| `Camera.takePhoto`, `Photos.pick`, `api.upload` | Receipt photo | [Location, photos, scanning and audio](/docs/location-media) |
| `Calendar.add` | Bill reminder | [In-app purchases, contacts and calendar](/docs/purchases#add-to-the-calendar) |
| `willPickContact`, `willScan`, `willPick`, `handedOff`, `tracked` | Tests | [Tests](/docs/tests#location-pickers-and-the-scanner) |

## Things to try

1. **Change the fee.** Make `transferFee` 2%. The test "sending to a new number" fails, because it waits for a total of `GHS 202.00`.
2. **See each outcome in the preview.** Send to Yaw Darko (declined, a 422) and Kofi Boateng (no answer, a 504). The mock file decides which by the number.
3. **Raise the large-amount warning** from `5000.0` to `10000.0` and send `6000` from Savings: no warning now.

## Full source

::: details screens/send.twl
<<< @/snippets/examples/full/bank/app/screens/send.twl
:::
