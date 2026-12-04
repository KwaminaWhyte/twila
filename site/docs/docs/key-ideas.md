---
title: "Key ideas"
description: "Native views, explicit state and helpful errors."
lastUpdated: 1796342400000
prev: {"text": "Quick start", "link": "/docs/quick-start"}
next: {"text": "Basics", "link": "/docs/basics"}
---

# Key ideas

These concepts connect the language guides to the apps you build. Start with the data a screen owns, describe its current UI and put changes in event handlers.

## State describes what the user sees

[`state`](/docs/state) is reactive data owned by an app, screen or component. [`derived`](/docs/reactivity) computes a value from other state, so you do not manually synchronize a count or total. `stored state` also restores data after the app restarts.

In Todos, the collection is stored, the input draft is temporary and the unfinished count is derived. Those choices describe three different lifetimes without a separate storage controller.

## Views describe; handlers change

A [`view`](/docs/views) reads current data and describes native controls. A button handler changes state after an interaction. The compiler plans the relevant updates; drawing code must not mutate state.

A [`binding`](/docs/bindings), written with `$`, lets a control write to its owner's value. This is how a text field updates the draft and a checkbox updates a to-do inside a list.

## Make alternatives explicit

Use a [`type`](/docs/types) for a record, an [`optional`](/docs/optionals) for a value that may be absent and an [`enum`](/docs/enums) for distinct cases that may carry different data. [`match`](/docs/match) checks that every enum case has been considered.

Checkout uses one payment status rather than independent loading, success and error flags. Each status chooses its own view and carries only the data it needs.

## Keep failure and waiting visible

A fallible function declares `! ErrorType`. Its caller must use [`try` or `catch`](/docs/errors). An [`async`](/docs/async) function can suspend and is called with `await`. A network operation may need both.

Tasks belong to the screen that started them and are cancelled when it leaves. Explicit background blocks handle CPU work using values that can safely cross the worker boundary.

## Verify on the intended host

The browser preview and headless tests make iteration quick. Android and iOS use native controls, so check layout, scrolling and interactions on those targets too. The same [UI tests](/docs/tests) can run headlessly or through the native dev hosts.

Local persistence, API retries and store delivery are separate steps. The [data guides](/docs/http-json) and [platform guides](/docs/android) explain the work needed beyond drawing a screen.
