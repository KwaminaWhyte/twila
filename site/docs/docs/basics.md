---
title: "Basics"
description: "Values, text, numbers, collections and loops."
lastUpdated: 1796601600000
prev: {"text":"Starter templates","link":"/docs/templates"}
next: {"text":"Types","link":"/docs/types"}
---

# Basics

This page covers the everyday parts of the language: values, numbers, text, collections and loops.

<<< @/snippets/standalone/basics.twl

`summary` adds up a list with a loop, finds the best score with `max()`, and builds a sentence from the result. The app shows it, and the button adds a game.

## Files and statements

A `.twl` file holds declarations: types, functions, an app, screens, components and tests. Braces group code; indentation is only for reading. Put one statement on each line, with no semicolons. `//` starts a comment, and `///` documents the declaration below it.

## Values

| Write | For |
| --- | --- |
| `let name = "Ama"` | A value that never changes |
| `var total = 0` | A local value that changes, such as a running total |
| `state count = 0` | A value the UI shows; see [State](/docs/state) |

`let` and `var` live inside a function or handler. A `var` is not reactive: changing it doesn't update the screen. Use `state` for that.

Twila works out types for you: `"Ama"` is a `String`, `0` an `Int`. Write a type after a colon when you want to, as in `let ratio: Float = 0.75`. Always write types on function parameters and results.

## Numbers

`Int` is a 64-bit whole number and `Float` a 64-bit decimal. A number literal fits the type it's given, so `let x: Float = 2` is fine. A variable never converts by itself: write `taps.toFloat()` or `ratio.round()`. Integer overflow stops the program, as a bug would. Long numbers can use underscores: `1_000_000`.

Operators: `+ - * / %`, comparisons `== != < > <= >=`, and `&& || !` for conditions. Comparisons don't chain: write `a < b && b < c`.

## Text

Put any expression inside `{ }` in a string: `"{scores.count} games"`. Three double quotes (`"""`) start and end a multi-line string, and Twila removes the indentation its lines share.

`String` has `count`, `isEmpty`, `trim()`, `lowercase()`, `uppercase()`, `contains`, `startsWith`, `split` and `replacing`. See the [standard library](/docs/standard-library#string).

## Collections and loops

| Write | Is |
| --- | --- |
| `[1, 2, 3]` | A `List<Int>` |
| `["a": 1, "b": 2]` | A `Map<String, Int>` |
| `[]`, `[:]` | An empty list, an empty map |
| `1..10` | A range including 10 |
| `0..<n` | A range stopping before `n` |

A range of whole numbers works as the list of them: `(1..12).map { "Month {it}" }`, `(1..100).filter { it % 7 == 0 }`. `contains` works on any range: `(0.0..1.0).contains(x)`. See [Range](/docs/standard-library#range).

An empty collection needs its type written once: `state items: List<String> = []`.

`for x in xs { }` visits each item and `while cond { }` repeats. `break` leaves a loop and `continue` skips to the next turn.

A `for` with two names gives more than the item. Over a list, `for i, name in names` gives each place, counting from 0, and its item. Over a map, `for fruit, count in counts` gives each key and its value. Call what you don't use `_`: `for _ in 0..<3` runs three times.

<<< @/snippets/standalone/loops.twl

Write the two names without brackets: `for (i, x) in items` is [E0134](/docs/error-index#habits-from-other-languages), with a fix that removes them. A set or a range has no places or keys to give, so two names over one is E0201.

`list[i]` with an index outside the list stops the program. When an index might be missing, use `list.get(i)`, which gives an [optional](/docs/optionals). `map[key]` gives an optional too.

Lists do the common jobs themselves, so you write fewer loops: `scores.max()` is the biggest, `names.indexOf("Esi")` where it is, `orders.reduce(0) { sum, o in sum + o.total }` a total, and `tags.unique()` each tag once. See [List](/docs/standard-library#list).

## Keywords

These words are the language's own, so a value, function or parameter can't take one as its name:

`app` `screen` `component` `game` `test` `type` `enum` `entity` `interface` `theme` `fn` `let` `var` `state` `stored` `derived` `view` `on` `use` `pub` `extern` `if` `else` `match` `for` `in` `while` `break` `continue` `return` `try` `catch` `async` `await` `background` `go` `replace` `back` `fail` `true` `false` `none` `it` `self`

`let back = ...` is E0126, with a fix that renames it `back_`. A field of a `type` may still be called `type` or `state`, read as `card.type`. Words such as `start`, `bind`, `secure`, `throw` and `to` mean something only in one place, so they stay free as names.

**Next:** describe your own data with [Types](/docs/types).
