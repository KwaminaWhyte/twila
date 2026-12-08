---
title: "Functions"
description: "Parameters, named arguments, closures and key paths."
lastUpdated: 1796601600000
prev: {"text":"Optionals","link":"/docs/optionals"}
next: {"text":"Errors","link":"/docs/errors"}
---

# Functions

A function gives a piece of work a name, typed inputs and a typed result.

<<< @/snippets/standalone/functions.twl

`greet` takes a name and an optional flag and gives back a `String`, written after `->`.

## Call with names

The first argument may be positional. Every other argument is named: `greet(name, excited: loud)`. A reader can see what `true` means without opening the function. One rule, no exceptions.

A parameter with a default, such as `excited: Bool = false`, can be left out.

## The last expression is the result

`greet` has no `return`: the `if` is its last expression, so its value is the result. Use `return` to leave early, for example after a failure.

## Functions on an app or screen

A function declared inside an `app`, `screen` or `component` can read and change that instance's state and parameters, as `add()` does in the [tutorial](/docs/tutorial#_2-add-items). A function at the top of a file only sees what you pass it, which makes it easy to test and reuse.

## Closures

A closure is a function written inline: `{ x in x * 2 }`. With one parameter, `it` names it for you: `todos.filter { it.done }` keeps the done items.

When a closure is the last argument, it goes after the parentheses. That's why a button's handler follows the label: `Button("Save") { save() }`. Collection methods use the same rule: `scores.sorted { it }`.

A long chain can continue on the next line, starting with the dot: `.filter { ... }` on one line, `.map(.name)` on the next.

## Key paths

`.price` on its own is a key path: a short way to say "read the `price` field". `cart.map(.id)` gives the product IDs and `cart.sum(.price)` the total. Twila checks that the field exists on the list's element type.

## Function types

`fn(Todo) -> Bool` is the type of a function that takes a `Todo` and gives a `Bool`. `fn()` takes and gives nothing. A component can take one as a parameter, such as `onPick: fn(Int)`, and call it when something happens.

## Waiting and failing

`async` marks a function that can wait, and `! HttpError` marks one that can fail. The order is always `async -> T ! E`. Checkout's `pay` is both:

<<< @/snippets/pay-function.twl

Read [Errors](/docs/errors) and [Async and threads](/docs/async) for `try` and `await`.

**Next:** make failures part of the type with [Errors](/docs/errors).
