---
title: "Ridge Bank: spending chart, budget ring and QR codes"
description: Home's spending chart with a picked bar, a ring for how much of the month's budget is spent, and a QR code on each account to be paid into. All built-in views, with their tests.
---

# Spending chart, budget ring and QR codes

Home shows the week's spending as a bar chart. Tap a bar and the heading says what went out that day; tap it again to let go. Switch to **Month** and a ring shows how much of the monthly budget is spent. On the Accounts screen, **Receive** shows a QR code for each account, to be paid into.

All three are built-in views: `Chart`, `Progress(style: .ring)` and `QRCode`. They're drawn natively on both phones and in the web preview, with no Swift or Kotlin in the app (ADR-042).

**Files:** [`screens/home.twl`](%GITHUB%/blob/main/examples/bank/app/screens/home.twl), [`screens/accounts.twl`](%GITHUB%/blob/main/examples/bank/app/screens/accounts.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-chart-pick.webp" alt="Spending with Week chosen and seven bars from M to S. The F bar is dark and the others are grey; the header reads F: GHS 170.00." width="390" height="848" loading="lazy"><figcaption>Friday picked: the other days fade.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-month.webp" alt="Spending with Month chosen: four bars W1 to W4, and a yellow ring at 80% beside Of your GHS 10,000.00 monthly budget." width="390" height="848" loading="lazy"><figcaption>The month and its budget ring.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-qr.webp" alt="Accounts: the Savings card with Hide QR code, a QR code centred under it and Scan with Ridge to pay into this account." width="390" height="848" loading="lazy"><figcaption>Receive: a QR code for the account.</figcaption></figure>
</div>

## The chart and the ring

<<< @/snippets/examples/bank-charts/chart.twl

- `Chart(spending(), labels: spendingLabels(), ...)` draws one bar per value, each over its label. The values come from functions that read `period`, so switching Week to Month draws the month's four weeks.
- `selection: $picked` binds the tapped bar's index to `state picked: Int?`. Tapping the picked bar again sets it back to `none`.
- `color: .ink` draws the bars in the theme's ink, and `height: 180` is the default made explicit. `says:` and `hint:` are what a screen reader hears first.
- For the month, `Progress(budgetUsed(), style: .ring, ...)` is a ring 88 points wide, in gold, with the percent spent as its label.

See [Charts, rings and QR codes](/docs/charts).

## The data behind them

<<< @/snippets/examples/bank-charts/data.twl

`spentLabel()` reads `picked`: with a bar picked, it says that bar's label and amount, `W: GHS 20.00`; with none, the week's or month's total. `budgetUsed()` is the month's spending over a GHS 10,000 budget, from 0 to 1, as `Progress` takes it.

## A QR code to be paid into

<<< @/snippets/examples/bank-charts/receiving.twl

<<< @/snippets/examples/bank-charts/qr.twl

`receiving` holds the number of the account showing its code. **Receive** shows it and the button becomes **Hide QR code**. The code holds `ridge://pay/` and the account number without spaces, drawn black on white so any scanner reads it, 180 points wide. `says:` names the account for a screen reader.

## The tests

<<< @/snippets/examples/bank-charts/test-chart.twl

A test taps a bar by its label, `"W"`, as a person taps it on the phone. `spoken()` shows the chart is read as a whole first, then each bar as a button. With **Month** picked, the ring reads its label, then the percent.

<<< @/snippets/examples/bank-charts/test-qr.twl

A test sees the text a QR code holds, so `waitFor` finds `ridge://pay/102044710063`.

```sh
twila test examples/bank/app/screens/home.twl
twila test examples/bank/app/screens/accounts.twl
```

The first prints 12 passed, the second 4. To try them in a running app:

```sh
twila drive tap W
twila drive type Period Month
twila drive wait "monthly budget"
```

`tap W` answers `tapped "W" on the chart`. See [Driving an app](/docs/drive).

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Chart`, `selection:` | Spending | [Charts, rings and QR codes](/docs/charts#charts) |
| `Progress(style: .ring)` | The month's budget | [Rings](/docs/charts#rings) |
| `QRCode` | Receive | [QR codes](/docs/charts#qr-codes) |
| `Int?` state, `??` | `picked` | [Optionals](/docs/optionals) |
| `says:`, `hint:`, `spoken()` | The chart and the code | [Accessibility](/docs/accessibility) |

## Things to try

1. **Draw a line.** Add `style: .line` to the `Chart`. Picking still works, but "a screen reader hears the spending chart, then each day" fails: a screen reader now hears "7 points", not "7 bars".
2. **Change the budget.** Set `budget` to `20000.0` and run the Home tests. "the month shows how much of the budget is spent" fails: it waits for "Of your GHS 10,000.00 monthly budget". The ring now fills to 40%.
3. **Read the old version.** Until ADR-042 this chart was an `extern component` drawn by Swift Charts and Compose. [Native modules](/docs/native-modules#show-a-native-view) shows how to write such a view when the built-in ones don't fit.

## Full source

::: details screens/home.twl
<<< @/snippets/examples/full/bank/app/screens/home.twl
:::

::: details screens/accounts.twl
<<< @/snippets/examples/full/bank/app/screens/accounts.twl
:::
