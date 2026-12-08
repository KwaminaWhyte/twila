---
title: "Tutorial: a market list"
description: "Build a shopping list in five steps: state, a list, saving, a second screen and a test."
lastUpdated: 1796601600000
prev: {"text":"Install and run","link":"/docs/quick-start"}
next: {"text":"Starter templates","link":"/docs/templates"}
---

# Tutorial: a market list

In this tutorial you build Market, a shopping list you can add to, tick off and keep between launches. It takes about twenty minutes.

**What you'll build:** a screen with a list of items, a count of what's left to get, a sheet for adding an item, and a test that uses the app like a person.

**What you'll learn:** `state`, `view`, handlers, bindings, `List`, components, `derived`, `stored state`, screens, `await go` and `test`.

You need the `twila` command from [Install and run](/docs/quick-start). Every step below is a whole program that passes `twila check`.

## 1. Show a screen

Make a folder with a file called `market.twl`:

<<< @/snippets/tutorial/step-1.twl

Run it in your browser and leave it running for the whole tutorial:

```sh
twila dev --web market.twl
```

`app Market` is the program. Its `view` describes what's on screen: a `Screen`, which gives the page a native title bar, holding one line of `Text`. `style: .muted` and `padding: 32` are arguments every view takes.

## 2. Add items

Replace the file with this and save:

<<< @/snippets/tutorial/step-2.twl

Type a name and tap **Add**. Here is what's new:

- `state items` and `state draft` are values this app owns. The view reads them, and updates when they change.
- `TextField("Add an item", text: $draft)` edits `draft`. The `$` makes a [binding](/docs/bindings): it lets the field write to a value it doesn't own.
- `enabled: !draft.trim().isEmpty` turns Add off while the field is blank.
- The block after `Button("Add", ...)` is a handler. It calls `add()`, a function declared on the app, which appends the item and clears the field.
- `if` and `for` work inside a view: the empty message shows only when there are no items, and each item gets a `Text`.

## 3. Tick items off

A name alone can't be ticked off. Give each item its own fields with a [type](/docs/types), and show the items in a native [`List`](/docs/lists):

<<< @/snippets/tutorial/step-3.twl

- `type Item` has an `id`, which gives each row a stable identity, and a `got` flag. Fields with `=` have defaults, so `Item(name: ...)` is all `add()` needs.
- `List($items) { $item in ItemRow($item) }` draws one row per item, and recycles rows as you scroll. `$item` is a binding to that one item.
- `component ItemRow(bind item: Item)` is a reusable piece of UI. `bind` means it can edit the item it's given, so ticking the `Checkbox` changes `got` in the app's list.
- `swipeToDelete: true` lets you swipe a row away.

## 4. Count and save

Two small changes make this useful in a market:

<<< @/snippets/tutorial/step-4.twl{8,10,13}

- `derived left = items.count { !it.got }` computes how many items are left. Twila recomputes it when `items` changes, so the subtitle `"{left} to get"` is always right. You never update it by hand.
- `stored state items` saves the list on the device, so it is still there after the app restarts. `draft` stays plain `state`, so the field starts empty each time.

## 5. Add a second screen

Adding items from a sheet leaves room for more fields, such as how many to buy. Once an app has more than one screen, give it a starting screen with `start`, and move the view into it:

<<< @/snippets/tutorial/step-5.twl

- `app Market` now holds only the saved list and `start Shopping()`. Screens read and bind app state as `app.items` and `$app.items`.
- `trailing:` puts an **Add** button at the end of the screen's bar.
- `screen NewItem returns Item` is a screen that hands an `Item` back. `presentation: .sheet` shows it from the bottom of the screen.
- `back with Item(...)` closes the sheet and hands the new item back.
- `await go NewItem()` opens the sheet and waits for it. The result is `Item?`, an [optional](/docs/optionals): `none` if the person closes the sheet without saving. `if let` runs its block only when there is an item.
- The `Slider` edits a `Float`, so `qty.round()` turns it into the whole number an `Item` needs.

## 6. Test it

Add a test to the end of the file:

<<< @/snippets/tutorial/final-test.twl

Run it:

```sh
twila test market.twl
```

`launch(Market())` starts a fresh copy of the app with empty storage. `tap` and `enter` find controls by the text a person sees, and `waitFor` waits up to five seconds for text to appear. Tapping the row's name ticks it off, so the count drops to 0.

## What you used

| Idea | Where | Read more |
| --- | --- | --- |
| `state`, `stored state`, `derived` | Steps 2 and 4 | [State](/docs/state), [Reactivity](/docs/reactivity) |
| `$` bindings and `bind` parameters | Steps 2 and 3 | [Bindings](/docs/bindings) |
| `type` with defaults | Step 3 | [Types](/docs/types) |
| `List` and components | Step 3 | [Lists](/docs/lists), [Views and layout](/docs/views) |
| Screens, `returns`, `await go` | Step 5 | [Navigation and screens](/docs/navigation) |
| `test` blocks | Step 6 | [Tests](/docs/tests) |

**Next:** run Market on a phone with `twila dev --android market.twl` or `twila dev --ios market.twl --simulator`, or start the guides with [Basics](/docs/basics).
