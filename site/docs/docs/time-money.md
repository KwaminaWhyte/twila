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

<<< @/snippets/value-type.twl{5}

`Date.now()` runs once, when the `Todo` is made, not each time a row is drawn.

| `Date` has | |
| --- | --- |
| `Date(2026, month: 8, day: 14)` | That day at midnight, in the phone's time zone; `hour:` and `minute:` too. What's past the end carries over: month 13 is next January |
| Fields | `year`, `month`, `day`, `hour`, `minute`, `weekday` (1 is Monday, 7 Sunday), `week` (of the year, 1 to 53, ISO 8601), `iso` |
| `format(style)` | Text for display, in a `DateStyle`; below |
| `adding(duration)`, `date + d` | A later date |
| `addingDays(3)`, `addingMonths(1)` | The same time that many days or months on; below 0, back |
| `startOfDay()` | Midnight, as the day began |
| `date - d` | An earlier date |
| `later - earlier` | The `Duration` between them |
| `Date.parse(text)` | A date from text; can fail with `ParseError` |

Ridge Bank parses its sample dates with a fallback: `Date.parse(text) catch { Date.now() }`.

### Write a date for people

`date.format()` gives the short date. Pass a `DateStyle` for more or less. For 2:30 PM on Tuesday 8 December 2026:

| Call | English | French |
| --- | --- | --- |
| `format()`, the same as `format(.date)` | 8 Dec 2026 | 8 déc. 2026 |
| `format(.long)` | Tuesday, 8 December 2026 | mardi 8 décembre 2026 |
| `format(.weekday)` | Tuesday | mardi |
| `format(.month)` | December | décembre |
| `format(.time)` | 2:30 PM | 14:30 |
| `format(.dateAndTime)` | 8 Dec 2026, 2:30 PM | 8 déc. 2026, 14:30 |

`.relative` counts from now: `just now`, `5 min ago`, `yesterday`, `in 3 days` (`à l'instant`, `il y a 5 min`, `hier`, `dans 3 jours` in French). A week or more away, it gives the date: `29 Nov 2026`. Each follows the app's language; see [Localization](/docs/localization#numbers-money-and-dates). The News example shows when a story was published with `day.format(.long)`.

A view that shows `.relative` time, or reads `Date.now()`, draws again each minute while the app is on screen, so "just now" becomes "1 min ago" by itself, and at once when the app comes back from behind. Screens that don't read the clock never tick, so this costs nothing elsewhere. In tests, relative time counts from the test's clock, so `wait(seconds: 61)` moves it and the screen shows the new text.

### Date arithmetic

With `use time`, `due + time.days(3)` is three days later and `due - time.hours(2)` two hours earlier. Subtracting one date from another gives a `Duration`: `(due + time.days(3) - due).days` is `3`. Compare dates with `<` and `>`.

Count by the calendar with `addingDays` and `addingMonths`, not with durations: on the night the clocks change, a day isn't 24 hours. A month too short for the day gives its last one, so a month after 31 January is 28 February (29 in a leap year).

## Durations and waiting

`use time` for durations and for waiting:

<<< @/snippets/time-api.twl

A `Duration` has `seconds`, `minutes`, `hours` and `days` (each a `Float`), and `format()`: "1 h 5 min", "45 s", "3 days", in the phone's language: "2 jours" in French, "siku 2" in Swahili, "1 Std. 5 Min." in German (see [Localization](/docs/localization#numbers-money-and-dates)). Add and subtract durations, multiply or divide one by a number, and compare them with `<`. `time.sleep` takes seconds as a `Float`; Notes waits with `await time.sleep(3.0)` after a failed upload. Sleeping pauses only that task. It doesn't schedule anything to run after the app closes.

## Money

`use money` for currency constructors: `GHS`, `NGN`, `KES`, `ZAR`, `XOF`, `USD`, `EUR` and `GBP`. Checkout prices its products with `GHS(250.00)` and totals them with `cart.sum(.price)`, which gives a `Money`.

A `Money` has `amount`, `currency` and `format()`, which gives text such as `GHS 295.00`. A constructor labels an amount; it doesn't convert between currencies. Keep calculating with `Money` and format only for display.

| Write | Gives |
| --- | --- |
| `a + b`, `a - b` | `Money`, in the same currency; mixing currencies stops the program |
| `price * 3`, `total / 4` | `Money`, rounded to the smallest unit: `GHS(10) / 3` is GHS 3.33 |
| `-a` | `Money`, the amount turned round |
| `a < b`, `a == b` | `Bool`, in the same currency |

A sum of an empty list, such as `paid.sum(.amount)` when nobody has paid, is zero with no currency yet. It takes the currency of what it meets, so `share - paid` is right either way, and on its own it formats as `0.00`.

## In JSON

A `Date` is ISO 8601 text or seconds since 1970, a `Duration` is a number of seconds, and `Money` is `{"amount": 12.5, "currency": "GHS"}` or `"GHS 12.50"`. See [HTTP and JSON](/docs/http-json#decoding).

**Next:** check your app works with [Tests](/docs/tests).
