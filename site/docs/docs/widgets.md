---
title: "Widgets and Live Activities"
description: "Home screen widgets and Live Activities from a widget component: Widgets.update with planned entries, LiveActivity.start, update and end, what twila build adds on iOS and Android, and app.widget and app.liveActivities in tests."
lastUpdated: 1796774400000
prev: {"text":"Push and background refresh","link":"/docs/push"}
next: {"text":"In-app purchases, contacts and calendar","link":"/docs/purchases"}
---

# Widgets and Live Activities

A widget shows a little of your app outside it: a balance on the home screen, or a transfer on its way on the lock screen and in the Dynamic Island. You write it in Twila, as a `widget`, and the app draws it. The phone keeps the drawing, so it shows with the app closed (ADR-045). No Swift, Kotlin or second project.

| Call | Does |
| --- | --- |
| `widget Name(...) { view { Widget(...) { ... } } }` | Declares a widget: what it shows, its sizes and the link a tap opens |
| `Widgets.update(w, at:)` | Draws the widget for the home screen, now or from a planned time |
| `Widgets.clear()` | Every widget goes back to its defaults, as after a fresh install |
| `await LiveActivity.start(w)` | Shows a Live Activity on the lock screen (an ongoing notification on Android); `none` if the phone won't |
| `await a.update(w)`, `await a.end(w?)` | Shows it with new values, or closes it |
| `LiveActivity.all()` | The Live Activities showing, oldest first |

`Widgets` and `LiveActivity` are built in: no import.

## A whole example

A travel data app with a home screen widget for the data left, drawn now and planned for tomorrow, and a Live Activity while an eSIM installs. The highlighted lines draw the widget:

<<< @/snippets/standalone/roam.twl{46-60}

## Declare a widget

Ridge Bank's balance widget:

<<< @/snippets/examples/bank-widgets/balance.twl

A `widget` is a component in every way but one: the phone can show it outside the app.

- **Its parameters are what it shows.** Each needs a default (E0237). The phone shows the defaults in its widget gallery, and after a fresh install until the app draws one. Here that's `GHS ••••••`, so the gallery never shows a real balance.
- **Its root is `Widget`.** `title:` and `description:` are what the widget gallery says, `sizes:` the sizes it comes in, and `link:` what a tap opens.
- **A `size: WidgetSize` parameter** is set to the size being drawn, so one widget can show more when it's bigger. Ridge's medium size adds the number of accounts.

<<< @/snippets/widget-root-api.twl

## Sizes

<<< @/snippets/widget-size-api.twl

| Size | Where | Drawn at |
| --- | --- | --- |
| `.small` | Home screen | 158 x 158 points |
| `.medium` | Home screen | 338 x 158 |
| `.large` | Home screen | 338 x 354 |
| `.lockScreen` | A Live Activity on the lock screen; Android's notification | 360 x 160 |
| `.expanded` | The Dynamic Island, pressed | 360 x 160 |
| `.compactLeading`, `.compactTrailing` | The Dynamic Island, either side of the camera | 52 x 36 |
| `.minimal` | The Dynamic Island, shared with another app | 36 x 36 |

Without `sizes:`, a widget comes small and medium. A Live Activity is drawn at `.lockScreen` and the four Dynamic Island sizes, whatever `sizes:` says. A widget whose `sizes` has no home screen size, such as `[.lockScreen]`, is only a Live Activity: the phone doesn't offer it on the home screen.

## What a widget can show

The phone draws a widget without running your program, so it can only hold views both phones draw outside an app:

`Column`, `Row`, `Stack`, `Spacer`, `Divider`, `Text`, `Image`, `Icon`, `Progress` (a bar or a ring), `Badge` and `Link`.

