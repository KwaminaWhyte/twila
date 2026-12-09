A small checkout flow of three screens:

1. `Basket` says "Your basket" and has a "Checkout" button that opens `Payment`.
2. `Payment` says "Pay GHS 50" and has a "Pay now" button that opens `Done`.
3. `Done` says "Order placed" and has a "Back to shop" button.

"Back to shop" must return to the `Basket` that started the flow, closing `Payment` and `Done`, so going back from there doesn't land on them again.
