---
title: "Interfaces and generics"
description: "One function for every type that has what it needs."
lastUpdated: 1796601600000
prev: {"text":"Async and threads","link":"/docs/async"}
next: {"text":"Entities","link":"/docs/entities"}
---

# Interfaces and generics

An `interface` names the fields and functions some code needs, so one generic function can work with every type that has them.

<<< @/snippets/standalone/interfaces.twl

`total` adds up the prices of any list whose items have a `price`. It works for products and for fees.

## Read the constraint

`fn total<T: Priced>(items: List<T>)` says: `T` stands for some type, and that type must fit `Priced`. Inside, `total` can read `.price` and nothing else, because that's all `Priced` promises. The result is always a `Money`.

## Fit an interface

A type fits an interface when it has what the interface asks for. `Fee` fits `Priced` without saying so. `type Product: Priced` says it on purpose, so the checker reports it at the declaration if `Product` ever loses its price (E0211).

There is no inheritance: no base classes, no overriding. Keep an interface as small as the code that uses it. If only one type will ever use a function, take that type directly instead.

## Generics you already use

`List<T>` keeps the type of its items, so `List<Product>` knows each item has a `name`. `res.json<Receipt>()` tells decoding which type to build and check. `cart.map(.id)` turns a `List<Product>` into a `List<Id>`, checked before the app runs.

**Next:** see when shared, changing objects make sense in [Entities](/docs/entities).
