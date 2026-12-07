---
title: Examples
description: Small apps, offline Notes and the Ridge Bank native-integration example.
lastUpdated: 1796601600000
prev: { text: Documentation, link: /docs/ }
next: { text: Tutorial, link: /docs/tutorial }
---

# Examples

Whole programs from the repository's `examples/` folder, from a small counter to a multi-file bank. Each one passes `kente check`. Run any of them from the repository root:

```sh
kente dev --web examples/todos.kn
kente test examples/todos.kn
```

To build one yourself step by step, follow the [tutorial](/docs/tutorial). %STATUS%

## Counter

<<< @/snippets/counter.kn

## Offline-first to-do list

<<< @/snippets/todos.kn

## Checkout

The payment endpoint is an example URL. This sample does not connect to a payment provider.

<<< @/snippets/checkout.kn

## Offline-first Notes

Copied without changes from `examples/notes.kn` at commit `f1febfd`. Notes are saved on the device before upload. An `on appear` loop sends the oldest waiting note, keeps its ID on retries and marks it synced after HTTP 200.

The companion `examples/notes.mocks.json` supplies the successful response for local tests. For a real reconnect workflow, use the [local API setup](/docs/dev-mode#use-a-local-api). The recorded Galaxy S24 demo covers saving offline, reopening the app and reconnecting. The required Pixel 8a benchmark check remains open.

<<< @/snippets/notes.kn

## Ridge Bank

Ridge Bank is a larger demonstration in `examples/bank/`: labelled tabs, shared settings, searchable activity, refresh and row actions, a review-and-receipt flow, and a native spending chart. It uses sample records and companion HTTP mocks. No bank or payment provider is connected.

Run from the repository root with a locally built CLI:

```sh
kente check examples/bank/bank.kn
kente test examples/bank/bank.kn
kente dev --web examples/bank/bank.kn
```

The demo PIN is `1234`. The sign-in screen compares it locally; this is demonstration UI, not an authentication service. The wrong-PIN message mentions a lockout, but the example does not implement a lockout timer.

### Explore its tabs and bindings

After signing in, switch among Home, Payments, Cards and Profile. The [tab declaration](/docs/tabs-icons) assigns stable labels and icons to the components. Profile's `$app` bindings update shared preferences; a card-detail binding edits one indexed card field.

Home's Hide action changes stored state, while account and card data are sample in-memory state. A frozen-card banner demonstrates a state transition; it does not change an account at a provider.

### Try the native chart

The standard web and phone dev hosts show a placeholder for the app-specific chart. To run its Swift Charts or Compose implementation, build the release app using the included sources:

```sh
kente build android examples/bank/bank.kn
kente build ios examples/bank/bank.kn --team YOURTEAMID
```

Use one target command and replace the iOS team placeholder. Follow the [Android](/docs/android) or [iOS](/docs/ios) setup first. Companion HTTP mocks apply to development and tests; the current release builders do not package `bank.mocks.json`. The folder's `kente.toml` enables Android Compose, and the builders include `native/android/SpendingChart.kt` or `native/ios/SpendingChart.swift`. See the [native chart walkthrough](/docs/native-modules#a-full-example-the-ridge-bank-chart) for props and events.

### Follow the tests

The Bank program includes tests for sign-in, wallet lookup, transfer outcomes, filtering and refresh, row actions, card flags and hidden balances. One test drives the sign-in screen this way:

<<< @/snippets/bank-pin-test.kn

The mocks cover successful, declined and uncertain request outcomes. They verify the example's UI behavior rather than an external service's result. Run native tests after installing the current dev host if you also want to check platform controls.

Browse the [full Kente source](%GITHUB%/blob/main/examples/bank/bank.kn), [configuration](%GITHUB%/blob/main/examples/bank/kente.toml) and [mock responses](%GITHUB%/blob/main/examples/bank/bank.mocks.json). The repository guide in `examples/bank/README.md` explains the same workflow from the checkout.
