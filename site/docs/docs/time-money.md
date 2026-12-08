---
title: "Time and money"
description: "Dates, durations and amounts with their currency."
lastUpdated: 1796688000000
prev: {"text":"Sign-in with Apple, Google and OAuth","link":"/docs/sign-in"}
next: {"text":"Tests","link":"/docs/tests"}
---

# Time and money

Dates, durations and money have their own types, so a time stays a time and an amount keeps its currency until you format it for display.

## Dates

Todos records when each to-do was made:

<<< @/snippets/value-type.kn{5}

`Date.now()` runs once, when the `Todo` is made, not each time a row is drawn.

| `Date` has | |
| --- | --- |
| Fields | `year`, `month`, `day`, `hour`, `minute`, `weekday`, `iso` |
| `format()` | Text for display |
| `adding(duration)` | A later date |
| `Date.parse(text)` | A date from text; can fail with `ParseError` |

Ridge Bank parses its sample dates with a fallback: `Date.parse(text) catch { Date.now() }`.

## Durations and waiting

`use time` for durations and for waiting:

<<< @/snippets/time-api.kn

A `Duration` has `seconds`, `minutes`, `hours` and `format()`. `time.sleep` takes seconds as a `Float`; Notes waits with `await time.sleep(3.0)` after a failed upload. Sleeping pauses only that task. It doesn't schedule anything to run after the app closes.

## Money

`use money` for currency constructors: `GHS`, `NGN`, `KES`, `ZAR`, `XOF`, `USD`, `EUR` and `GBP`. Checkout prices its products with `GHS(250.00)` and totals them with `cart.sum(.price)`, which gives a `Money`.

A `Money` has `amount`, `currency` and `format()`, which gives text such as `GHS 295.00`. A constructor labels an amount; it doesn't convert between currencies. Keep calculating with `Money` and format only for display.

## In JSON

A `Date` is ISO 8601 text or seconds since 1970, a `Duration` is a number of seconds, and `Money` is `{"amount": 12.5, "currency": "GHS"}` or `"GHS 12.50"`. See [HTTP and JSON](/docs/http-json#decoding).

**Next:** check your app works with [Tests](/docs/tests).
