---
title: "Example: Checkout"
description: Pay for a cart over HTTP. Typed errors, an async handler, an enum that drives the screen, a screen with parameters and a mock server.
---

# Checkout

A checkout screen for a two-item cart. Tap **Pay**, the app posts the cart to a payment server, and the screen moves through four states: ready, paying, paid with a receipt, or failed with a **Try again** button.

**Level:** next. **Files:** [`examples/checkout.kn`](%GITHUB%/blob/main/examples/checkout.kn) and [`examples/checkout.mocks.json`](%GITHUB%/blob/main/examples/checkout.mocks.json)

The payment URL is an example. Nothing here connects to a real payment provider: the mock file answers instead.

<div class="example-shots">
<figure class="example-shot"><img src="/examples/checkout.webp" alt="Checkout with Kente stole GHS 250.00, Shea butter GHS 45.00, Total GHS 295.00, a tick, Paid Receipt r-123 and a Done button." width="390" height="400" loading="lazy"><figcaption>After paying: the mock's receipt.</figcaption></figure>
</div>

## What you'll learn

- `use` to bring in standard library modules.
- An `enum` whose cases carry data, and `match` to show each one.
- A function that can fail, with its error in its type (`! HttpError`), and `try`, `await` and `catch`.
- An `async` button handler.
- A `screen` that takes parameters, and `start` to open it first.
- A mock file that answers HTTP requests while you develop and test.

## Run it

```sh
kente dev --web examples/checkout.kn
kente test examples/checkout.kn
```

```text
examples/checkout.kn
  ✓ paying shows a receipt (0 ms)
✓ 1 passed
```

You don't point anything at the mock file. `kente dev` and `kente test` load `checkout.mocks.json` because it sits beside `checkout.kn` with the same name. In the preview, the spinner shows for a second and a half (the mock's `delay`), then the receipt.

## Walk through the code

### Modules and types

<<< @/snippets/examples/checkout/types.kn

`use http` and `use money` bring in two standard library modules. `Money` is an amount that keeps its currency, and `format()` shows it as `GHS 250.00`. `Id` is an identifier. `PayRequest` is what the app sends; `Receipt` is what it gets back. See [Modules](/docs/modules) and [Time and money](/docs/time-money).

### The four states, as an enum

<<< @/snippets/examples/checkout/status.kn

`PayStatus` is always exactly one of these. Two cases carry data: a paid status has its receipt, a failed one its message. There's no way to be "paid" without a receipt. See [Enums](/docs/enums).

### A function that can fail

<<< @/snippets/examples/checkout/pay.kn

Read the signature: `pay` is `async` (it waits for the network), returns a `Receipt`, and can fail with an `HttpError` (the `!`). Inside, `try` passes any error up to the caller, and `await` waits without blocking the screen. `cart.map(.id)` and `cart.sum(.price)` use key paths to pick a field from each item. See [Errors](/docs/errors), [Async and threads](/docs/async) and [HTTP and JSON](/docs/http-json).

### Sample data and the start screen

<<< @/snippets/examples/checkout/start.kn

`sampleCart` is a constant at the top of the file. The app has no view of its own: `start Checkout(cart: sampleCart)` opens the `Checkout` screen first, with the cart as its parameter.

### The screen

<<< @/snippets/examples/checkout/screen.kn

A `screen` takes parameters like a function. It has its own `state status`, which starts `.idle`, and a `derived total`. When this screen is closed, its state goes with it. See [Navigation and screens](/docs/navigation).

### Show each state with `match`

<<< @/snippets/examples/checkout/match.kn

`match status` inside the view shows a different view for each case, and the checker makes sure every case is handled. `.paid(receipt)` takes the receipt out of the case so the text can show its `id`. `Button("Done") { back }` closes the screen. See [Match](/docs/match).

### Submit

<<< @/snippets/examples/checkout/submit.kn

The button's handler is `async`, so it can `await`. Setting `status = .paying` shows the spinner at once. `await pay(cart) catch e { ... }` handles the error here: it shows the failed state with the error's message and stops. Otherwise the receipt is shown.

### The mock and the test

<<< @/snippets/examples/full/checkout.mocks.json

<<< @/snippets/examples/checkout/test.kn

The mock answers the app's `POST` to `/pay` with a 200 and a receipt, after 1.5 seconds. The test taps **Pay**, sees the spinner's text, then waits for "Paid ✓". `launch(Checkout(cart: sampleCart))` starts at the screen itself, with its parameter. See [Work without a real server](/docs/http-json#work-without-a-real-server).

## Kente features it uses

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

## Things to try

1. **Make the payment fail.** In a copy of both files, change the mock's `"status": 200` to `402` and run the test. The `catch` shows the failed state, and the test, still waiting for "Paid ✓", prints it:

   ```text
   Banner #22 kind=.error message="HTTP 402: {\"id\":\"r-123\",\"total\":\"GHS 295.00\"}"
     Button #23 label="Try again"
   ```

2. **Forget a case.** Delete the `.failed(message) => ...` arm from the `match`. `kente check` won't let it through:

   ```text
   error[E0209]: this `match` doesn't handle `.failed`

       ┌─ checkout.kn:66:13
       │
    66 │       match status {
       │             ^^^^^^ 1 case not handled
       │
   help: add the missing cases
       │
    74 │         .failed(_) => fail("not handled yet")
       │
       = more: kente explain E0209
   ```

3. **Add an item.** Add a third `Product` to `sampleCart`. The total and the button's label update by themselves; the test now needs the new amount in `tap("Pay ... with MoMo")`.

Next, [Offline Notes](/examples/notes) keeps working when the server doesn't answer.

## Full source

<<< @/snippets/examples/full/checkout.kn
