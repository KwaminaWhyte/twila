---
title: "State and stored state"
description: "Values the UI shows, kept in memory or on the device."
lastUpdated: 1796601600000
prev: {"text":"Views and layout","link":"/docs/views"}
next: {"text":"Reactivity","link":"/docs/reactivity"}
---

# State and stored state

[State](/docs/glossary#state) is the data an app, screen or component owns and shows; change it, and the views that read it update. The Todos example uses three kinds:

<<< @/snippets/todo-state.kn

- `todos` is saved on the device, so the list survives a restart.
- `draft` is what's typed in the field right now. It starts empty on every launch.
- `left` is computed from `todos`, so it can never be out of date.

## Pick a declaration

| Declaration | For | Lives |
| --- | --- | --- |
| `state` | Data the UI shows | As long as its app, screen or component |
| `stored state` | Data the UI shows that must survive a restart | On the device, restored at launch |
| `secure stored state` | A secret, such as a session token or a PIN | In the Keychain on iOS, encrypted with the Keystore on Android; see [Secure storage](/docs/secure-storage) |
| `stored entity` | Many records of one kind, with queries, such as contacts | In SQLite on the device; see [Local database](/docs/local-database) |
| `derived` | A value computed from other state | Recomputed when what it reads changes |
| `let`, `var` | Local values in a function or handler | Until the block ends |

`List<Todo>` tells Kente what the empty list will hold. `[]` is the starting value when nothing has been saved yet.

## Change state in a handler

<<< @/snippets/todo-add.kn

A handler changes state; the screen updates after the handler finishes, with all its changes at once. A checkbox bound to a field of a stored item changes it the same way, and the change is saved.

Don't change state while drawing a view: that's E0411. If a value can be computed from other state, make it `derived` instead of keeping a copy in sync by hand.

## Share state across screens

State declared on the `app` is shared: any screen reads it as `app.name` and binds it as `$app.name`. The [tutorial](/docs/tutorial#_5-add-a-second-screen) keeps its list there. Pass data to a screen as a parameter when that screen needs it to exist, such as `Checkout(cart: cart)`.

## What stored state promises

Stored state is saved with atomic writes, using SQLite on phones, so a crash mid-save doesn't corrupt it. It stays on the device: it doesn't upload anything or merge with a server. The [Notes example](/examples#offline-first-notes) saves first and uploads separately, marking each note when the server confirms it.

When you change the shape of a stored type, check how the app handles data saved by the old version. Tests start with empty storage, so they won't catch that.

For text documents rather than app data, see [Storage and files](/docs/storage-files).

**Next:** see how a change reaches the screen in [Reactivity](/docs/reactivity).
