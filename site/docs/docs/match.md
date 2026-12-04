---
title: "Match"
description: "Handle every case of an enum."
lastUpdated: 1796342400000
prev: {"text": "Optionals", "link": "/docs/optionals"}
next: {"text": "Functions", "link": "/docs/functions"}
---

# Match

`match` chooses a branch based on a value. When matching an enum, every possible case must be covered. This makes it useful for UI states: adding a new status forces the places displaying it to consider that status too.

## Render a payment state

This is the match inside the checkout view:

<<< @/snippets/pay-match.kn

Each arm has a pattern, `=>`, and an expression or block. `.idle` renders the payment button; `.paying` renders a spinner. `.paid(receipt)` binds the receipt for that arm, where the text reads `receipt.id`. `.failed(message)` binds the failure message and offers a retry.

Payload names in patterns are local bindings. They can differ from the declaration's field names because the default binding is positional. A labelled pattern such as `.failed(message: msg)` makes that relationship explicit.

## Cover every outcome

Omitting a case produces a compiler error that identifies the missing cases. Several patterns can share an arm, as in `.idle, .loading =>`. `_` covers anything not explicitly listed.

For a small enum representing UI state, listing each case makes future changes visible during checking. A wildcard is useful when the remaining cases intentionally have the same meaning, but it also means new cases will use that fallback without prompting a new arm.

A multi-statement arm uses braces. A match in a view describes controls; changes to state belong in the buttons' handlers. An ordinary match in a function can perform work or produce a result. Continue with [functions](/docs/functions) for expression results and early returns.
