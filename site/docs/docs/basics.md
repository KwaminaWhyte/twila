---
title: "Basics"
description: "Files, values and the shape of an app."
lastUpdated: 1796342400000
prev: {"text": "Key ideas", "link": "/docs/key-ideas"}
next: {"text": "Types", "link": "/docs/types"}
---

# Basics

A `.kn` file can contain data declarations, functions and an app. Braces group statements; indentation is for readability. Put one statement on each line without a semicolon. `//` starts a comment and `///` documents the declaration below it.

## Declare a value

These statements belong inside a function or handler; a mutable `var` is not allowed at file scope.

<<< @/snippets/basics.kn

`let` keeps a value fixed after initialization. Use `var` for a local value that changes, such as an accumulator in a loop. Use [`state`](/docs/state) for changing data that the UI must observe. Changing an ordinary local variable does not make it reactive.

The compiler infers `name` as `String` and `taps` as `Int`. A colon gives an explicit type, as in `ratio: Float`. Type annotations are especially useful at boundaries: function parameters, return values and component parameters.

## Numbers, text and conditions

`Int` is a 64-bit whole number; `Float` is a 64-bit floating-point number. Numeric literals adapt to an expected type, so `let x: Float = 2` is valid. A variable does not convert silently: use `taps.toFloat()` or `ratio.round()` when changing number kinds. Integer overflow traps as a programming bug.

Strings interpolate expressions inside `{...}`. Triple quotes delimit a multi-line string and remove shared indentation. `Bool` values are `true` and `false`. Use `==` for equality, `&&` and `||` for conditions, and `!` to negate one. Comparisons do not chain.

## Collections and loops

`[1, 2, 3]` is a list, `["a": 1, "b": 2]` is a map, and `[]` and `[:]` are their empty forms. An annotation such as `List<Todo>` tells the compiler what an empty collection will hold.

Use `for x in xs` to visit a collection or `while cond` to repeat while a condition holds. `break` exits a loop and `continue` skips to its next iteration. The range `1..10` includes 10; `0..<n` stops before `n`.

Indexing a list with `list[i]` requires an in-range index and traps otherwise. Prefer `list.get(i)` when an index may be missing; it returns an [optional](/docs/optionals). A map lookup also returns an optional.

## Read a small app

<<< @/snippets/counter.kn

`app` declares the root, `state` holds the count, and `view` describes its controls. `Text` reads the count. The button's trailing block is an event handler that increments it; Kente updates the label after that event. Continue with [types](/docs/types) to describe your own data.
