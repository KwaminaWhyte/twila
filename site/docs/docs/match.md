---
title: "Match"
description: "Handle every case of an enum, or take text apart."
lastUpdated: 1796688000000
prev: {"text":"Enums","link":"/docs/enums"}
next: {"text":"Optionals","link":"/docs/optionals"}
---

# Match

`match` picks a branch for a value, and for an enum it makes you handle every case. This is the match in the Checkout example's view:

<<< @/snippets/pay-match.twl

Each arm is a pattern, `=>`, and what to do. `.idle` shows the three ways to pay, and `.paying` and `.confirming` a spinner each. An arm can be a whole view, like the `Column` of buttons. `.paid(receipt)` takes the receipt out of the case so the arm can show `receipt.id`; `.failed(message)` does the same with the message.

## Cover every case

Leave a case out and `twila check` reports E0209, lists the missing cases and offers to add them. So when you add a case to an enum, the checker shows you every `match` that needs a new arm.

- Several patterns can share an arm: `.idle, .loading => Spinner()`.
- `_` matches everything not listed yet. Use it when the remaining cases all mean the same thing; new cases will fall into it silently.
- Payload names bind by position, so `.failed(msg)` works too. Write the label to be explicit: `.failed(message: msg)`.

Each arm goes on its own line, with no comma between arms. For two cases in a short expression, an `if` often reads better: `if phase == .focus { "Focus" } else { "Break" }`.

## One case with `if let`

When only one case matters, `if let` takes a pattern, the same as a `match` arm, and skips the rest:

<<< @/snippets/standalone/iflet.twl

- `if let .loaded(items) = load { ... }` runs its block only when `load` is `.loaded`, with `items` taken out of it. `else` runs for every other case, and you can leave it out.
- It's the same as a `match` with that one arm and `_` for the rest, so nothing needs listing.
- A text pattern works too: `if let "card/{last4}" = link` binds `last4` to what follows `card/`, so `card/9967` gives `"9967"`. See [Match text with a pattern](#match-text-with-a-pattern).
- `if let name = value` with a plain name still unwraps an [optional](/docs/optionals).

## Arms with several lines

An arm with more than one statement takes braces, like the `"card/{last4}"` arm in the next section. In a view, an arm describes views; change state in handlers, not in the arm. In a function, an arm can do work or give a value.

## Match text with a pattern

`match` works on text too. A pattern in quotes matches that text, and each `{name}` in it takes what's there, as a new `String` for that arm. Ridge Bank routes the links that open it this way:

<<< @/snippets/bank-follow-link.twl

- `"card/{last4}"` matches `card/9967` and binds `last4` to `"9967"`.
- Each name takes at least one character, so `card/` alone falls through to `_`.
- Two names need text between them, as in `"pay/{who}/{amount}"`. Two names side by side, or anything but a new name inside the braces, is [E0131](/docs/e0131).
- Text has no fixed list of cases, so a `match` on text always needs a `_` arm. Without one the checker reports E0209.

[Links](/docs/links) explains where these paths come from.

**Next:** handle values that may be missing with [Optionals](/docs/optionals).
