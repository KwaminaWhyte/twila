---
title: "Lists"
description: "Native lists for real app data."
lastUpdated: 1796342400000
prev: {"text": "Bindings", "link": "/docs/bindings"}
next: {"text": "Navigation and screens", "link": "/docs/navigation"}
---

# Lists

`List` displays a collection as recycled native rows. Use it for potentially long data sets instead of creating every row inside a `Column` and `Scroll`.

## Display and edit rows

Todos supplies bindings so each row can edit its own completion flag:

<<< @/snippets/todo-list.kn

The closure describes one row. It receives `$todo`, a connection to that item in the source collection. The row component accepts a `bind` parameter. `swipeToDelete: true` enables the list's deletion interaction.

When a row only displays information, pass the collection as a value. The checkout uses `List(cart) { item in ... }`; the row reads `item.name` and `item.price` without editing the cart.

## Refresh and swipe actions

A list's `refresh:` argument runs an async handler and keeps its native indicator visible until the handler returns. Await the load and handle failures in that handler; do not return before starting unrelated work if the indicator is meant to follow that work.

`swipeActions:` builds buttons from the current item. `swipeToDelete: true` adds a Delete action that writes through a bound collection. Android presents row actions in a menu, while iOS uses trailing swipe actions. The browser preview exposes action controls for development.

The [Payees walkthrough](/docs/platform-interactions#refresh-and-act-on-a-row) shows the exact source. Tests can call `refresh()` and select a row action through `swipe`; the [test guide](/docs/tests#test-search-refresh-and-row-actions) explains targeting and waits.

## Give items stable identity

Items with an `id` field are keyed automatically. Keep that ID when editing, sorting, saving or synchronizing the same record. A new ID represents a new item, even if its visible text is unchanged.

Todos creates its ID when constructing a new Todo, rather than while drawing a row. Notes retains IDs when turning an unsynced note into a synced note. Stable identity lets the list associate changes with the right row.

## Append and transform data

The Todo add handler appends a constructed value to its state collection:

<<< @/snippets/todo-add.kn

The blank draft then appears in the bound text field. `filter`, `map` and `sorted` return transformed collections; `append`, `remove` and `removeWhere` change a mutable collection. `first`, `last`, `get` and `find` return [optionals](/docs/optionals) when no item is available.

## Keep a chat anchored

The reference form `List(messages, anchor: .bottom) { m in Bubble(message: m) }` rests at the end without reversing item order. It opens at the last item and follows new messages only while the last item is at least partly visible.

Someone reading older messages stays in place when new ones arrive. Inserting older history above also preserves what is visible. `anchor` chooses the resting behavior; it is not an API for jumping to an arbitrary item.

Android uses `RecyclerView` and iOS uses `UICollectionView`. Test real scrolling on devices with representative row content and data volume; benchmark goals are recorded separately from individual device results.
