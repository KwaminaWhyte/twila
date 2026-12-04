---
title: "Reactivity"
description: "Update the views that read a value."
lastUpdated: 1796342400000
prev: {"text": "Theming and dark mode", "link": "/docs/theming"}
next: {"text": "State and stored state", "link": "/docs/state"}
---

# Reactivity

Reactive state connects application data to the view that reads it. You write the current description of the UI; Kente determines the updates needed when that data changes.

## Trace one event

In Todos, the text field writes to `$draft` and the Add button calls `add()`. The handler appends a new Todo and clears the draft. The list gains a row, the field becomes empty and the subtitle's count changes.

The count is defined once:

<<< @/snippets/todo-state.kn

`left` is derived from `todos`, so it is recomputed when that input changes. Editing only `draft` does not change the number of unfinished tasks. The app does not maintain a second mutable counter or manually keep two values synchronized.

## Read dependencies where they are displayed

A state read in a view identifies the spot that depends on it. Release compilation builds update plans for those reads. Changing a count can update its text without reconstructing unrelated controls. Conditional branches and lists also carry dependencies so their relevant subtrees can change.

This does not mean a complete screen is never built: initial mounting, crash recovery and hot reload still need broader work. The optimization concerns ordinary state changes during interaction.

## Keep the drawing path pure

A view describes controls and reads values. Changing state while drawing is E0411. Put mutations in event handlers, lifecycle handlers or methods called by those handlers.

A button's trailing block is an event handler even though it is written inside the view. Its body runs on activation. By contrast, an expression used to compute the button's label is evaluated while describing the view and must not mutate state.

Changes made during an event are applied together at the end of that event. Use `derived` for computed data, [bindings](/docs/bindings) for child edits, and [`state`](/docs/state) for the values your screen owns. This keeps the source of each visible change clear.
