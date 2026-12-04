---
title: "Time and money"
description: "Standard library support for dates and amounts."
lastUpdated: 1796342400000
prev: {"text": "Storage and files", "link": "/docs/storage-files"}
next: {"text": "Tests", "link": "/docs/tests"}
---

# Time and money

Dates, durations and monetary amounts have dedicated types. Keep those types through calculations and convert to display text at the UI boundary.

## Record and display time

Todos declares `created: Date = Date.now()` so a new item records its creation time once. The clock is read when the value is constructed, rather than each time the row is drawn.

`Date` exposes fields including `year`, `month`, `day`, `hour`, `minute`, `weekday` and `iso`. `Date.parse` is fallible; malformed input needs `try` or `catch`. `format` produces display text and `adding` takes a `Duration` to produce another date.

A duration represents an amount of time. The `time` module provides constructors and a suspending sleep:

<<< @/snippets/time-api.kn

The argument to `time.sleep` is seconds as a `Float`. Notes uses `await time.sleep(3.0)` between failed uploads. Sleeping suspends its task; it does not schedule an operating-system background job or guarantee work after the app exits.

## Keep the currency with the amount

Import `money` for currency constructors. The checkout constructs `GHS(250.00)` and `GHS(45.00)`, then uses `cart.sum(.price)` to calculate a `Money` total. `Money` carries `amount` and `currency`, and `.format()` supplies the displayed string.

The current constructors are `GHS`, `NGN`, `KES`, `ZAR`, `XOF`, `USD`, `EUR` and `GBP`. A currency constructor labels an amount; it does not perform currency conversion or fetch an exchange rate. Avoid treating a formatted string as the value used for calculations or API payloads.

## Send typed values as JSON

Typed JSON represents a Date as ISO 8601 text or epoch seconds when decoding. Money accepts an amount/currency object, such as `{"amount": 12.5, "currency": "GHS"}`, or text such as `"GHS 12.50"`. Encoding and decoding preserve the typed representation.

Handle parsing and decoding failures before using the result. See [errors](/docs/errors) for fallible calls and [HTTP and JSON](/docs/http-json) for server responses.
