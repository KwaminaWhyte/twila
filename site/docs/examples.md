---
title: Examples
description: Supplied examples and the verified offline-first Notes program.
lastUpdated: 1796342400000
prev: { text: Documentation, link: /docs/ }
next: { text: Tests, link: /docs/tests }
---

# Small programs. Real ideas.

These include the supplied language examples and a verbatim copy of the repository's Notes example. %STATUS% Games now have Android and iOS canvas rendering, packaged assets and native sound; see [Games](/docs/games) for setup and the remaining device checks.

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
