---
title: "Errors"
description: "Make failures visible in the type."
lastUpdated: 1796342400000
prev: {"text": "Functions", "link": "/docs/functions"}
next: {"text": "Async and threads", "link": "/docs/async"}
---

# Errors

Typed errors use `!`. The compiler makes you handle failures with `try` and `catch`.

## A payment can fail

In the checkout sample, `! HttpError` declares the failure, and `catch` updates the screen when payment fails.

## Compiler diagnostics

Use `kente explain E0204` for an explanation. See the [error index](/docs/error-index).

## In the supplied example

<<< @/snippets/checkout.kn

## Reference details

<!-- TODO: fill from docs/02-language.md §7 -->
