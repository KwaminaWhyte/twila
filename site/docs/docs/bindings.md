---
title: "Bindings"
description: "Connect controls to changing values."
lastUpdated: 1796342400000
prev: {"text": "Platform interactions", "link": "/docs/platform-interactions"}
next: {"text": "Lists", "link": "/docs/lists"}
---

# Bindings

A binding lets a child control read and write a value owned elsewhere. Prefix a mutable state value with `$` to pass that connection instead of a snapshot of its current value.

## Connect a text field

<<< @/snippets/todo-input.kn

`text: $draft` gives the text field a place to store edits. Typing updates `draft`; the enabled expression then observes that updated text. An ordinary read such as `Text(draft)` displays the current value but cannot edit it.

Use bindings for editable values. Use ordinary parameters for content a component only needs to display, and function parameters for explicit actions that a parent should handle.

## Edit an item in its owner's list

<<< @/snippets/todo-list.kn

`$todos` binds the source collection. `$todo` is a binding to the current item, and `TodoRow($todo)` passes it to a component with a `bind` parameter:

<<< @/snippets/todo-row.kn

`bind todo: Todo` is the component's contract: it edits a Todo belonging to its caller. `$todo.done` narrows that connection to one boolean field. The checkbox writes through it, so the parent list changes. `Text` reads the same field to decide whether to strike through the title.

This matters because `Todo` is a value type. Passing a plain `todo` to a display-only component would not grant permission to mutate the parent's copy.

## Bind search and selection

`Screen(search: $query)` gives the screen's native search field access to a string state value. Changing the search updates that string; filtering remains app logic. Tests and the driver name this field `Search`.

A segmented picker uses the same `selection` binding as a menu picker. Changing its style changes presentation, while the selected value remains in the owner. See [Platform interactions](/docs/platform-interactions#bind-search-and-input) for the source excerpt.

## Follow the change back to its owner

In Todos, changing the checkbox updates the list item, recomputes the derived number of unfinished tasks and schedules persistence because `todos` is stored state. The component does not need to know how that list is stored.

The binding must point to writable data of the expected type. A computed expression or a `derived` result is not an editable state location. Keep view construction free of mutations; writes occur through control events or other handlers. See [reactivity](/docs/reactivity) for when updates become visible.
