---
title: "Ridge Bank: payments and activity"
description: The Payments tab, airtime with a sheet that hands back a saved recipient, saved recipients with swipe actions and search, and Activity with filters, month sections, pull to refresh and a context menu.
---

# Payments and activity

The Payments tab is a menu of services: send mobile money, buy airtime, manage saved recipients, see all activity. This page covers the last three. Sending has [its own page](/examples/ridge-bank/send-money).

**Files:** [`screens/payments.twl`](%GITHUB%/blob/main/examples/bank/app/screens/payments.twl), [`screens/activity.twl`](%GITHUB%/blob/main/examples/bank/app/screens/activity.twl), `TxnRow` in [`components.twl`](%GITHUB%/blob/main/examples/bank/app/components.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-payments.webp" alt="The Payments tab with a large title, Send money with Mobile money and Airtime rows, and Manage with Saved recipients and All activity rows." width="390" height="848" loading="lazy"><figcaption>The Payments tab.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-activity.webp" alt="Activity: a search field, All, Transfers, Cards and Bills, and payments grouped under December 2026, August 2026 and July 2026, with money in shown in green." width="390" height="848" loading="lazy"><figcaption>Activity, grouped by month.</figcaption></figure>
</div>

## The Payments tab

<<< @/snippets/examples/bank-payments/payments-tab.twl

`Screen(title:, bar: .large)` asks for the platform's large title. Each `ServiceRow` takes an icon, a title, a detail line and what to do on tap. `"{Payee.count} saved"` counts the saved recipients in the local database, and updates when one is added or removed. See [Shape the screen's bar](/docs/navigation#shape-the-screen-s-bar).

## Airtime, and a sheet that hands a value back

Airtime is a `screen` shown with `presentation: .modal`. It has a number, a network, an amount from a segmented picker, and a **Choose a saved number** button:

<<< @/snippets/examples/bank-payments/airtime.twl

`await go PickPayee()` opens a screen and waits for it to hand something back. The screen it opens:

<<< @/snippets/examples/bank-payments/pick-payee.twl

- `screen PickPayee returns Payee` says it hands back a `Payee`.
- `presentation: .sheet, expands: true` shows it as a sheet that can grow to full height.
- Tapping a row runs `back with p`, which closes the sheet and gives `p` to the waiting `await go`.
- Closing the sheet without picking gives `none`, so `if let p = ...` only fills the form when someone was picked.

`buy()` takes the money from Savings, adds the payment to activity, buzzes and shows a success banner. See [Hand a value back](/docs/navigation#hand-a-value-back) and [Choose how a screen is shown](/docs/navigation#choose-how-a-screen-is-shown).

## Saved recipients

<<< @/snippets/examples/bank-payments/payees.twl

- `search: $query` adds a search field to the bar, and `trailing:` puts an **Add** button there.
- `List(found(), swipeActions: { p in ... })` gives each row actions when swiped: **Send**, and **Delete** in red (`style: .destructive`).
- `Payee.remove(p)` deletes the record from the phone's database, and the list updates.
- `found()` filters by name in any case and sorts A to Z with `.sorted(by: { it.name })`.

See [Refresh and act on a row](/docs/platform-interactions#refresh-and-act-on-a-row) and [Local database](/docs/local-database).

## Activity

<<< @/snippets/examples/bank-payments/activity-view.twl

One `List` does four things here:

- `Picker(..., style: .segmented)` above it filters by kind.
- `search: $query` on the screen filters by text.
- `sections: { monthOf(it.date) }` groups rows under a heading per month. `monthOf` in `model.twl` gives text such as "July 2026".
- `refresh: { await reload() }` adds pull to refresh.

`transition: .fade` makes this screen fade in instead of sliding.

<<< @/snippets/examples/bank-payments/shown.twl

Both filters are plain code over `app.txns`: the kind first, then the text, which matches the party, the title or the reference.

<<< @/snippets/examples/bank-payments/reload.twl

Pulling down fetches `/transactions` and adds the ones the app doesn't have yet, matched by reference. Each goes in by date, so the list stays newest first even when the server sends an older payment late. A `toast` says how many came in. Offline, the subtitle says so instead.

## A row with a context menu

<<< @/snippets/examples/bank-payments/txn-row.twl

`TxnRow` is shared by Home and Activity. Tapping opens the receipt. Pressing and holding opens a `menu:` with **View receipt**, and **Send again** when the other party is a saved recipient (`Payee.find { ... }` gives one or `none`). Money in shows with a `+` in the success color. See [Context menus](/docs/platform-interactions#context-menus).

## The tests

<<< @/snippets/examples/bank-payments/test-payees.twl

`swipe("Yaw Darko", action: "Delete")` swipes a row and taps one of its actions. `sees(...)` is true while some text is on screen.

<<< @/snippets/examples/bank-payments/test-activity.twl

`enter("Bills", into: "Show")` picks a segment. `refresh()` pulls the list down. `menu("Mobile money", action: "Send again")` presses and holds a row and taps a menu button.

```sh
twila test examples/bank/app/screens/payments.twl
twila test examples/bank/app/screens/activity.twl
```

```text
examples/bank/app/app.twl
  screens/payments.twl
    ✓ saved recipients swipe to send or remove (0 ms)
    ✓ airtime comes off Savings with no fee (0 ms)
    ✓ airtime takes a saved recipient's number (0 ms)
    ✓ saved recipients search by name (0 ms)
    ✓ the bar's Add starts a new recipient (0 ms)
✓ 5 passed
examples/bank/app/app.twl
  screens/activity.twl
    ✓ activity searches, filters and refreshes (1 ms)
    ✓ a payment's menu sends to the same person again (0 ms)
✓ 2 passed
```

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `bar: .large`, `trailing:` | Payments, saved recipients | [Navigation and screens](/docs/navigation#shape-the-screen-s-bar) |
| `presentation: .modal`, `.sheet` | Airtime, the picker | [Navigation and screens](/docs/navigation#choose-how-a-screen-is-shown) |
| `returns`, `await go`, `back with` | Picking a recipient | [Navigation and screens](/docs/navigation#hand-a-value-back) |
| `search:`, `swipeActions:`, `refresh:`, `menu:` | Lists | [Search, refresh and input](/docs/platform-interactions) |
| `sections:` | Months | [Lists](/docs/lists#sections) |
| Segmented `Picker` | Filters, airtime | [Search, refresh and input](/docs/platform-interactions#segments-and-menus) |
| `Payee.remove`, `Payee.count` | Records | [Local database](/docs/local-database) |
| `toast` | After a refresh | [Views and layout](/docs/views#toasts) |

## Things to try

1. **Add a filter.** Add `"Airtime"` to the Show picker's options and a matching case in `shown()`.
2. **Stop sorting.** Remove `.sorted(by: { it.name })` from `found()`, and run `twila test examples/bank/app/screens/payments.twl`. Does any test notice? What test would?
3. **Refresh in the preview.** Open Activity in `twila dev --web examples/bank` and tap **Refresh** above the list (the browser's stand-in for pulling down): "Internet" from the mock arrives with a "1 new payment" toast.

## Full source

::: details screens/payments.twl
<<< @/snippets/examples/full/bank/app/screens/payments.twl
:::

::: details screens/activity.twl
<<< @/snippets/examples/full/bank/app/screens/activity.twl
:::
