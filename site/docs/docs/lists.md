---
title: "Lists"
description: "Long collections as native, recycled rows."
lastUpdated: 1796601600000
prev: {"text":"Bindings","link":"/docs/bindings"}
next: {"text":"Navigation and screens","link":"/docs/navigation"}
---

# Lists

`List` shows a collection as native rows that are reused as you scroll, so only the rows near the screen exist at once.

<<< @/snippets/todo-list.kn

The block describes one row. `$todos` gives each row a binding to its item, so `TodoRow` can tick it off, and `swipeToDelete: true` lets the person swipe a row away. On Android a `List` is a `RecyclerView`; on iOS a `UICollectionView`.

## Show or edit

Pass the collection as a binding, `List($todos)`, when rows edit their items or rows can be deleted. Pass it as a value, `List(cart) { item in ... }`, when rows only show data, as Checkout does.

For a short, fixed set of views, `for` inside a `Column` is fine. Use `List` for data that can grow.

## Keep each row's identity

Items with an `id` field are keyed by it automatically. Keep that ID when you edit, sort, save or sync an item: a new ID is a new row, even if its text is the same. Make the ID when you create the item, as Todos does in `Todo(title: ...)`, never while drawing a row.

## Change the collection

<<< @/snippets/todo-add.kn

| To | Use |
| --- | --- |
| Add an item | `append(item)`, `insert(item, at: i)` |
| Remove items | `remove(at: i)`, `removeWhere { ... }`, `clear()` |
| Make a new list | `filter { ... }`, `map { ... }`, `sorted { ... }` |
| Find one item | `first`, `last`, `get(i)`, `find { ... }`, all [optionals](/docs/optionals) |
| Ask a question | `count`, `isEmpty`, `contains(item)`, `any { ... }`, `all { ... }`, `count { ... }` |
| Add up a field | `sum(.price)` |

`filter`, `map` and `sorted` return new lists; the others change the list in place. The [standard library reference](/docs/standard-library#list) has every signature.

## Refresh and swipe actions

`refresh:` adds pull to refresh, and `swipeActions:` gives each row its own buttons. Both are covered, with the Payees example, in [Search, refresh and input](/docs/platform-interactions#refresh-and-act-on-a-row).

## Keep a chat at the bottom

`List(messages, anchor: .bottom) { m in Bubble(message: m) }` rests at the end, for chats and logs:

- It opens at the last item. Items keep their order, oldest first.
- A new item scrolls into view only while the person is at the end. Someone reading older messages stays where they are.
- Older items loaded above don't move what's on screen.

`anchor:` only says where the list rests; it can't jump to an item.

**Next:** move between screens with [Navigation and screens](/docs/navigation).