An `Image` can show an asset or a file from the app's folder. So for something a widget can't draw itself, such as a `Path` or your own fonts, draw it in the app with [`Picture.of`](/docs/device-apis#pictures-your-app-makes) and show the picture.

Anything else, such as a `Button`, `List` or `Chart`, is [E0236](#mistakes-the-checker-catches). That goes for the components a widget shows too. A widget doesn't scroll: show the first few items with `for`.

The rest of the language works as usual, because your app does the drawing: text with `{...}`, `if`, `match`, functions, `plural`, and the theme's colors and text styles, in light and dark. The theme's fonts are used, but your own font files aren't in the widget yet, so those fall back to the system font.

## Draw it

<<< @/snippets/widgets-api.twl

`Widgets.update` draws the widget in the app, at each of its sizes, in light and dark, and hands the drawing to the phone. It shows at once and stays until the app draws it again. Ridge Bank draws its balance whenever it changes:

<<< @/snippets/examples/bank-widgets/draw-balance.twl

`drawBalance()` runs after sign-in, when money comes in, after a transfer, and when **Hide** or **Show** is tapped on Home. A widget is only as fresh as the last time the app drew it: no code runs when the phone shows it.

`Widgets.clear()` puts every widget back to its defaults. Call it when the person signs out.

### Planned entries

`at:` plans a drawing for later, so the widget changes on time with the app closed. Without `at:`, the drawing shows now and replaces anything planned. In [the whole example](#a-whole-example), `draw()` shows the plan now and a day less tomorrow; the test then reads "Kenya 3 GB, 1 day" a day later.

On iOS the phone switches at that time. Android checks for a new entry every 30 minutes at best, so it shows up to half an hour late.

### With the app closed

To draw it again with the app closed, call `Widgets.update` from `on backgroundRefresh`, as `Roam` does above. The phone decides when that runs; see [Background refresh](/docs/push#background-refresh).

## A tap opens the app

Taps and gestures inside a widget are ignored. A tap anywhere on it opens its `link:` (or a `Link`'s `to:`), and the app's `on open(link)` gets it, as for any [link](/docs/links). Use the app's own scheme, as in `ridge://home`, so a route can pick the screen.

## Live Activities

<<< @/snippets/live-activity-api.twl

A Live Activity is a widget too. Ridge Bank's transfer is one, `sizes: [.lockScreen]` so it's never on the home screen:

<<< @/snippets/examples/bank-widgets/transfer.twl

The Review screen starts it when **Send** is tapped, so the person can leave the app while the money goes:

<<< @/snippets/examples/bank-widgets/live-start.twl

When the transfer is through, it shows "Sent to Ama Mensah" a last time and goes:

<<< @/snippets/examples/bank-widgets/live-end.twl

A failed or queued transfer ends it with `await l.end()`, which closes it at once.

- **iOS** shows it on the lock screen and, on an iPhone with one, in the Dynamic Island. It needs iOS 16.2 or later. `start` gives `none` when the person has turned Live Activities off for the app.
- **Android** shows an ongoing notification, on the channel `twila.live`, drawn from the `.lockScreen` size.

In the Dynamic Island's small sizes, check `size` and show less: `Text("{step}/3")` instead of a column, as `Install` does in [the whole example](#a-whole-example). ActivityKit takes up to 4 KB per update, so keep a Live Activity's widget small.

## Preview it while you build

A screen can show a widget like any component: it draws as a card the size its `size` says, as `DataLeft(plan: plan, size: .medium)` does in [the whole example](#a-whole-example). That's its preview in `twila dev`, in the browser or on a phone.

The dev hosts don't have the widget extension or its receivers, so the widget itself shows on the home screen only in an app built with `twila build`.

## What `twila build` adds

An app with widgets gets the native parts at build time. An app without any gets none.

```sh
twila build ios examples/bank --simulator
twila build android examples/bank
```

**iOS:**

- A WidgetKit extension target, `<app id>.widgets`, embedded in the app.
- `Widgets/TwilaWidgetList.swift`, with a widget for each home screen `widget`, and the Live Activity when the app calls `LiveActivity.start`.
- `Widgets/TwilaPlaceholders.json`: each widget drawn with its defaults, for the gallery and a fresh install.
- The App Group `group.<app id>`, in both the app's and the extension's entitlements. The drawings go through it.
- `NSSupportsLiveActivities` in the app's Info.plist, when it starts Live Activities.

**Android:**

- A `TwilaWidget_<Name>` provider class for each home screen widget, with its `res/xml/twila_widget_<name>.xml` info.
- A `<receiver>` for each in the manifest.
- `res/values/twila_widgets.xml`, and `assets/twila-widgets.json` with each widget drawn with its defaults.

Ridge Bank's build has `TwilaWidget_Balance` on both phones and the Live Activity on iOS. `Transfer` is only a Live Activity, so it has no home screen widget.

### Signing on iOS

An App Group needs a paid Apple Developer team. The free personal team can't make one, so an app with widgets can't be signed with it for an iPhone. The simulator needs no signing. See [Building for iOS](/docs/ios#widgets-and-live-activities).

## Mistakes the checker catches

A view the phone can't draw in a widget is E0236. The fix shows a button's label as `Text`:

<<< @/snippets/e0236.txt

A parameter without a default is E0237:

<<< @/snippets/e0237.txt

`Widgets.update` and `LiveActivity.start` take a `widget`; anything else is E0238. Here the fix declares the component a widget, and E0237 then asks for its default:

<<< @/snippets/e0238.txt

`twila fix --all` applies all three. Run `twila explain E0236`, `E0237` or `E0238` for more.

## Test it

Tests stand in for the phone: nothing is sent, and you read what the phone would show.

<<< @/snippets/widget-test-api.twl

`widget(name, size:)` gives a widget's words as the app last drew them, joined with `, `. A planned entry counts once its time has come, so move the clock on with `wait(seconds:)`. `liveActivities()` gives each one showing as `Name: words`, read from its `.lockScreen` size.

Ridge Bank's balance follows money in, and hides with the app:

<<< @/snippets/examples/bank-widgets/test-balance.twl

A transfer shows on the lock screen until it goes:

<<< @/snippets/examples/bank-widgets/test-transfer.twl

```sh
twila test site/docs/snippets/standalone/roam.twl
```

```text
roam.twl
  ✓ the widget shows the plan, and a day less tomorrow (0 ms)
  ✓ an install shows on the lock screen until it's done (0 ms)
✓ 2 passed
```

Run it from a copy of `roam.twl` in an empty folder, since the snippets folder has a `twila.toml` of its own.

## Drive it

A [driven app](/docs/drive) answers the same questions. From `examples/bank`, sign in:

```sh
twila drive launch
twila drive type PIN 1234
twila drive tap "Sign in"
```

Then read the widget, hide the balance and read it again:

```sh
twila drive widget Balance
twila drive widget Balance medium
twila drive tap Hide
twila drive widget Balance
```

```text
Ridge, Total balance, GHS 15,740.55
Ridge, Total balance, GHS 15,740.55, 2 accounts
tapped Button #22 "Hide"
Ridge, Total balance, GHS ••••••
```

`widget` reads the small size unless you name another. Now send money and look at the lock screen while it goes:

```sh
twila drive tap Show
twila drive tap Send
twila drive tap "Ama Mensah"
twila drive type "Amount in GHS" 50
twila drive tap Review
twila drive tap "Send GHS 50.00"
twila drive liveActivities
```

```text
tapped Button #22 "Show"
tapped @QuickAction #29
tapped @PayeeRow #245
typed into TextField #275 "Amount in GHS"
tapped Button #279 "Review"
tapped Button #320 "Send GHS 50.00"
Transfer: Sending to Ama Mensah, GHS 50.00
```

Once the receipt shows, `liveActivities` prints nothing and `widget Balance` reads `Ridge, Total balance, GHS 15,690.05`. Over [MCP](/docs/mcp), the tools are `drive_widget` and `drive_live_activities`.

## Not yet

- **Configurable widgets.** The person can't pick what a widget shows, such as which account (iOS intents).
- **Buttons in a widget.** A tap opens the app; there are no buttons that act in place (iOS 17's App Intents).
- **Live Activities updated by push.** A Live Activity changes only while the app runs (no ActivityKit push tokens or FCM updates yet).
- **Your own fonts** in widgets, and **web pictures on Android**. iOS fetches web pictures when the app draws; Android leaves them out.
- **Fresher than the last draw.** A widget shows what the app last drew, or planned. Nothing runs when the phone shows it.

## What tests don't prove

Tests read the words. They don't show how a widget looks at each size, in dark mode, or in the Dynamic Island. Check those on both phones, with a `twila build`, before you ship: add the widget from the gallery, then draw it from the app.

<!-- TODO: Add screenshots of Ridge Bank's Balance widget (small and medium) on the home screen and the Transfer Live Activity on the lock screen and in the Dynamic Island, from a twila build on a phone. -->

**Next:** sell in the app with [In-app purchases, contacts and calendar](/docs/purchases).
