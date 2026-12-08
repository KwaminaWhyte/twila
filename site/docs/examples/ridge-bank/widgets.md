---
title: "Ridge Bank: widgets and Live Activities"
description: Ridge Bank's Balance widget on the home screen, drawn again whenever the balance changes and hidden with it, and a Transfer Live Activity on the lock screen while money goes.
---

# Widgets and Live Activities

Ridge Bank shows two things outside the app. The **Balance** widget puts the total on the home screen, small or medium, and hides it when the person hides balances in the app. The **Transfer** Live Activity shows a transfer on the lock screen and in the Dynamic Island while it goes, so the person can leave the app.

**Files:** [`widgets.twl`](%GITHUB%/blob/main/examples/bank/app/widgets.twl), `drawBalance` in [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl), and calls from [`screens/home.twl`](%GITHUB%/blob/main/examples/bank/app/screens/home.twl), [`screens/signin.twl`](%GITHUB%/blob/main/examples/bank/app/screens/signin.twl) and [`screens/send.twl`](%GITHUB%/blob/main/examples/bank/app/screens/send.twl)

<!-- TODO: Add screenshots of the Balance widget (small and medium) on an iPhone home screen and the Transfer Live Activity on the lock screen, from a twila build ios with a paid team. -->

## The Balance widget

<<< @/snippets/examples/bank-widgets/balance.twl

`widget` makes `Balance` a component the phone can show outside the app. Each parameter has a default, and the default total is `GHS ••••••`: the widget gallery shows the defaults, so it never shows a real balance. `size` is set to the size being drawn, and the medium size adds the number of accounts with `plural`.

`Widget(...)` names it in the gallery, offers it small and medium, and opens `ridge://home` when tapped. Everything inside is a view the phone can draw without the app: `Column`, `Row`, `Icon`, `Spacer` and `Text`. A `Button` here would be [E0236](/docs/widgets#mistakes-the-checker-catches).

## Drawing it

The app draws the widget itself, with the values to show:

<<< @/snippets/examples/bank-widgets/draw-balance.twl

When balances are hidden in the app, the widget gets the hidden total too. `Widgets.update` draws `Balance` at both sizes, in light and dark, and hands the drawing to the phone, which keeps it with the app closed.

`drawBalance()` runs each time the total or its hiding changes:

- **After sign-in**, before the tabs show:

<<< @/snippets/examples/bank-widgets/enter.twl

- **When Hide or Show is tapped** on Home:

<<< @/snippets/examples/bank-widgets/hide.twl

- **When money comes in** on the live feed, at the end of the app's `credited`.
- **After a transfer**, below.

Tapping the widget opens the app with `ridge://home`. The app's `follow` has no route for it, so the app opens where the person left it. See [A tap opens the app](/docs/widgets#a-tap-opens-the-app).

## The Transfer Live Activity

<<< @/snippets/examples/bank-widgets/transfer.twl

`sizes: [.lockScreen]` makes `Transfer` a Live Activity only: the phone doesn't offer it on the home screen. While the money goes it says "Sending to Ama Mensah" with a half ring; when it's through, "Sent to Ama Mensah" with a full one.

The Review screen starts it as **Send** is tapped:

<<< @/snippets/examples/bank-widgets/live-start.twl

`LiveActivity.start` gives `none` where the phone won't show one, such as with Live Activities turned off, so the rest uses `if let`. When the transfer goes through, the balance is drawn again and the Live Activity shows "Sent" a last time as it ends:

<<< @/snippets/examples/bank-widgets/live-end.twl

A transfer that fails, may have failed, or waits offline ends it with `await l.end()`, which closes it at once. See the whole of `send()` in [Sending money](/examples/ridge-bank/send-money#send-and-its-four-outcomes).

## Building it

```sh
twila build ios examples/bank --simulator
twila build android examples/bank
```

The iOS build adds a widget extension (`dev.twila.examples.bank.widgets`) with `TwilaWidget_Balance` and the Live Activity, the App Group `group.dev.twila.examples.bank` and `NSSupportsLiveActivities`. The Android build adds `TwilaWidget_Balance` with its receiver. `Transfer` gets no home screen widget on either. For an iPhone, sign with a paid team: the App Group needs one. See [What twila build adds](/docs/widgets#what-twila-build-adds).

## The tests

<<< @/snippets/examples/bank-widgets/test-balance.twl

Money comes in on the live feed, and the widget reads the new total at both sizes. After **Hide**, it reads `GHS ••••••`.

<<< @/snippets/examples/bank-widgets/test-transfer.twl

Right after **Send**, `liveActivities()` reads the lock screen: `Transfer: Sending to Ama Mensah, GHS 50.00`. Once the receipt shows, none is left, and the widget has the balance after the transfer and its fee.

```sh
twila test examples/bank --filter "widget"
```

```text
examples/bank/app/app.twl
  screens/home.twl
    ✓ the balance widget shows the total, and hides with it (1 ms)
✓ 1 passed
```

`twila test examples/bank --filter "lock screen"` runs the transfer's.

## Drive it

From `examples/bank`, signed in:

```sh
twila drive widget Balance medium
twila drive tap Hide
twila drive widget Balance
```

```text
Ridge, Total balance, GHS 15,740.55, 2 accounts
tapped Button #22 "Hide"
Ridge, Total balance, GHS ••••••
```

After **Send GHS 50.00** on Review, `twila drive liveActivities` prints `Transfer: Sending to Ama Mensah, GHS 50.00`. See [Drive it](/docs/widgets#drive-it) for the whole run.

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `widget`, `Widget(...)`, `WidgetSize` | `Balance`, `Transfer` | [Widgets and Live Activities](/docs/widgets#declare-a-widget) |
| `Widgets.update` | `drawBalance` | [Draw it](/docs/widgets#draw-it) |
| `LiveActivity.start`, `end` | Sending a transfer | [Live Activities](/docs/widgets#live-activities) |
| `plural` | The medium size's accounts | [Localization](/docs/localization) |
| `if let` | Only when the phone showed one | [Optionals](/docs/optionals) |
| `widget`, `liveActivities` | Tests | [Tests](/docs/tests#widgets-and-live-activities) |

## Things to try

1. **Forget to hide it.** In `drawBalance`, pass `cedis(accounts.sum(.balance))` whatever `hideBalance` says. The balance widget test fails after **Hide**, because the widget still shows the total.
2. **Drop the default.** Remove `= "GHS ••••••"` from `total` in `widgets.twl`. `twila check examples/bank` reports E0237: the widget's `total` needs a default, since the gallery has nothing to show.

## Full source

::: details widgets.twl
<<< @/snippets/examples/full/bank/app/widgets.twl
:::
