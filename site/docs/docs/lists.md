---
title: "Lists"
description: "Long collections as native, recycled rows."
lastUpdated: 1796688000000
prev: {"text":"Bindings","link":"/docs/bindings"}
next: {"text":"Articles from HTML","link":"/docs/rich-text"}
---

# Lists

`List` shows a collection as native rows that are reused as you scroll, so only the rows near the screen exist at once.

<<< @/snippets/todo-list.twl

The block describes one row. `$todos` gives each row a binding to its item, so `TodoRow` can tick it off, and `swipeToDelete: true` lets the person swipe a row away. On Android a `List` is a `RecyclerView`; on iOS a `UICollectionView`.

## Show or edit

Pass the collection as a binding, `List($todos)`, when rows edit their items or rows can be deleted. Pass it as a value, `List(cart) { item in ... }`, when rows only show data, as Checkout does.

For a short, fixed set of views, `for` inside a `Column` is fine. Use `List` for data that can grow.

## Give a list room

A list is as tall as the room it's given, not as tall as its rows, since it only builds the rows that show.

- Straight in a `Screen`, it fills the rest of the screen.
- In a component that's straight in a `Screen`, it does the same: a component lays out as if its view were written where it's used, so one holding a list, a `Spacer` or a `grow:` view fills the column it's in.
- A `Column` hugs what's in it, so a list in a plain `Column` gets no room and shows nothing. Give the column `grow: 1`, or the list a `height:`.

```twl
Screen(title: "Payees") {
  Column(grow: 1) {
    Text("Recent")
    List(["Ama", "Kofi"]) { n in Text(n) }
  }
}
```

Headless tests lay a list out the same way, so they catch the mistake before a phone does. Without `grow: 1` above, a `waitFor` on a row fails and says why under the screen it printed:

```text
    note: List #6 is 0 points tall, so a phone shows none of its rows: a list is as tall as the room it's given. Put it straight in a `Screen`, or give it (or what holds it) `grow: 1` or a `height:`
```

## Keep each row's identity

Items with an `id` field are keyed by it automatically. Keep that ID when you edit, sort, save or sync an item: a new ID is a new row, even if its text is the same. Make the ID when you create the item, as Todos does in `Todo(title: ...)`, never while drawing a row.

## Change the collection

<<< @/snippets/todo-add.twl

| To | Use |
| --- | --- |
| Add an item | `append(item)`, `insert(item, at: i)` |
| Add another list's items | `items += page.items`; `a + b` is a new list of both |
| Remove items | `remove(at: i)`, `removeWhere { ... }`, `clear()` |
| Make a new list | `filter { ... }`, `map { ... }`, `sorted { ... }`, `flatMap { ... }`, `unique()` |
| Find one item | `first`, `last`, `get(i)`, `find { ... }`, `min(by: .price)`, `max(by: .price)`, all [optionals](/docs/optionals) |
| Find where an item is | `indexOf(item)`, an `Int?` |
| Ask a question | `count`, `isEmpty`, `contains(item)`, `any { ... }`, `all { ... }`, `count { ... }` |
| Add up a field | `sum(.price)`, or `reduce(0) { total, x in ... }` for anything else |

`filter`, `map`, `sorted`, `flatMap` and `unique` return new lists; `append`, `insert` and the ways to remove change the list in place. The [standard library reference](/docs/standard-library#list) has every signature.

## Refresh and swipe actions

`refresh:` adds pull to refresh, and `swipeActions:` gives each row its own buttons. Both are covered, with the Payees example, in [Search, refresh and input](/docs/platform-interactions#refresh-and-act-on-a-row).

## Load more at the end

`more:` loads the next page when the person nears the end of the list (ADR-041). Paged APIs, such as Laravel's `{data, meta: {current_page, last_page}}`, need nothing more:

<<< @/snippets/examples/news/stories.twl

<<< @/snippets/examples/news/next.twl

- The phone runs `more` when one of the last three rows shows (the web preview, when the end comes within 300 pixels). A spinner shows under the rows while it runs, and a screen reader hears "Loading more".
- It never runs twice at once, so a fast scroll doesn't load a page twice.
- `stories += p.data` adds the page's stories to the end of the list.
- While a search has results, `found` shows in a plain `List` instead; see [Search as you type](/examples/news#search-as-you-type).
- The app decides when there's no next page. `next()` returns at once once `page` reaches `last`, so reaching the end again does nothing.
- It works with `refresh:`, `sections:` and `columns:`. `reload()` above starts again from the first page.

A test reaches the end with `scrollToEnd()`, which runs the showing list's `more`, and fails if no list on the screen has one:

<<< @/snippets/examples/news/test-more.twl

`twila drive scrollToEnd` does the same in a [driven app](/docs/drive); on a phone it scrolls the real list to its last row, so the phone's own trigger runs. There's no "load earlier" at the top yet. The whole app is the [News example](/examples/news).

## Sections

`sections:` groups rows under titles. It takes a function from an item to a `String` title. Each run of consecutive rows with the same title is one section. The title shows above its rows and stays pinned at the top while they scroll under it, on iOS, Android and the web preview.

<<< @/snippets/standalone/sections.twl

- The list doesn't sort. Sort the items first, so each title's rows sit together. Two runs with the same title make two sections.
- Tests see section titles like any text: `payments.waitFor(text: "August 2026")`.

Bank's Activity screen groups payments by month the same way, with `monthOf` in `model.twl` giving titles like "July 2026":

<<< @/snippets/bank-activity-sections.twl

## Grids

`columns:` lays rows side by side, `gap:` apart. It makes a gallery that only builds what's on screen, however many items there are:

<<< @/snippets/standalone/gallery.twl

- Rows are built only as they show, like any `List`.
- Each cell is a column's width. `aspectRatio: 1` makes square photos.
- With `sections:`, each section starts a new row under its pinned title.
- `Grid` is for a few views written out. Use `List(items, columns: 3)` for data that can grow.
- It works on iOS, Android and the web preview.

## Keep a chat at the bottom

`List(messages, anchor: .bottom) { m in Bubble(message: m) }` rests at the end, for chats and logs:

- It opens at the last item. Items keep their order, oldest first.
- A new item scrolls into view only while the person is at the end. Someone reading older messages stays where they are.
- Older items loaded above don't move what's on screen.

`anchor:` only says where the list rests. To go to an item, use `at:`.

## Open at an item, or go to one

`at:` takes a binding to a row's place in the list, from 0. The list opens there. Set it, and the list scrolls until that row is first; as the person scrolls, it holds the first row showing. This list of days opens at today, names the month on screen and comes back with a button:

<<< @/snippets/standalone/days.twl

A test scrolls with `scrollTo(row:)`, and `twila drive scrollTo 100` does the same in a [driven app](/docs/drive). `padding:` on a `List` is room around its rows: they scroll through it. `bleed: true` runs a list at the screen's edge on under the status bar and home indicator; see [To the screen's edge](/docs/views#to-the-screen-s-edge).

**Next:** show an article's HTML with [Articles from HTML](/docs/rich-text).
