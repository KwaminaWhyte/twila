---
title: "Async and threads"
description: "Tasks follow the life of their screen."
lastUpdated: 1796342400000
prev: {"text": "Errors", "link": "/docs/errors"}
next: {"text": "Interfaces and generics", "link": "/docs/interfaces"}
---

# Async and threads

An `async` function may suspend while waiting for work. `await` lets it wait without keeping the UI occupied. It does not automatically move the function's calculations onto a worker thread.

## Start work from an event

Button handlers can await directly. The checkout sets a loading status, awaits payment, and records success or failure. This makes the waiting state visible and gives the user a meaningful response when the operation finishes.

Tasks belong to the screen that started them. Leaving that screen cancels its tasks, so a late response cannot update a screen that has gone away. Put work in the screen whose lifetime should own it.

## Run a lifecycle task

Notes starts its upload loop when it appears:

<<< @/snippets/notes-loop.kn

When nothing is waiting, the task sleeps for one second before checking again. Otherwise it sends one note. A failed send waits three seconds before retrying. Both sleeps suspend the task; a busy loop without an await would keep doing work instead of yielding.

The loop lives as long as its owner. This example uploads while the app is running; it is not an operating-system background-sync service. Persisted notes let another launch resume work.

## Move expensive computation to a worker

`await background { ... }` explicitly runs calculation away from the UI thread. This runtime test copies inputs into a worker and assigns the returned values to state:

<<< @/snippets/background-app.kn

`n` and `p` are captured values. The worker computes a result; the UI owner then stores it. Only value types, enums and primitives may cross that boundary. Shared mutable entities and UI state cannot be captured, and the checker rejects those uses.

Use normal async calls for supported I/O. Use a background block for CPU work that would otherwise delay interaction. Handle fallible work with `try` or `catch` even when it is also asynchronous. See [errors](/docs/errors).
