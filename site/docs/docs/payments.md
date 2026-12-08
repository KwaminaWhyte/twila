---
title: "Card payments and the in-app browser"
description: "Take cards for real-world goods: a payment provider's hosted checkout with Browser.checkout, or Apple Pay and Google Pay with Pay.request. Browser.open shows any page over the app. Tested with willCheckout and willPay."
lastUpdated: 1796688000000
prev: {"text":"In-app purchases, contacts and calendar","link":"/docs/purchases"}
next: {"text":"Travel eSIMs","link":"/docs/esim"}
---

# Card payments and the in-app browser

Data bundles, tickets, deliveries and other real-world goods are paid by card, not through the App Store or Google Play. [`Store.buy`](/docs/purchases) is for digital goods only. Twila doesn't charge anything itself: your server charges through its payment provider (Stripe, Adyen, Paystack and the rest), and the app gets the card to it one of two ways (ADR-043).

| Call | Does |
| --- | --- |
| `await Browser.checkout(url, returnsTo: "shop://payment")` | Shows the provider's hosted checkout page. Gives the address it came back to, as a [`Link`](/docs/links), or `none` when the person closed it |
| `await Pay.available()` | `true` when the phone has Apple Pay or Google Pay with a card the app takes |
| `await Pay.request(total, label: "Twila shop")` | Shows the wallet's sheet. Gives a `WalletPayment` with a `token` for your server, `none` when closed, or a `PayError` |
| `await Browser.open(url)` | Shows any web page over the app, until the person closes it |

All four are built in: no import and no provider's SDK in the app.

## A whole example

The [Checkout example](/examples/checkout) pays three ways: mobile money through the shop's server, a card on the provider's page, and Apple Pay or Google Pay. Its server gives it a checkout page and charges wallet tokens:

<<< @/snippets/examples/checkout/server.twl

The wallet button shows only when `Pay.available()` says there's a wallet:

<<< @/snippets/examples/checkout/screen.twl

<<< @/snippets/examples/checkout/match.twl

## Pay on the provider's page

The server makes a checkout page for the order (Stripe Checkout, Paystack's, Adyen's) and tells the provider to send the person to an address in the app's scheme when they're done. The app shows that page in the phone's sign-in browser: ASWebAuthenticationSession on iOS, a Custom Tab on Android. The person types their card there, with their saved cards, and the address bar shows whose page it is.

<<< @/snippets/examples/checkout/pay-by-card.twl

- The sheet closes as soon as the page goes to any address in `returnsTo`'s scheme. `"shop://payment"` ends at `shop://payment/success?ref=r-456` and at `shop://payment/cancel` alike.
- It gives that address as a `Link`: read `path` and `query` to see how it went. No route in the app has to catch it.
- `none` means the person closed the sheet.
- `returnsTo` must be in the app's own scheme, `[app] scheme` in [twila.toml](/docs/app-configuration#the-app-table). An `https:` address, or a page that isn't `http` or `https`, stops the app with a message that says so.

Only trust the page's answer for what to show. Your server hears from the provider directly (a webhook) before it sends the goods.

## Pay with Apple Pay or Google Pay

<<< @/snippets/examples/checkout/pay-with-wallet.twl

The person approves the payment on the wallet's sheet with Face ID, a fingerprint or their PIN. Nothing is charged yet: the app sends `token` to your server, and the server charges it. The sheet says it's done once the token is here, so a card your server's provider declines shows in the app, not on the sheet.

| `WalletPayment` field | Is |
| --- | --- |
| `token` | The encrypted card for your provider. Apple Pay's is its payment data as JSON, which Stripe takes as `pk_token` and most providers take as it is. Google Pay's is what the gateway in `[pay.gateway]` made |
| `wallet` | `"applePay"`, `"googlePay"`, or `"test"` in tests |
| `card` | The card as the wallet shows it: `"Visa 4242"` |
| `network` | `"visa"`, `"mastercard"`, `"amex"` and so on |

`Pay.request` gives `none` when the person closed the sheet, and a `PayError` (with a `message` for a person) when the wallet couldn't take it: no card set up, a card it declined, or a `[pay]` table that doesn't fit this phone.

## Say who's paid in twila.toml

Apple Pay and Google Pay need to know the merchant. Put it in `[pay]`; Google Pay's tokenization goes in `[pay.gateway]`, as your provider's Google Pay docs give it:

