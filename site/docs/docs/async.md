---
title: "Async and threads"
description: "Wait without blocking, and move heavy work off the UI thread."
lastUpdated: 1796601600000
prev: {"text":"Errors","link":"/docs/errors"}
next: {"text":"Interfaces and generics","link":"/docs/interfaces"}
---

# Async and threads

An `async` function can wait, for a network reply or a timer, without freezing the screen; `await` is where it waits. The Notes example uploads in a loop that starts when the app appears:

<<< @/snippets/notes-loop.twl

When nothing is waiting, the loop sleeps for a second. Otherwise it sends one note, and after a failed send it waits three seconds. Each `await` lets the screen keep working in the meantime.

## Await from a handler

Button handlers can `await` directly: `Button("Pay") { await submit() }`. Set a status before you start so the person sees that something is happening, as Checkout does with `.paying`. `await` outside an `async` function or handler is E0304, and calling an `async` function without `await` is E0301.

## Tasks belong to their screen

Work started by a screen stops when that screen goes away. A reply that arrives late can never update a screen that's gone. So start work where its lifetime belongs: in a screen for work that screen needs, on the `app` for work that should last the whole session.

The Notes loop lives as long as the app is open. It is not an operating-system background job: it stops with the app, and the saved notes let the next launch carry on.

## Wait for a screen

`await go` opens a screen and waits for the value it hands back. Ridge Bank's Airtime screen opens a recipient picker and fills in the number from the person it gets:

<<< @/snippets/bank-await-payee.twl

The picker says `returns Payee` in its header and closes with `back with p`. The result is `Payee?`: `none` if the person closes the picker without choosing. `await go` on a screen with no `returns` is [E0306](/docs/e0306). See [Hand a value back](/docs/navigation#hand-a-value-back).

## Move heavy work off the UI thread

`await` doesn't move work to another thread; it only waits. For heavy computing, `background { }` runs its block on a worker thread and gives back its result. This app from the runtime's tests copies a value in and stores what comes back:

<<< @/snippets/background-app.twl

Only values can go in or come out: `type`s, enums and primitives. Screen state and [entities](/docs/entities) can't, and the checker enforces it (E0501, E0503). That's why data races can't happen. A `background` block must give back a value (E0502).

Use plain `async` calls for network and file work, and `background` only for computing that would make the screen stutter.

**Next:** write one function for many types with [Interfaces and generics](/docs/interfaces).
