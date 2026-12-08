---
title: "Bindings"
description: "Let a control or component edit a value it doesn't own."
lastUpdated: 1796601600000
prev: {"text":"Reactivity","link":"/docs/reactivity"}
next: {"text":"Lists","link":"/docs/lists"}
---

# Bindings

A [binding](/docs/glossary#binding), written `$name`, lets a control or component change a value that someone else owns.

<<< @/snippets/todo-input.twl

`text: $draft` gives the text field a place to write what's typed. Each key press updates `draft`, and `enabled:` reads the new value. Without the `$`, `TextField` would get a copy of the text and couldn't change it; Twila reports E0401.

## Controls that take a binding

| Control | Binds |
| --- | --- |
| `TextField`, `TextArea` | `text: $name`, a `String` |
| `Toggle` | `on: $flag`, a `Bool` |
| `Checkbox` | `checked: $flag`, a `Bool` |
| `Slider` | `value: $amount`, a `Float` |
| `Stepper` | `value: $count`, an `Int` |
| `Picker` | `selection: $choice`, one of its `options` |
| `DatePicker` | `date: $day`, a `Date`, also for `shows: .time` |
| `Screen` | `search: $query`, the search field's `String` |
| `Tabs` | `selection: $tab`, the tab showing, from 0 |
| `Sheet`, `Alert` | `isPresented: $showing`, a `Bool` |

## Edit an item in a list

Give `List` a binding to the collection, and each row gets a binding to its item:

<<< @/snippets/todo-list.twl

`$todo` is a binding to one to-do inside `todos`. `TodoRow` declares that it edits its caller's to-do with `bind`:

<<< @/snippets/todo-row.twl

`$todo.done` narrows the binding to one field. Ticking the checkbox changes that field in the app's list: `left` recomputes, and because `todos` is stored state, the change is saved. `TodoRow` doesn't need to know any of that.

A plain parameter, without `bind`, is read-only. Use one when a component only shows data. To let a parent react to an action, pass a function instead, such as `onPick: fn(Int)`.

## Bind app state and one field of one item

A binding names a place: a state value, then fields and list indexes. Ridge Bank's Profile tab binds app settings from inside a screen:

<<< @/snippets/bank-app-bindings.twl

Its card screen binds one field of one card:

<<< @/snippets/bank-card-bindings.twl

`i` comes from the screen's loop over the matching cards. Toggling changes `frozen` on that one card in `app.cards`. The index must be in range; resolve the item before you build its control.

## What can't be bound

Only a writable place can be bound: `state`, `stored state`, their fields and items, and `bind` parameters. A `derived` value, a function result or a plain parameter can't; that's E0402. A binding doesn't make data persistent either: whether a change is saved depends on how its owner declared it.

**Next:** show long collections with [Lists](/docs/lists).
