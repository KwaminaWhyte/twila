---
title: "Interfaces and generics"
description: "Contracts and reusable operations with checked types."
lastUpdated: 1796342400000
prev: {"text": "Async and threads", "link": "/docs/async"}
next: {"text": "Entities", "link": "/docs/entities"}
---

# Interfaces and generics

An interface names the fields and operations an algorithm needs. A generic function can then work with different types that provide that contract, while keeping the element type checked.

<<< @/snippets/priced.kn

## Read the constraint

`Priced` requires a `price` field of type `Money`. In `total<T: Priced>`, `T` is a type parameter constrained by that interface. `items` is a list of that same `T`, so every element has a price the function can sum.

The body can read `.price` because the constraint guarantees it. It cannot assume fields such as `name` or `id` unless the contract also provides them. The result is a `Money`, regardless of which qualifying item type the caller supplies.

## Conform without inheritance

Kente supports structural conformance: a type with the required members can satisfy the interface. An explicit declaration such as `type Product: Priced` can also state the intention. There is no inheritance hierarchy to extend.

Use an interface when several data types need the same operation. Keep its requirements as small as the operation needs. If the operation only ever uses one concrete model, a normal function taking that model may be clearer.

## Recognize generics in APIs

`List<T>` preserves its element type. `map` can transform it into a different list type. `res.json<Receipt>()` supplies `Receipt` explicitly so decoding knows which fields to validate.

Generics preserve relationships between types rather than turning values into untyped data. The checkout's `List<Product>` lets `cart.map(.id)` and `cart.sum(.price)` check their field access before the app runs. Continue with [entities](/docs/entities) for the difference between copied values and shared objects.
