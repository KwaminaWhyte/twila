---
title: "Ridge Bank: Premium"
description: Ridge Premium, a monthly subscription bought in the app. The store's price, Subscribe, Restore purchases, a purchase approved later, and the receipt sent to the server to check.
---

# Premium

Ridge Premium is a monthly subscription sold through the App Store and Google Play. Someone without it sees an offer on Profile with the store's price, a **Subscribe** button and **Restore purchases**. With it, Profile shows a **Monthly statement** to share instead.

**Files:** [`screens/premium.twl`](%GITHUB%/blob/main/examples/bank/app/screens/premium.twl), parts of [`screens/profile.twl`](%GITHUB%/blob/main/examples/bank/app/screens/profile.twl), [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl) and [`model.twl`](%GITHUB%/blob/main/examples/bank/app/model.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-profile.webp" alt="The Profile tab: settings toggles, a warning that payment alerts need notifications with a Turn on button, Saved recipients and Exchange rates rows, and the Ridge Premium offer with Subscribe for GH₵25.00 a month." width="390" height="848" loading="lazy"><figcaption>Profile with the Premium offer. The price comes from the mock store.</figcaption></figure>
</div>

## The product

<<< @/snippets/examples/bank-premium/premium-id.twl

The app only names the product. Its price, period and description are set up in App Store Connect and the Play Console, and the app asks the store for them. In dev and tests, the mock file plays the store:

<<< @/snippets/examples/bank-premium/mocks.json

The `"native": "store.products"` entry answers `Store.products`. The `POST` to `/premium` is the bank's server accepting a receipt.

## Does this person have it?

`app.premium` is plain `state`, filled in from the store. At launch, in `app.twl`'s `on appear`:

<<< @/snippets/examples/bank-premium/entitlements.twl

`Store.entitlements()` lists what this person owns now. Profile then shows one thing or the other:

<<< @/snippets/examples/bank-premium/profile.twl

## The offer

<<< @/snippets/examples/bank-premium/offer.twl

`PremiumOffer` is a component with its own state. In `on appear` it asks the store for the product: `Store.products([premiumId])` gives a list, and `.first` the one product or `none`. With no product, for example where the store isn't available, it says Premium isn't on sale. The button's label uses the store's own price text, `p.price`, so it's always in the person's currency. `busy` disables both buttons while the store works.

## Subscribe

<<< @/snippets/examples/bank-premium/subscribe.twl

`Store.buy(p)` shows the store's own payment sheet and gives a result with one of four statuses, and `match` handles each:

| Status | Meaning | What the app does |
| --- | --- | --- |
| `.purchased` | Paid | Turns Premium on with the transaction |
| `.pending` | Waiting, for example for a parent's approval | Says it turns on once it's through |
| `.cancelled` | The person closed the sheet | Nothing |
| `.failed` | The store couldn't take the payment | Shows the store's message, or its own |

## Restore, and turn it on

<<< @/snippets/examples/bank-premium/restore.twl

**Restore purchases** finds a subscription bought before, on another phone or before reinstalling. `turnOn` is shared by both paths: set `app.premium`, show a toast, and send the receipt.

## A purchase that completes later

A pending purchase can be approved after the person has left the screen. The store tells the app, in `app.twl`:

<<< @/snippets/examples/bank-premium/on-purchase.twl

`on purchase(t)` runs for a purchase that completes outside `Store.buy`: a parent approved it, or a payment cleared.

## The server checks the receipt

<<< @/snippets/examples/bank-premium/send-receipt.twl

The app doesn't decide on its own that a payment is real. It sends the store's receipt (`t.receipt`: a signed transaction from Apple, a purchase token from Google) to the bank's server, which checks it with the store. `queue: true` keeps it for later if the phone is offline. See [Your server checks the receipt](/docs/purchases#your-server-checks-the-receipt).

## The tests

<<< @/snippets/examples/bank-premium/tests.twl

By default a test's purchase goes through. `willBuy(.pending)` or `willBuy(.failed)` sets how the next one answers. `completePurchase("ridge.premium.monthly")` approves a pending one, which runs `on purchase`. `handedOff()` records `bought ...` and `restored purchases`.

```sh
twila test examples/bank/app/screens/profile.twl
```

```text
examples/bank/app/app.twl
  screens/profile.twl
    ✓ help calls the bank and links to the fees (0 ms)
    ✓ payment alerts ask for notifications when they're off (0 ms)
    ✓ payment alerts said no to go to Settings (0 ms)
    ✓ no warning when notifications are on (0 ms)
    ✓ Profile opens the branches map (1 ms)
    ✓ sign out goes back to the PIN (1 ms)
    ✓ Ridge Premium is bought in the app and unlocks the statement (0 ms)
    ✓ a Premium purchase waiting for approval turns on when it's through (0 ms)
    ✓ a declined Premium payment says nothing was charged (0 ms)
    ✓ restore finds nothing to restore on a new account (0 ms)
✓ 10 passed
```

The other Profile tests cover calling the bank, the fees link and the notifications warning; see [Tests and snapshots](/examples/ridge-bank/tests#hand-offs).

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Store.products`, `Store.buy`, `Store.restore` | The offer | [In-app purchases](/docs/purchases#sell-in-the-app) |
| `Store.entitlements` | At launch | [In-app purchases](/docs/purchases#what-the-person-owns) |
| `on purchase(t)` | Approved later | [In-app purchases](/docs/purchases#purchases-that-complete-later) |
| `match` on the result | Subscribe | [Match](/docs/match) |
| `queue: true` | Sending the receipt | [Realtime and offline](/docs/realtime#writes-made-offline) |
| `"native"` mocks | The store's product | [Tests](/docs/tests#mock-requests-and-native-calls) |
| `willBuy`, `completePurchase` | Tests | [In-app purchases](/docs/purchases#test-it) |

## Things to try

1. **Change the price** in `mocks/bank.json` to `"GH₵30.00"`. The preview's button follows; the tests that tap "Subscribe for GH₵25.00 a month" now fail.
2. **Try each outcome in the preview.** With the preview running, `twila drive` can set how the store answers; see [Drive it](/docs/purchases#drive-it).
3. **Offer a yearly plan.** Add a second product id and a second entry in the mock's `result`, and show a button for each product `Store.products` returns.

## Full source

::: details screens/premium.twl
<<< @/snippets/examples/full/bank/app/screens/premium.twl
:::
