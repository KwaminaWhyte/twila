---
title: "Example: Checkout"
description: Pay for a cart three ways. Mobile money over HTTP with typed errors, a card on the provider's hosted checkout page, and Apple Pay or Google Pay, with an enum that drives the screen and a mock server.
---

# Checkout

A checkout screen for a two-item cart, with three ways to pay. **Pay with MoMo** posts the cart to the shop's server and waits for the person to approve it on their phone. **Pay with card** opens the payment provider's checkout page. **Pay with Apple Pay or Google Pay** shows the wallet's sheet, when the phone has one. The screen moves through five states: ready, paying, confirming, paid with a receipt, or failed with a **Try again** button.

**Level:** next. **Files:** [`examples/checkout.twl`](%GITHUB%/blob/main/examples/checkout.twl) and [`examples/checkout.mocks.json`](%GITHUB%/blob/main/examples/checkout.mocks.json)

The payment URLs are examples. Nothing here connects to a real payment provider: the mock file answers the shop's server, and tests stand in for the checkout page and the wallet.

<div class="example-shots">
<figure class="example-shot"><img src="/examples/checkout.webp" alt="Checkout with Twila stole GHS 250.00, Shea butter GHS 45.00, Total GHS 295.00, a tick, Paid Receipt r-123 and a Done button." width="390" height="848" loading="lazy"><figcaption>After paying: the mock's receipt. Taken before the card and wallet buttons were added.</figcaption></figure>
</div>

## What you'll learn

- `use` to bring in standard library modules.
- An `enum` whose cases carry data, and `match` to show each one.
- A function that can fail, with its error in its type (`! HttpError`), and `try`, `await` and `catch`.
- An `async` button handler.
- A `screen` that takes parameters, and `start` to open it first.
- A mock file that answers HTTP requests while you develop and test.
- `Browser.checkout` for a provider's hosted checkout page, and `Pay.request` for Apple Pay and Google Pay.
- `willCheckout` and `willPay`, which stand in for the page and the wallet in tests.

## Run it

```sh
twila dev --web examples/checkout.twl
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

You don't point anything at the mock file. `twila dev` and `twila test` load `checkout.mocks.json` because it sits beside `checkout.twl` with the same name. In the preview, **Pay with MoMo** shows the spinner for a second and a half (the mock's `delay`), then the receipt. **Pay with card** opens the checkout page in a new tab and asks where it came back to.

## Walk through the code

### Modules and types

<<< @/snippets/examples/checkout/types.twl

`use http` and `use money` bring in two standard library modules. `Money` is an amount that keeps its currency, and `format()` shows it as `GHS 250.00`. `Id` is an identifier. `PayRequest` is what the app sends; `Receipt` is what it gets back. See [Modules](/docs/modules) and [Time and money](/docs/time-money).

<<< @/snippets/examples/checkout/wallet-types.twl

`CheckoutPage` is the provider's page the shop's server makes for this order. `WalletCharge` sends a wallet's token to the server to charge.

### The five states, as an enum

<<< @/snippets/examples/checkout/status.twl

`PayStatus` is always exactly one of these. `paying` waits for mobile money; `confirming` waits for the card page or the shop's server. Two cases carry data: a paid status has its receipt, a failed one its message. There's no way to be "paid" without a receipt. See [Enums](/docs/enums).

### A function that can fail

<<< @/snippets/examples/checkout/pay.twl

Read the signature: `pay` is `async` (it waits for the network), returns a `Receipt`, and can fail with an `HttpError` (the `!`). Inside, `try` passes any error up to the caller, and `await` waits without blocking the screen. `cart.map(.id)` and `cart.sum(.price)` use key paths to pick a field from each item. See [Errors](/docs/errors), [Async and threads](/docs/async) and [HTTP and JSON](/docs/http-json).

<<< @/snippets/examples/checkout/server.twl

The other two calls to the shop's server have the same shape: `checkoutPage` asks for the provider's page for this cart, and `charge` sends a wallet's token to be charged.

### Sample data and the start screen

<<< @/snippets/examples/checkout/start.twl

`sampleCart` is a constant at the top of the file. The app has no view of its own: `start Checkout(cart: sampleCart)` opens the `Checkout` screen first, with the cart as its parameter.

### The screen

<<< @/snippets/examples/checkout/screen.twl

A `screen` takes parameters like a function. It has its own `state status`, which starts `.idle`, and a `derived total`. When this screen is closed, its state goes with it. See [Navigation and screens](/docs/navigation). `on appear` asks `Pay.available()` whether the phone has Apple Pay or Google Pay with a card, so the wallet button only shows when it can work.

### Show each state with `match`

<<< @/snippets/examples/checkout/match.twl

`match status` inside the view shows a different view for each case, and the checker makes sure every case is handled. `.idle` shows the three buttons in a `Column`. `.paid(receipt)` takes the receipt out of the case so the text can show its `id`. `Button("Done") { back }` closes the screen, and **Try again** goes back to `.idle`. See [Match](/docs/match).

### Submit

<<< @/snippets/examples/checkout/submit.twl

The button's handler is `async`, so it can `await`. Setting `status = .paying` shows the spinner at once. `await pay(cart) catch e { ... }` handles the error here: it shows the failed state with the error's message and stops. Otherwise the receipt is shown.

### Pay on the provider's page

<<< @/snippets/examples/checkout/pay-by-card.twl

The shop's server makes the page and gives its address. `Browser.checkout` shows it in the phone's sign-in browser, where the person types their card. When the page sends them to any `shop://payment...` address, the sheet closes and gives that address as a `Link`. `path` says how it went and `query["ref"]` is the receipt. Closing the sheet gives `none`, and a cancel on the page comes back as `payment/cancel`: both go back to the cart with no error. See [Pay on the provider's page](/docs/payments#pay-on-the-provider-s-page).

