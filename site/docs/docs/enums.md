---
title: "Enums"
description: "Represent a choice, including its data."
lastUpdated: 1796342400000
prev: {"text": "Types", "link": "/docs/types"}
next: {"text": "Optionals", "link": "/docs/optionals"}
---

# Enums

An `enum` describes a value that is exactly one of several cases. Cases can carry different data. This keeps a payment's receipt attached to a successful payment and its message attached to a failed payment.

<<< @/snippets/pay-status.kn

## Cases and payloads

`idle` and `paying` have no payload. `paid` requires a `Receipt`; `failed` requires a `String` named `message`. You cannot construct a paid status without its receipt.

The checkout declares `state status: PayStatus = .idle`. The annotation tells the compiler which enum `.idle` belongs to. Later, `.paid(receipt: receipt)` constructs a successful status with its data. The leading dot uses the enum type expected at that location.

This replaces several booleans that could contradict each other. There is no combination where the same status is both paying and failed. Choose a case when the situation changes, and let the view respond to it.

## Drive the UI from the status

The checkout begins at idle. Submitting sets paying before the request, then sets either paid or failed when it completes. The [match guide](/docs/match) shows how each case selects its own UI and makes its payload available inside that branch.

Use an enum for loading states, navigation choices and domain events. Use an [optional](/docs/optionals) when the only distinction is a value being present or absent. Use a [type](/docs/types) when all fields describe one record at the same time.
