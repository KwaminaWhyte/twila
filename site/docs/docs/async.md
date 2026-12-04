---
title: "Async and threads"
description: "Tasks follow the life of their screen."
lastUpdated: 1796342400000
prev: {"text": "Errors", "link": "/docs/errors"}
next: {"text": "Interfaces and generics", "link": "/docs/interfaces"}
---

# Async and threads

Use `async` and `await` for asynchronous work. Tasks are tied to their screen. `background { }` is the only way onto another thread, so data races are impossible.

## In the supplied example

<<< @/snippets/checkout.kn

## Reference details

<!-- TODO: fill from docs/02-language.md §8 -->
