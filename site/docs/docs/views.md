---
title: "Views and layout"
description: "Compose screens from native views."
lastUpdated: 1796342400000
prev: {"text": "Modules", "link": "/docs/modules"}
next: {"text": "Built-in views", "link": "/docs/built-in-views"}
---

# Views and layout

A `view` describes the controls that should exist for the current state. Compose small native controls into rows, columns and reusable components. Event handlers attached to those controls perform changes.

## Build a form row

<<< @/snippets/todo-input.kn

`Row` places children next to each other. `gap: 8` adds spacing between them and `padding: 16` adds room around the row's content. `grow: 1` lets the text field take remaining space so the Add button can keep its natural size.

`text: $draft` connects editing to state. `enabled:` is an ordinary expression: an empty or whitespace-only draft disables Add. The trailing button block runs `add()` when activated; it does not run while the view is being described.

## Choose a container

| Container | Use it for |
| --- | --- |
| `Column` | Children arranged vertically |
| `Row` | Children arranged horizontally |
| `Stack` | Children layered over each other |
| `Grid` | A grid with a chosen number of columns |
| `Scroll` | Scrollable content composed from ordinary views |
| `List` | A collection of repeated, recycled rows |
| `Spacer` | Flexible space between siblings |
| `Screen` | A page with a native navigation bar and title |

`align` controls cross-axis alignment and `justify` distributes space along the layout's main axis. `width` and `height` set dimensions; `grow` shares available room. `padding` and `gap` work on containers without adding separate spacer views everywhere.

## Show only the relevant content

Use `if` inside a view for conditions and [`match`](/docs/match) for enum cases. Todos shows an empty-state message when there are no items, then replaces it with a list once an item exists. A branch describes a subtree of controls and may change when its inputs change.

Use `component` for a reusable fragment, such as `TodoRow`, and `screen` for a navigable page. Components have typed parameters and can receive bindings when they need to edit a parent's data. See [bindings](/docs/bindings) and [navigation](/docs/navigation).

## Add platform interactions

Use the view's arguments for behavior supplied by the platform: `Screen(search:)`, `List(refresh:, swipeActions:)`, `Picker(style:)`, `Scroll(axis:, paging:)` and `TextField(keyboard:, secure:)`. They use the same state and bindings as ordinary controls, rather than requiring a separate gesture or search framework.

See [Platform interactions](/docs/platform-interactions) for the Payees example and the difference between choosing an input mode and validating its text.

## Style with shared tokens

Common style arguments include `color`, `background`, `radius`, `border`, `shadow` and `style`. Theme tokens such as `.title` and `.primary` keep typography and semantic colors consistent. See [theming](/docs/theming) before hard-coding styles across many views.

Native apps use platform controls. The browser preview is a development host; check both Android and iOS for platform appearance and interaction before shipping.
