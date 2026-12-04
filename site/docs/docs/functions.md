---
title: "Functions"
description: "Give reusable work a name."
lastUpdated: 1796342400000
prev: {"text": "Match", "link": "/docs/match"}
next: {"text": "Errors", "link": "/docs/errors"}
---

# Functions

A function gives a reusable operation a name. Parameters describe its inputs and the return type after `->` describes its result.

<<< @/snippets/greet.kn

## Arguments and results

Call a function from another function or an event handler. The first argument may be positional. Every later argument is named, so `greet("Kofi", excited: true)` shows what the boolean means. A parameter with a default can be omitted; here, leaving out `excited` uses `false`.

The final expression is the result. The `if` in `greet` produces one of two strings without a final `return`. Use `return` for an early exit, such as stopping an operation after a failure.

A function inside an app, screen or component can access that instance's parameters, state and other methods. A file-level function works with the values supplied to it. Moving reusable business logic into a file-level function makes its dependencies clear.

## Closures and collection operations

A closure is a small function value. `todos.filter { it.done }` passes a predicate: keep each item whose `done` is true. `it` names the single argument implicitly. An explicit name, as in `{ note in ... }`, helps when the body is longer.

A final closure argument can follow the call outside parentheses. This is why `Button("Save") { save() }` puts the event handler after the label. The same rule applies to collection operations.

A key path such as `.id` or `.price` reads one field. In the checkout, `cart.map(.id)` produces the request's IDs and `cart.sum(.price)` computes the total. The element type determines which fields are available.

## Work that waits or fails

`async` marks a function that can suspend. `! HttpError` declares a possible failure. These are separate parts of a signature: `async -> Receipt ! HttpError` returns a receipt asynchronously and may fail with an HTTP error. Read [errors](/docs/errors), then [async and threads](/docs/async), to call such a function correctly.
