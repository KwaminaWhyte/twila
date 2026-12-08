# Ridge Bank example

A multi-screen demonstration of Kente UI and native integration, split into files the way an app grows:

| File | What it holds |
|---|---|
| `bank.kn` | The app: theme and shared state |
| `model.kn` | Types (accounts, payments, cards) and helpers that format and price them |
| `sample.kn` | The made-up accounts, recipients, cards and transactions it starts with |
| `components.kn` | Rows and the card face the screens share |
| `chart.kn` | The native `SpendingChart` declaration |
| `screens/` | One file per tab (`home`, `payments`, `cards`, `profile`), the send-money flow (`send`), sign-in, the lists and the branches map (`branches`), each with the tests for its screens |

Files bring in what they use with `use "../model" { Txn, cedis }` and mark it `pub` where it's declared. Commands take `bank.kn`; it pulls in the rest. `kente test examples/bank/bank.kn` runs all of the app's tests, grouped by file; `kente test examples/bank/screens/send.kn` runs one screen's. `bank.mocks.json` supplies HTTP responses for development and tests. It is not connected to a bank, mobile-money network or payment provider.

## Run from the repository root

With a locally built `kente` on PATH:

```sh
kente check examples/bank/bank.kn
kente test examples/bank/bank.kn
kente dev --web examples/bank/bank.kn
```

Enter the demo PIN `1234` and choose Sign in. The PIN is a local string comparison, not an authentication service. The failure text mentions a lockout, but the example does not implement a lockout timer.

Accounts copy their numbers (`Clipboard.copy` and a toast). Profile calls the bank (`Phone.call`) and, when payment alerts are on but the phone blocks notifications, offers to turn them on (`Permissions.ask`, then `Permissions.openSettings` after a no; `on resume` checks again). The first transfer that goes through asks for a store rating once (`Store.askForReview`). Send money scans a shop's QR code (`Scanner.scan`, `Link.parse`), and a receipt takes a photo of the paper one (`Camera.takePhoto`, `Photos.pick`, `api.upload`). Branches finds the nearest one (`Location.current`) and keeps it fresh as the person walks (`on location`); "Remind me near ..." watches that branch (`Permissions.ask(.locationAlways)`, `Location.watch(Region(...))`), and walking up to it later, with the app open or closed, gives a notification (`on region`, ADR-037). Tests read what was handed to the phone with `bank.handedOff()`, and set the phone's location, picks and scans with `setLocation`, `willPick` and `willScan`.

Ridge Premium is a monthly subscription bought in the app (`Store.products`, `Store.buy`, `screens/premium.kn`): it unlocks the monthly statement on Profile, Restore purchases finds one bought before, and one approved later arrives in the app's `on purchase(t)`. Each purchase's receipt goes to the bank's server to check. Send can take the number from the phone's contacts (`Contacts.pick`), and a bill's receipt adds the next bill to the calendar (`Calendar.add`); neither needs a permission. Tests set how the store answers with `bank.willBuy(...)` and `bank.completePurchase(...)`, and who is picked with `bank.willPickContact(...)`.

Payment alerts come by push: the app sends its token to the bank (`on pushToken`), an alert while the app is open adds the money at once (`on push`), and tapping one opens its receipt through `ridge://receipt/...` (`on open`), fetched from the server when the app hadn't seen it. A background refresh (`on backgroundRefresh`, `[background] refresh` in kente.toml) fetches the day's exchange rates so Forex shows them at once, offline too. Tests use `bank.push(...)` and `bank.backgroundRefresh()`.

Home, Payments, Cards and Profile are explicit `Tab` items. Home and Profile share app settings; Cards demonstrates bindings into indexed app state. Activity has search, segmented filtering and refresh. Saved recipients are a `stored entity` (`Payee` in `model.kn`), kept in SQLite on the phone: they search by name, swipe to send or delete, and someone new you send to is saved for next time. `stored.lock` records their fields as phones keep them. Send money walks through lookup, review and success, declined or uncertain mock responses.

Every screen file has its own UI tests. They cover sign-in, each tab, request outcomes, filtering/refresh, row actions, a card flag, balance visibility, airtime, forex, accounts, the branches map, permissions and hand-offs. Run them headlessly or use `kente test --android examples/bank/bank.kn` / `kente test --ios examples/bank/bank.kn` after installing the current native dev host.

## Run the native chart

The app declares `extern component SpendingChart`. Its inputs are computed values and labels; selecting a bar sends an index to Kente through `onPick`.

- `native/ios/SpendingChart.swift` implements the generated contract using SwiftUI and Swift Charts.
- `native/android/SpendingChart.kt` returns a ComposeView and watches incoming props to update Compose state.
- `kente.toml` enables `[android] compose = true`; the generated Android activity supplies the Compose lifecycle.

Standard dev hosts and the browser show a placeholder for this custom component. To include the implementation, build a release app:

```sh
kente build android examples/bank/bank.kn
kente build ios examples/bank/bank.kn --team YOURTEAMID
```

Choose the target you need and replace the iOS team placeholder. Follow the [Android](../../site/docs/docs/android.md) or [iOS](../../site/docs/docs/ios.md) toolchain and signing guide first. Companion HTTP mocks apply to development/tests; the release builders do not package `bank.mocks.json`, so the release commands are not the same mocked network workflow.

The [roadmap](../../docs/07-roadmap.md) records the SwiftUI/Compose release integration criterion as complete on both phones. That result is separate from the still-open low-end Dodge performance check.

## Follow the implementation

Read the [site walkthrough](../../site/docs/examples.md#ridge-bank), [tabs and icons guide](../../site/docs/docs/tabs-icons.md), [binding guide](../../site/docs/docs/bindings.md) and [native chart guide](../../site/docs/docs/native-modules.md#follow-the-bank-chart-implementation). The tab labels use SF Symbol names; Android and web display the mapped Material glyphs. The set is limited to the mapping in `tools/icons/gen.py`.
