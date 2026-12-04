---
title: "Platform interactions"
description: "Search, refresh, swipe actions, paging and native input options."
lastUpdated: 1796342400000
prev: {"text": "Built-in views", "link": "/docs/built-in-views"}
next: {"text": "Bindings", "link": "/docs/bindings"}
---

# Platform interactions

Search, refresh, swipe actions, segmented pickers, paging and keyboard choices are arguments on the views that own them. This keeps the behavior with the control and lets each host use its platform implementation. These features are available in Android, iOS and the browser preview.

## Bind search and input

This excerpt comes from the runtime's Payees fixture:

<<< @/snippets/payees-controls.kn

`Screen(search: $query)` adds a search field and writes edits to `query`. It does not filter a collection automatically. The app must decide how to use that text, for example with a filter in a derived value or a function.

The full fixture computes `visible().count` from the query to display how many names match, but still passes `$payees` to its list. Typing therefore changes its match count without hiding rows. Do not mistake a search binding for an automatic list filter.

`Picker(style: .segmented)` presents the small set of periods as segments. It uses the same typed `selection` binding and `options` list as the default `.menu` style. Choose segments when the options are few enough to remain legible.

## Choose keyboards and protect presentation

`TextField(keyboard:)` accepts `.text`, `.number`, `.decimal`, `.phone` and `.email`. The default is `.text`. The field's bound value is still a `String`; choosing a numeric keyboard does not parse it or validate an amount. Use parsing with `try` or `catch` when converting input.

`secure: true` hides the entered text. It changes how input is displayed; it does not encrypt or persist the value. Keep secrets out of logs and ordinary saved state as appropriate for your app.

## Scroll sideways and page

`Scroll(.horizontal, paging: true)` chooses horizontal scrolling and settles on pages. The defaults are a vertical axis and no paging. Arrange horizontal content in a `Row` and give cards a useful width, as the excerpt does. Test page sizing on the native targets and at the screen sizes your app supports.

## Refresh and act on a row

<<< @/snippets/payees-actions.kn

`refresh:` receives an asynchronous handler. The native refresh indicator remains active until that handler returns. Await the actual load inside it and handle expected failures before returning so the user gets meaningful feedback.

`swipeActions:` builds the available buttons for each item. The fixture changes Star to Unstar from the row's current state. A `.destructive` button is presented as a destructive action. `swipeToDelete: true` adds Delete and removes the item through the collection binding, so use a bound collection when you expect deletion to change its owner.

On iOS these map to native refresh and trailing swipe controls; Android uses SwipeRefreshLayout and a row action menu. The browser preview exposes equivalent controls for development. [Lists](/docs/lists) covers row identity and collection editing.

## Test what the user does

Tests address a screen search field by the name `Search`, using `enter` just as for a text field. `TestApp.refresh()` invokes the visible list's refresh handler, and `TestApp.swipe(row:, action:)` selects an action on a row. See [Tests](/docs/tests#test-search-refresh-and-row-actions) and [Driving an app](/docs/drive) for the CLI workflow.

For the complete source, open the [Payees fixture](%GITHUB%/blob/main/crates/kente-runtime/fixtures/viewargs.kn). Its ordinary text fields, derived match count and delayed refresh make it useful for trying each interaction separately.
