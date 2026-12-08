---
title: "Reactivity"
description: "How a change reaches the views that read it."
lastUpdated: 1796601600000
prev: {"text":"State and stored state","link":"/docs/state"}
next: {"text":"Bindings","link":"/docs/bindings"}
---

# Reactivity

When state changes, Twila updates exactly the views that read it; you never update the screen yourself.

<<< @/snippets/standalone/reactivity.twl

Drag the slider. `people` changes, so `share` is recomputed, and the two texts that read them update. The bill's text doesn't read either, so it is left alone.

## The rules

1. **Reading state in a view subscribes that spot.** `Text("People: {people.round()}")` updates when `people` changes, and only then.
2. **`derived` values recompute when their inputs change.** `share` reads `bill` and `people`, so changing either recomputes it. Nothing else does.
3. **Views describe; they never change state.** `count += 1` inside a view, outside a handler, is E0411: "views can't change state while drawing".
4. **Changes happen in handlers**, such as a button's block or `on appear`, and are applied together when the handler ends.

## Why it's fast

The compiler works out these updates ahead of time. Changing a count updates its text without rebuilding the controls around it, and an `if` or `for` updates only the part that changed. There's no virtual DOM to compare. The first draw of a screen, a hot reload and crash recovery still build the whole screen.

## Trace one tap

In Todos, typing writes `draft` through its [binding](/docs/bindings). Tapping Add runs `add()`, which appends a to-do and clears `draft`. When the handler ends, the list gains a row, the field empties, and `left` recomputes, so the subtitle's count changes. Three updates, and none of them written by hand.

To animate an update instead of applying it at once, make the change inside [`animate`](/docs/animation).

**Next:** let controls and components edit state with [Bindings](/docs/bindings).
