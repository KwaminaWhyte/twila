---
title: "Types"
description: "Declare the data your app works with."
lastUpdated: 1796342400000
prev: {"text": "Basics", "link": "/docs/basics"}
next: {"text": "Enums", "link": "/docs/enums"}
---

# Types

The supplied checkout example declares Product, PayRequest and Receipt types.

## In the supplied example

<<< @/snippets/checkout.kn

## IDs in stored records

`Id.new()` starts from a fresh seed on first use, so launches no longer repeat the same fixed sequence. The [Notes example](/examples#offline-first-notes) creates each record's ID once and keeps it while retrying uploads.

## Reference details

<!-- TODO: fill from docs/02-language.md §2 -->