### Pay with Apple Pay or Google Pay

<<< @/snippets/examples/checkout/pay-with-wallet.twl

`Pay.request` shows the wallet's sheet for the total. The person approves it, and the app gets a `WalletPayment`, or `none` if they closed the sheet. Nothing is charged until the shop's server charges `p.token`. A card the wallet declines is a `PayError`, shown like any other failure. A real app also needs `[pay]` in its `twila.toml`; see [Say who's paid](/docs/payments#say-who-s-paid-in-twila-toml).

### The mock and the test

<<< @/snippets/examples/full/checkout.mocks.json

<<< @/snippets/examples/checkout/test.twl

The mock answers the app's `POST` to `/pay` with a 200 and a receipt after 1.5 seconds, `/checkout` with the page's address, and `/charge` with another receipt. The first test taps **Pay**, sees the spinner's text, then waits for "Paid ✓". `launch(Checkout(cart: sampleCart))` starts at the screen itself, with its parameter. See [Work without a real server](/docs/http-json#work-without-a-real-server).

<<< @/snippets/examples/checkout/test-card.twl

No page opens in a test. `willCheckout(returning:)` says where the page comes back to; without it, the person closes it. `handedOff()` shows the page the app opened.

<<< @/snippets/examples/checkout/test-wallet.twl

`willPay` says how the wallet's sheet turns out: `.pass` with a token, `.decline`, `.cancel`, or `.unavailable`, which also makes `Pay.available()` false. See [Card payments: test it](/docs/payments#test-it).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `use` | `http`, `money` | [Modules](/docs/modules) |
| `Money` | Prices and the total | [Time and money](/docs/time-money) |
| `enum` with data | `PayStatus` | [Enums](/docs/enums) |
| `match` in a view | The pay area | [Match](/docs/match) |
| Typed errors, `try`, `catch` | `pay` and `submit` | [Errors](/docs/errors) |
| `async` and `await` | The request and the handler | [Async and threads](/docs/async) |
| `http.post`, `json<T>()` | Sending the cart | [HTTP and JSON](/docs/http-json) |
| `screen` with parameters, `start`, `back` | `Checkout` | [Navigation and screens](/docs/navigation) |
| Mocks | `checkout.mocks.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |
| `Browser.checkout`, `Pay.available`, `Pay.request` | Card and wallet | [Card payments](/docs/payments) |
| `willCheckout`, `willPay`, `handedOff` | Tests | [Card payments](/docs/payments#test-it) |

## Things to try

1. **Make the payment fail.** In a copy of both files, change the first mock's `"status": 200` to `402` and run the tests. The `catch` shows the failed state, and the first test, still waiting for "Paid ✓", prints the screen. The banner shows a sentence for the status, not the server's JSON (a body like `{"error": "Card declined"}` would be shown instead). It ends with:

   ```text
   Banner #24 kind=.error message="The request wasn't accepted."
     Button #25 label="Try again"
   ```

2. **Forget a case.** Delete the `.failed(message) => ...` arm from the `match`. `twila check` won't let it through:

   ```text
   error[E0209]: this `match` doesn't handle `.failed`

        ┌─ checkout.twl:96:13
        │
     96 │       match status {
        │             ^^^^^^ 1 case not handled
        │
   help: add the missing cases
        │
    111 │         .failed(_) => fail("not handled yet")
        │
        = more: twila explain E0209
   ```

3. **Add an item.** Add a third `Product` to `sampleCart`. The total and the button's label update by themselves. Two tests now fail: the first needs the new amount in `tap("Pay ... with MoMo")`, and the wallet test the new amount in `paid GHS ... for Twila shop`.

Next, [Offline Notes](/examples/notes) keeps working when the server doesn't answer.

## Full source

<<< @/snippets/examples/full/checkout.twl
