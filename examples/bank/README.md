# Ridge Bank example

A multi-screen demonstration of Twila UI and native integration, split into files the way an app grows. Its code lives in `app/`; `twila.toml`, `assets/`, `locales/`, `mocks/` and the lock files sit beside that folder (ADR-046):

| File | What it holds |
|---|---|
| `app/app.twl` | The app: theme and shared state |
| `app/model.twl` | Types (accounts, payments, cards) and helpers that format and price them |
| `app/sample.twl` | The made-up accounts, recipients, cards and transactions it starts with |
| `app/components.twl` | Rows and the card face the screens share |
| `app/screens/` | One file per tab (`home`, `payments`, `cards`, `profile`), the send-money flow (`send`), sign-in, the lists and the branches map (`branches`), each with the tests for its screens |

Files bring in what they use with `use "../model" { Txn, cedis }` and mark it `pub` where it's declared. Commands take the project folder (or `app/app.twl`); the entry pulls in the rest. `twila test examples/bank` runs all of the app's tests, grouped by file; `twila test examples/bank/app/screens/send.twl` runs one screen's. `mocks/bank.json` supplies HTTP responses for development and tests. It is not connected to a bank, mobile-money network or payment provider.

## Run from the repository root

With a locally built `twila` on PATH:

```sh
twila check examples/bank
twila test examples/bank
twila dev --web examples/bank
```

Enter the demo PIN `1234` and choose Sign in. The PIN is a local string comparison, not an authentication service. The failure text mentions a lockout, but the example does not implement a lockout timer.

Accounts copy their numbers (`Clipboard.copy` and a toast). Profile calls the bank (`Phone.call`) and, when payment alerts are on but the phone blocks notifications, offers to turn them on (`Permissions.ask`, then `Permissions.openSettings` after a no; `on resume` checks again). The first transfer that goes through asks for a store rating once (`Store.askForReview`). Send money scans a shop's QR code (`Scanner.scan`, `Link.parse`), and a receipt takes a photo of the paper one (`Camera.takePhoto`, `Photos.pick`, `api.upload`). Branches finds the nearest one (`Location.current`) and keeps it fresh as the person walks (`on location`); "Remind me near ..." watches that branch (`Permissions.ask(.locationAlways)`, `Location.watch(Region(...))`), and walking up to it later, with the app open or closed, gives a notification (`on region`, ADR-037). Tests read what was handed to the phone with `bank.handedOff()`, and set the phone's location, picks and scans with `setLocation`, `willPick` and `willScan`.

Ridge Premium is a monthly subscription bought in the app (`Store.products`, `Store.buy`, `app/screens/premium.twl`): it unlocks the monthly statement on Profile, Restore purchases finds one bought before, and one approved later arrives in the app's `on purchase(t)`. Each purchase's receipt goes to the bank's server to check. Send can take the number from the phone's contacts (`Contacts.pick`), and a bill's receipt adds the next bill to the calendar (`Calendar.add`); neither needs a permission. Tests set how the store answers with `bank.willBuy(...)` and `bank.completePurchase(...)`, and who is picked with `bank.willPickContact(...)`.

Payment alerts come by push: the app sends its token to the bank (`on pushToken`), an alert while the app is open adds the money at once (`on push`), and tapping one opens its receipt through `ridge://receipt/...` (`on open`), fetched from the server when the app hadn't seen it. A background refresh (`on backgroundRefresh`, `[background] refresh` in twila.toml) fetches the day's exchange rates so Forex shows them at once, offline too. Tests use `bank.push(...)` and `bank.backgroundRefresh()`.

Home, Payments, Cards and Profile are explicit `Tab` items. Home and Profile share app settings; Cards demonstrates bindings into indexed app state. Activity has search, segmented filtering and refresh. Saved recipients are a `stored entity` (`Payee` in `app/model.twl`), kept in SQLite on the phone: they search by name, swipe to send or delete, and someone new you send to is saved for next time. `stored.lock` records their fields as phones keep them. Send money walks through lookup, review and success, declined or uncertain mock responses.

Every screen file has its own UI tests. They cover sign-in, each tab, request outcomes, filtering/refresh, row actions, a card flag, balance visibility, airtime, forex, accounts, the branches map, permissions and hand-offs. Run them headlessly or use `twila test --android examples/bank` / `twila test --ios examples/bank` after installing the current native dev host.

## The spending chart, the budget ring and QR codes

Home's spending chart is the built-in `Chart` (ADR-042): `Chart(spending(), labels: spendingLabels(), selection: $picked)`. Tapping a bar picks that day (tapping it again lets go), and a screen reader says the chart's range, then each day. In a month, a `Progress(style: .ring)` shows how much of the budget is spent. Each account's Receive button shows a `QRCode` to be paid into. All three draw natively on both phones and in the web preview, with no native code of the app's own.

Earlier versions drew the chart with Swift Charts and Compose through `extern component`; the roadmap records that SwiftUI/Compose release run on both phones. The [native modules guide](../../site/docs/docs/native-modules.md) still shows how to bring in a view of your own.

## Follow the implementation

Read the [site walkthrough](../../site/docs/examples.md#ridge-bank), [tabs and icons guide](../../site/docs/docs/tabs-icons.md), [binding guide](../../site/docs/docs/bindings.md) and [native modules guide](../../site/docs/docs/native-modules.md). The tab labels use SF Symbol names; Android and web display the mapped Material glyphs. The set is limited to the mapping in `tools/icons/gen.py`.
