---
title: "Ridge Bank: push and background refresh"
description: Payment alerts by push, the token sent to the server, links that open a receipt or a card even before sign-in, and exchange rates fetched in the background so Forex works offline.
---

# Push and background refresh

When money comes in, the bank's server sends a payment alert by push. If the app is open, the money shows at once. Tapping the alert opens its receipt, fetched from the server if the app hadn't seen it, and after sign-in if the app was locked. Separately, the phone now and then gives the app a moment in the background, which it uses to fetch the day's exchange rates.

**Files:** [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl), [`screens/main.twl`](%GITHUB%/blob/main/examples/bank/app/screens/main.twl), [`screens/forex.twl`](%GITHUB%/blob/main/examples/bank/app/screens/forex.twl), [`twila.toml`](%GITHUB%/blob/main/examples/bank/twila.toml)

## Send the push token to the server

<<< @/snippets/examples/bank-push/push-token.twl

`on pushToken(token)` runs when the phone gives the app its push address (APNs on iPhone, Firebase Cloud Messaging on Android), and again if it changes. The app posts it to `/devices` with the phone's OS, so the server knows where to send alerts. If the post fails, it returns quietly; the handler runs again whenever the token changes. See [The push token](/docs/push#the-push-token).

## An alert while the app is open

<<< @/snippets/examples/bank-push/on-push.twl

`on push(message)` runs for a push that arrives while the app is open. A push's data is text, so `Float.parse` turns the amount back into a number, and `catch { return }` drops a broken one. `credited` (shown on the [overview](/examples/ridge-bank#the-app-and-its-shared-state) and in [Home](/examples/ridge-bank/home)) adds it once per reference, so the live feed and the push can't count the same money twice. The phone shows the alert as well. See [A message while the app is open](/docs/push#a-message-while-the-app-is-open).

## Links that open a receipt or a card

A tapped alert carries a link such as `ridge://receipt/TX-900002`. The `ridge` scheme is claimed in `twila.toml` (`scheme = "ridge"`). Links arrive in `on open`:

<<< @/snippets/examples/bank-push/on-open.twl

If the user is signed in, the app follows the link now. Otherwise it keeps the path in `app.waiting`, and `Main` follows it once sign-in is done:

<<< @/snippets/examples/bank-home/main-appear.twl

Following a link is a `match` on text patterns:

<<< @/snippets/examples/bank-push/follow.twl

- `"card/{last4}"` takes the rest of the path as `last4`, switches to the Cards tab and opens that card.
- `"receipt/{reference}"` looks for the payment locally first. If the app was closed when the money came, it isn't there, so the app fetches it from `/transactions/{reference}` and decodes it as a `Txn`.
- `_` ignores anything else.

The mock file has that receipt:

<<< @/snippets/examples/bank-push/mocks.json

See [Links](/docs/links) and [Match text with a pattern](/docs/match#match-text-with-a-pattern).

## Background refresh

<<< @/snippets/examples/bank-push/background.twl

`on backgroundRefresh` runs when the phone gives the app a moment after it has left the screen. The phone decides when. The handler only fetches `/rates` with `cache: 300`: the answer goes into the app's cache, so the next time Forex opens it shows today's rates at once, offline too. Forex asks the same way:

<<< @/snippets/examples/bank-push/forex-appear.twl

`retries: 3` tries again when the server is busy. The mock answers the first request with a 503 and `Retry-After`, so the retry is exercised every time. `res.cached` says the answer came from the cache. Offline with no cache, Forex shows the rates the app shipped with. See [Cached answers](/docs/realtime#cached-answers) and [Timeouts and retries](/docs/http-json#timeouts-and-retries).

## twila.toml

<<< @/snippets/examples/bank-push/push.toml

`[background] refresh = 30` turns background refresh on, at most every 30 minutes. `[push]` is commented out: on Android, push needs your Firebase project's `google-services.json`, which the example doesn't ship. See [twila.toml for push](/docs/push#twila-toml).

## The tests

<<< @/snippets/examples/bank-push/test-alerts.twl

`push(title, body:, data:)` delivers a push as the server would; `tap: true` also taps it. The first test taps an alert before sign-in: the receipt opens after the PIN, fetched from the mock. The second checks the balance goes up by 50, then taps the alert.

<<< @/snippets/examples/bank-push/test-refresh.twl

`backgroundRefresh()` runs the app's `on backgroundRefresh`. After it, Forex shows rates within a second while offline.

```sh
twila test examples/bank/app/screens/forex.twl
```

```text
examples/bank/app/app.twl
  screens/forex.twl
    ✓ rates convert at the selling rate (0 ms)
    ✓ rates seen before show at once, offline too (3 ms)
    ✓ offline, the rates shown are the earlier ones (0 ms)
    ✓ a background refresh has today's rates ready, offline too (1 ms)
✓ 4 passed
```

The two push tests are in `screens/signin.twl`; run them with `twila test examples/bank/app/screens/signin.twl`.

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `on pushToken`, `on push` | Payment alerts | [Push and background refresh](/docs/push) |
| `on open(link)`, `scheme` | Receipts and cards | [Links](/docs/links) |
| `match` with text patterns | `follow` | [Match](/docs/match#match-text-with-a-pattern) |
| `on backgroundRefresh`, `[background]` | Rates | [Push and background refresh](/docs/push#background-refresh) |
| `cache:`, `retries:`, `res.cached` | Forex | [Realtime and offline](/docs/realtime#cached-answers) |
| `Skeleton` | Forex while loading | [Views and layout](/docs/views#loading-states) |
| `push`, `backgroundRefresh`, `open` in tests | Tests | [Tests](/docs/tests#push-and-background-refresh) |

## Things to try

1. **Open a card by link.** With the preview signed in, run `twila drive open ridge://card/9967`. See [Driving an app](/docs/drive).
2. **Handle another link.** Add a `"forex"` arm to `follow` that does `go Forex()`, and a test that opens `ridge://forex`.
3. **Remove the background handler** and run the Forex tests: "a background refresh has today's rates ready" fails.

## Full source

::: details screens/forex.twl
<<< @/snippets/examples/full/bank/app/screens/forex.twl
:::

`app.twl` is on the [overview](/examples/ridge-bank#full-source-of-app-twl).
