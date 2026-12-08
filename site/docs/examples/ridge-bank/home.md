---
title: "Ridge Bank: Home and live updates"
description: Ridge Bank's four tabs, and the Home tab with a live feed of money coming in, offline banners, a feature flag and the accounts screen.
---

# Home and live updates

After sign-in, Ridge Bank shows four tabs: Home, Payments, Cards and Profile. Home shows the total balance, which updates the moment money comes in, four shortcuts, a spending chart and the latest activity. The accounts screen shows each account's number, its balance and a QR code to be paid into. It says so when the phone is offline, or when transfers are waiting to send.

**Files:** [`screens/main.twl`](%GITHUB%/blob/main/examples/bank/app/screens/main.twl), [`screens/home.twl`](%GITHUB%/blob/main/examples/bank/app/screens/home.twl), [`screens/accounts.twl`](%GITHUB%/blob/main/examples/bank/app/screens/accounts.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-home.webp" alt="Home: Welcome back, Efua; a dark balance card with GHS 15,740.55, Hide, 2 accounts and Live; Send, Airtime, Accounts and Forex; Spending with Week and Month; seven bars for the week's spending, Thursday tallest; and the tab bar." width="390" height="848" loading="lazy"><figcaption>Home. "Live" means the feed is connected.</figcaption></figure>
</div>

## The tabs

<<< @/snippets/examples/bank-home/tabs.twl

`Tabs` draws the platform's tab bar. Each `Tab` has a label, an icon and the view it shows.

- `selection: $app.tab` binds the selected tab to app state, so any screen can switch tabs by setting `app.tab`. Home's "Manage cards" button does `app.tab = 2`.
- There is no `stacks:`, so a screen opened from a tab, such as a receipt, a card or Send, covers the tab bar. Going back brings the bar back. The tabs hold the top-level screens and everything else opens over them.
- `badge:` shows a count on the Cards tab when a card is frozen; `none` shows no badge.

The icon names are SF Symbols; Android and the web show the matching Material icons. See [Tabs and icons](/docs/tabs-icons).

`Main` also follows a link that arrived before sign-in. See [Push and background](/examples/ridge-bank/push-background#links-that-open-a-receipt-or-a-card):

<<< @/snippets/examples/bank-home/main-appear.twl

## Home's state and the live feed

<<< @/snippets/examples/bank-home/state.twl

`HomeTab` is a `component` (a tab's content), with its own state. `picked` is the bar picked on the spending chart, if any. `derived total` adds up every account's balance.

In `on appear`, `api.events("/live", receive: ...)` opens a server-sent event stream. Each message runs the block. A `credit` event is decoded as a `Credit` and added. The stream reconnects by itself, and it closes when the screen that opened it goes away. See [Realtime and offline](/docs/realtime).

<<< @/snippets/examples/bank-home/credit.twl

The mock file plays one credit, 45 seconds after Home opens, so you can watch it arrive in the preview:

<<< @/snippets/examples/bank-home/live-mock.json

<<< @/snippets/examples/bank-home/live-label.twl

`liveLabel()` reads the stream's status: `live?.status` is `none` until the stream exists. `credited` passes the credit to the app's own `credited` (in `app.twl`, which adds it to the first account and the activity, once per reference) and shows a `toast`.

## The balance card

<<< @/snippets/examples/bank-home/balance.twl

The Hide button flips `app.hideBalance`, which is `stored state`, so the choice survives restarts. The same value hides the balances on the Accounts screen, and `app.drawBalance()` hides the home screen widget too; see [Widgets and Live Activities](/examples/ridge-bank/widgets). `plural(...)` picks "1 account" or "2 accounts", and other languages get their own forms; see [Localization](/examples/ridge-bank/localization).

## Offline and waiting banners

<<< @/snippets/examples/bank-home/banners.twl

`device.online()` and `http.queued()` are read in the view, so the banners come and go as they change. `http.queued()` counts writes made with `queue: true` that are waiting for the network: a transfer sent offline. See [Sending money](/examples/ridge-bank/send-money#send-and-its-four-outcomes).

## Shortcuts

<<< @/snippets/examples/bank-home/actions.twl

`QuickAction` is a small component in `components.twl` that runs its block on tap. `go Accounts() as .fullScreen` opens Accounts over everything, tab bar included. See [Choose how a screen is shown](/docs/navigation#choose-how-a-screen-is-shown).

The spending chart below them, with its budget ring, has a page of its own: [Spending chart, budget ring and QR codes](/examples/ridge-bank/charts).

## A frozen card, and a feature flag

<<< @/snippets/examples/bank-home/flags.twl

The first banner shows while any card is frozen, and its button switches to the Cards tab. The second shows only when the server turns on the `savingsGoals` flag. See [Analytics and flags](/docs/analytics-flags).

## The accounts screen

<<< @/snippets/examples/bank-home/accounts.twl

On a tablet or a phone turned on its side, `device.window().wide` is true and the grid shows two columns. **Copy** puts the number on the clipboard and says so with a toast. `says:` gives a screen reader a clearer label than "Copy". **Receive** shows a QR code to pay into that account; see [QR codes](/examples/ridge-bank/charts#a-qr-code-to-be-paid-into). See [Fit the screen](/docs/views#fit-the-screen-tablets-and-turned-phones) and [Accessibility](/docs/accessibility).

## The tests

<<< @/snippets/examples/bank-home/test-tabs.twl

<<< @/snippets/examples/bank-home/test-live.twl

`receive(_, from:, event:)` plays a message on the open event stream, as the server would. `goOffline()` and `goOnline()` change what `device.online()` says.

<<< @/snippets/examples/bank-home/test-flag.twl

<<< @/snippets/examples/bank-home/test-copy.twl

<<< @/snippets/examples/bank-home/test-wide.twl

Every account's button shows **Copy**, so the copy test taps the Savings one by its `says:`, what a screen reader calls it. `resize(width:, height:)` makes the window wide. Run them:

```sh
twila test examples/bank/app/screens/home.twl
```

```text
examples/bank/app/app.twl
  screens/home.twl
    ✓ the savings goals banner shows once its flag is on (2 ms)
    ✓ balances hide on Home (1 ms)
    ✓ money sent to you shows as it arrives (1 ms)
    ✓ offline, Home says so and the feed waits (2 ms)
    ✓ picking a bar on the spending chart shows that day (0 ms)
    ✓ a screen reader hears the spending chart, then each day (0 ms)
    ✓ the month shows how much of the budget is spent (0 ms)
    ✓ a screen reader hears each shortcut as a button (0 ms)
    ✓ Home in French: its words, a plural and money as the French write it (1 ms)
    ✓ Home in Arabic reads from the right (0 ms)
    ✓ English reads from the left (0 ms)
    ✓ the balance widget shows the total, and hides with it (1 ms)
✓ 12 passed
```

`screens/main.twl` has 4 more tests for the tabs, and `screens/accounts.twl` 4. The chart's tests are on [their own page](/examples/ridge-bank/charts#the-tests).

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Tabs`, `Tab`, `badge:` | `Main` | [Tabs and icons](/docs/tabs-icons) |
| `$app.tab` | Switching tabs from code | [Bindings](/docs/bindings#bind-app-state-and-one-field-of-one-item) |
| `api.events(...)` | The live feed | [Realtime and offline](/docs/realtime) |
| `device.online()`, `http.queued()` | Banners | [Realtime and offline](/docs/realtime) |
| `toast` | A credit arrives | [Views and layout](/docs/views#toasts) |
| `go ... as .fullScreen` | Accounts | [Navigation and screens](/docs/navigation) |
| `flags.enabled` | Savings goals | [Analytics and flags](/docs/analytics-flags) |
| `device.window().wide`, `Grid` | Accounts | [Views and layout](/docs/views#fit-the-screen-tablets-and-turned-phones) |
| `Clipboard.copy` | Copy | [Permissions and hand-offs](/docs/permissions) |
| `Chart`, `Progress(style: .ring)`, `QRCode` | Spending, the budget, Receive | [Charts, rings and QR codes](/docs/charts) |

## Things to try

1. **Watch a credit arrive.** Sign in in the preview and wait 45 seconds on Home: "Kwame Asante sent you GHS 50.00" shows and the balance goes up.
2. **Turn the flag on.** With the preview running, `twila drive flags savingsGoals=on` shows the savings banner. See [Driving an app](/docs/drive).
3. **Keep the bar under details.** Add `stacks: true` to `Tabs` and run `twila test examples/bank/app/screens/main.twl`: "a receipt covers the tab bar, as every screen past the tabs does" fails, because each tab now keeps its own stack with the bar under it. See [A stack per tab](/docs/tabs-icons#a-stack-per-tab).

## Full source

::: details screens/main.twl
<<< @/snippets/examples/full/bank/app/screens/main.twl
:::

::: details screens/home.twl
<<< @/snippets/examples/full/bank/app/screens/home.twl
:::

::: details screens/accounts.twl
<<< @/snippets/examples/full/bank/app/screens/accounts.twl
:::
