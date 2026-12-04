---
title: "Navigation and screens"
description: "Structure an app into screens."
lastUpdated: 1796342400000
prev: {"text": "Lists", "link": "/docs/lists"}
next: {"text": "Theming and dark mode", "link": "/docs/theming"}
---

# Navigation and screens

An `app` is the root of a running program. It can declare its own view, as Counter does, or choose a starting screen. A `screen` is a navigable instance with typed parameters, its own state and lifecycle.

## Choose a starting screen

The checkout example creates sample data and starts a checkout with it:

<<< @/snippets/shop-start.kn

The corresponding declaration is `screen Checkout(cart: List<Product>)`. Supplying `cart:` is checked just like supplying a function argument. Inside that screen, `cart` is available to the view and methods, and `derived total = cart.sum(.price)` computes the displayed total.

The capitalized `Screen(title: "Checkout")` inside its view is a native UI container. It draws the navigation bar; it is distinct from the lowercase `screen` declaration that owns the page's data and behavior.

## Move through the stack

| Operation | Effect |
| --- | --- |
| `go Checkout(cart: cart)` | Push a new screen with its parameters |
| `replace GameOver(score: 3)` | Swap the current screen for another |
| `back` | Pop the current screen |
| `back to Menu` | Pop back to a screen of that kind |

These forms come from the language reference. Choose `go` when returning to the previous screen should remain possible, and `replace` when the current step has finished and should leave the stack. The checkout's paid branch uses `Button("Done") { back }` to return to its caller.

## Put search on the screen

`Screen(search: $query)` adds the platform search field to the screen's structure. Its string binding keeps the query with the screen instance. The field updates the query, while your view or data functions decide which records to show.

Tests address it as `Search`. See [Platform interactions](/docs/platform-interactions) for search, segmented selection and native input behavior.

## Keep state with the right owner

State declared inside a screen belongs to that screen instance. Screen tasks are cancelled when the instance leaves, preventing late responses from writing to a page that is no longer present. Use `on appear` for work tied to that lifetime and [async](/docs/async) operations for waiting.

State declared on `app` can be read from screens through `app.name`, such as `app.best` for a shared high score. Use [`stored state`](/docs/state) when it also needs to survive a process restart. Passing data as a screen parameter keeps a destination's required inputs explicit.
