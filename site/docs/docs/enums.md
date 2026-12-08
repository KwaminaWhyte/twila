---
title: "Enums"
description: "A value that is one of several cases, each with its own data."
lastUpdated: 1796688000000
prev: {"text":"Types","link":"/docs/types"}
next: {"text":"Match","link":"/docs/match"}
---

# Enums

An `enum` is a value that is exactly one of a fixed set of cases, and each case can carry its own data.

<<< @/snippets/standalone/enums.twl

`Load` is idle, loading, loaded with a count, or failed with a message. The view shows something different for each case.

## Cases and their data

A case without parentheses carries nothing: `idle`, `loading`. A case with parentheses carries named data: `loaded(count: Int)`. You can't make a `loaded` without its count, and a `failed` always has its message.

Make a case with a leading dot when Twila knows the enum from context: `state load: Load = .idle`, then `load = .loaded(count: 3)`. The annotation `: Load` tells Twila which enum `.idle` belongs to.

## Why not booleans?

Separate flags such as `isLoading`, `hasError` and `errorMessage` can disagree: loading and failed at once, or failed with no message. One enum can't. The Checkout example models a payment this way:

<<< @/snippets/pay-status.twl

Paying by mobile money sets `.paying`, and waiting on the card or wallet sets `.confirming`; the result sets `.paid(receipt: receipt)` or `.failed(message: e.message)`. The receipt only exists when the payment went through.

## When to use an enum

| Use | When |
| --- | --- |
| `enum` | Loading states, steps in a flow, kinds of event: one situation at a time |
| [Optional](/docs/optionals) | The only question is whether a value is there |
| [`type`](/docs/types) | All the fields describe one record at once |

Enums can have methods too, written inside their braces.

**Next:** handle each case with [Match](/docs/match).
