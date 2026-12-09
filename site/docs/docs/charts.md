---
title: "Charts, rings and QR codes"
description: "Chart draws values as bars, a line or an area, Progress(style: .ring) a ring with a label, and QRCode a code any scanner reads. Built in, drawn natively, with no native code of your own."
lastUpdated: 1796688000000
prev: {"text":"Articles from HTML","link":"/docs/rich-text"}
next: {"text":"Navigation and screens","link":"/docs/navigation"}
---

# Charts, rings and QR codes

Three built-in views show numbers and codes (ADR-042). Each is drawn natively on iOS and Android and in the web preview, so there's no Swift or Kotlin to write:

| View | Shows |
| --- | --- |
| `Chart(values, labels:, style:, selection:)` | Values as bars (`.bar`, the default), a line (`.line`) or a filled line (`.area`), each over its label |
| `Progress(value, style: .ring, label:)` | How far along, from 0 to 1, as a ring with `label:` in the middle |
| `QRCode(value)` | A QR code of the text, with the quiet zone round it that scanners need |

<<< @/snippets/standalone/usage.twl

## Charts

A chart is scaled from 0 to its largest value; a value below 0 sits on the axis. It's as wide as it's given and 180 points tall unless given a `height:`. It's drawn in the theme's `primary` color unless given `color:`. Every chart draws the line its values stand on, so a chart of zeros still reads as a chart, and a chart with no values says "No data yet" rather than showing an empty box.

With `selection:`, a `state` holding an `Int?`, tapping a bar or a point picks its index, and tapping it again lets go (`none`). Read the pick to say more about it, as Ridge Bank does with the day's spending:

<<< @/snippets/examples/bank-charts/chart.twl

A chart grows in the first time it shows, unless the phone asks for less motion.

## Rings

`Progress(0.62)` is a thin bar. `style: .ring` makes it a ring that fills clockwise from the top, with `label:` in the middle, or the percent without one. It's 120 points square unless given a `width:`, and filled with the theme's `primary` unless given `color:`. It fills in the first time it shows, unless motion is reduced.

## QR codes

`QRCode(text)` is 200 points square unless given a `width:`. It's black on white, in dark mode too, so every scanner reads it; `color:` and `background:` change that. The runtime makes the code itself (medium error correction, the smallest size that fits), so every phone draws the same squares. Ridge Bank shows one for each account, to be paid into:

<<< @/snippets/examples/bank-charts/qr.twl

## The declarations

<<< @/snippets/chart-api.twl

<<< @/snippets/chart-enums.twl

## What a screen reader hears

| View | Says |
| --- | --- |
| `Chart` | A summary first, from `says:`: "Data used, 4 points, lowest 0.2, highest 1.4". Then each value with its label: "Tue, 1.2", a button when it can be picked |
| `Progress(style: .ring)` | Its label, then the percent: "3.1 GB left, progress, 62%" |
| `QRCode` | "QR code", or its `says:` |

## Test it

A test taps a bar or point by its label, and sees the text a QR code holds:

```twl
data.tap("Tue")
data.waitFor(text: "LPA:1$smdp.example.com$ABC123")
```

Ridge Bank's chart, its screen reader text and the month's ring:

<<< @/snippets/examples/bank-charts/test-chart.twl

## What they don't do yet

Charts have one series of values, with no axes, gridlines or stacked bars. Labels sit in one row under the values and can crowd when there are many. A chart is drawn again whole when a value changes, which is fine for the tens of values these charts hold.

For a chart these don't cover, write your own view in Swift and Kotlin with an [`extern component`](/docs/native-modules#show-a-native-view).

**Next:** move between screens with [Navigation and screens](/docs/navigation).
