---
title: "State and stored state"
description: "Values the UI shows, kept in memory or on the device."
lastUpdated: 1796601600000
prev: {"text":"Views and layout","link":"/docs/views"}
next: {"text":"Reactivity","link":"/docs/reactivity"}
---

# State and stored state

[State](/docs/glossary#state) is the data an app, screen or component owns and shows; change it, and the views that read it update. The Todos example uses three kinds:

<<< @/snippets/todo-state.twl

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

`List<Todo>` tells Twila what the empty list will hold. `[]` is the starting value when nothing has been saved yet.

## Change state in a handler

<<< @/snippets/todo-add.twl

A handler changes state; the screen updates after the handler finishes, with all its changes at once. A checkbox bound to a field of a stored item changes it the same way, and the change is saved.

Don't change state while drawing a view: that's E0411. If a value can be computed from other state, make it `derived` instead of keeping a copy in sync by hand.

## React to a change

`on change(query) { ... }` runs after something changes `query`: a keystroke in a field bound to it, a handler, a reply. The News example searches as the reader types:

<<< @/snippets/examples/news/search.twl

- It doesn't run for the starting value, only when the value is different after an event.
- **A newer change cancels a run that's still waiting.** Here each keystroke starts a run that sleeps for 0.3 seconds; the next keystroke cancels it, so only the last one reaches `http.get`. That's the whole debounce: a `time.sleep` first, nothing more.
- It watches any value: state, a parameter, `app.x`, a `derived`, or several at once, `on change(source, sort)`. It goes in an `app`, `screen`, `component` or `game`, and a screen may have several, each watching its own values.
- In a component, `on change(source)` hears a parameter change when the caller draws it with a new value. Use it to reset what depends on that value and keep the rest of the component's state.
- `on appear` runs first; the value it leaves is the starting point.

A test types, lets the clock run and checks what showed; see [the News tests](/examples/news#the-tests). `on change` reads its values after every event, which is cheap for the few most screens watch; watching a large list compares it whole.

Name the values plainly. A binding, a label or no values at all is [E0107](/docs/error-index#names-and-syntax), with a fix:

```text
error[E0107]: `on change` watches a value, not a binding

   ┌─ search.twl:5:13
   │
 5 │   on change($query) {
   │             ^^^^^^ this `$` makes a binding, for a control to change
   │
help: remove the `$`
   │
 5 │   on change(query) {
   │
   = more: twila explain E0107
```

## Share state across screens

State declared on the `app` is shared: any screen reads it as `app.name` and binds it as `$app.name`. The [tutorial](/docs/tutorial#_5-add-a-second-screen) keeps its list there. Pass data to a screen as a parameter when that screen needs it to exist, such as `Checkout(cart: cart)`.

## What stored state promises

Stored state is saved with atomic writes, using SQLite on phones, so a crash mid-save doesn't corrupt it. It stays on the device: it doesn't upload anything or merge with a server. The [Notes example](/examples/notes) saves first and uploads separately, marking each note when the server confirms it.

When you change the shape of a stored type, check how the app handles data saved by the old version. Tests start with empty storage, so they won't catch that.

For text documents rather than app data, see [Storage and files](/docs/storage-files).

**Next:** see how a change reaches the screen in [Reactivity](/docs/reactivity).