<<< @/snippets/standalone/shop/twila.toml{toml}

| Key | Means |
| --- | --- |
| `merchant` | Apple Pay's merchant id, from your Apple developer account. Needed for iOS |
| `name` | Who the sheet says is paid. The app's name unless given |
| `country` | The merchant's country, as a two-letter code. Needed |
| `networks` | The cards taken: `visa`, `mastercard`, `amex` unless given |
| `google` | Google Pay's environment: `test` or `production` |
| `googleMerchant` | Google Pay's merchant id, for `production` |

`twila check` reads the table and says what's wrong with it, such as a key it doesn't know:

```text
error: twila.toml: line 8: `[pay]` has no `contry`: it takes merchant, name, country, networks, google and googleMerchant; Google Pay's gateway goes in `[pay.gateway]`
```

## What the builds add

Only apps that call `Pay` carry it. `twila build ios` compiles Apple Pay in and adds the Apple Pay capability with your `merchant`. `twila build android` adds Google Play services' wallet library and Google Pay's manifest switch, and warns when an App Bundle still uses Google Pay's `test` environment. A build of an app that calls `Pay` without what its platform needs (`[pay]`, `merchant` for iOS, `[pay.gateway]` for Android) stops and says what to add.

Real Apple Pay needs a paid Apple team, a merchant id, and your provider's payment processing certificate. Google Pay's `production` environment needs Google's approval. The dev hosts can't show the real Apple Pay sheet.

## Show a page over the app

`await Browser.open(url)` shows any web page over the app, in Safari's sheet on an iPhone and a Custom Tab on Android, and finishes when the person closes it. `Link.open(url)` leaves the app for the browser instead.

<<< @/snippets/standalone/help.twl

## The declarations

<<< @/snippets/browser-api.twl

<<< @/snippets/pay-api.twl

## Test it

No sheet or page opens in a test, on a phone too. A sheet or page the test didn't answer is closed.

<<< @/snippets/pay-test-api.twl

<<< @/snippets/pay-outcome.twl

`handedOff()` adds a line for each:

| Line | From |
| --- | --- |
| `checkout https://pay.example.com/c/abc` | `Browser.checkout` |
| `browsed https://ridge.example/fees` | `Browser.open` |
| `paid GHS 295.00 for Twila shop` | `Pay.request` with `.pass` |
| `tried to pay GHS 295.00 for Twila shop: cancel` | `Pay.request` with `.cancel`, `.decline` or `.unavailable` |

Checkout's tests pay on the page, close it, and pay with the wallet:

<<< @/snippets/examples/checkout/test-card.twl

<<< @/snippets/examples/checkout/test-wallet.twl

```sh
twila test examples/checkout.twl
```

```text
examples/checkout.twl
  ✓ paying shows a receipt (0 ms)
  ✓ a card paid on the checkout page comes back with its receipt (0 ms)
  ✓ closing or cancelling the checkout page goes back to the cart (0 ms)
  ✓ Apple Pay or Google Pay pays with the wallet's token (0 ms)
  ✓ a declined card says so, and a closed sheet changes nothing (0 ms)
  ✓ a wallet with no card set up says so (0 ms)
✓ 6 passed
```

## Drive it

```sh
twila drive launch checkout.twl
twila drive willCheckout "shop://payment/success?ref=r-456"
twila drive tap "Pay with card"
twila drive wait "Receipt r-456"
twila drive handedOff
```

From a copy of the Checkout example, `handedOff` then prints `checkout https://pay.example.com/c/abc`. `willPay <pass|cancel|decline|unavailable> [token]` and `willCheckout [url]` do what the test calls do, in a [driven app](/docs/drive). `willCheckout` with no address closes the pages. The web preview opens a checkout page in a new tab and asks where it came back to, and plays the wallet's sheet with a test card.

## What tests don't prove

Tests show the app's logic for each outcome, not that money moves. Before you ship, pay with a test card on your provider's real checkout page, on both phones, and check the page comes back to the app. Try Apple Pay and Google Pay with your provider's test setup, and check your server charges the token and hears the provider's webhook.

Not built in yet: Stripe's own PaymentSheet (use its hosted Checkout with `Browser.checkout`, or `Pay.request` and Stripe on the server), shipping address and contact fields on the wallet's sheet, recurring Apple Pay payments, an Apple Pay styled button, and a different gateway key per environment.

**Next:** install travel data with [Travel eSIMs](/docs/esim).
