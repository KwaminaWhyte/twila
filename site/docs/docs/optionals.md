---
title: "Optionals"
description: "A value that may be missing, without null."
lastUpdated: 1796601600000
prev: {"text":"Match","link":"/docs/match"}
next: {"text":"Functions","link":"/docs/functions"}
---

# Optionals

`T?` is a value that may be a `T` or may be missing, and Twila makes you check before you use it. There is no null; the missing value is `none`.

<<< @/snippets/standalone/optionals.twl

Ama's email is lowercased; Kofi has none, so `reach` falls back to a sentence. `find` may find nobody, so the button checks with `if let` before using the result.

## Give a fallback with `??`

`a ?? b` is `a` when it's there and `b` when it's `none`. The fallback must have the same type: `c.email ?? "No email"` is a `String`. Use it when the rest of the code needs a value either way, and pick a fallback that means something. An empty string or a zero that hides a missing value is a bug waiting to happen.

## Unwrap with `if let`

`if let kofi = people.find { ... } { ... }` runs the block only when there is a value, and inside it `kofi` is a plain `Contact`. The new name exists only inside the block. Use `if let` when there's work to do only for a real value. With a pattern instead of a name, `if let .loaded(items) = load`, it takes one case of an enum; see [One case with `if let`](/docs/match#one-case-with-if-let).

## Read a field or call a method with `?.`

`user.home?.city` reads `city` when `home` is there and gives `none` when it isn't, so the whole expression is a `String?`. Finish it with `??` or `if let`.

Methods work the same way: `c.email?.lowercase()` calls `lowercase()` on the email when there is one, and gives `none` when there isn't. That's what `reach` does above.

## Check for `none`

`c.email == none` is `true` when the email is missing, and `c.email != none` when it's there. Use it for a yes or no answer; use `if let` when you also need the value.

## Where optionals come from

| Gives an optional | Why |
| --- | --- |
| A field declared `T?` | The data may not have it |
| `list.first`, `list.last` | The list may be empty |
| `list.get(i)`, `list.find { ... }` | There may be no such item |
| `map[key]`, `map.get(key)` | The key may be missing |
| `await go Picker()` | The person may close the screen without choosing |

`list[i]` is different: it doesn't give an optional, and an index outside the list stops the program. Use `get` when you aren't sure.

An optional means "might not be there". When something can go wrong and you need to know why, use an [error](/docs/errors) instead.

**Next:** give reusable work a name with [Functions](/docs/functions).
