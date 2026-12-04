---
title: "State and stored state"
description: "Keep values in memory or on the device."
lastUpdated: 1796342400000
prev: {"text": "Reactivity", "link": "/docs/reactivity"}
next: {"text": "HTTP and JSON", "link": "/docs/http-json"}
---

# State and stored state

State is changing data owned by an app, screen or component. Choose its declaration based on whether it must update the UI, survive a restart or be calculated from other data.

| Declaration | Use it for | Lifetime |
| --- | --- | --- |
| `let` | A fixed local value | Its scope |
| `var` | A changing local calculation | Its scope |
| `state` | Reactive UI data | Its owning instance |
| `stored state` | Reactive data persisted on the device | Restored across app launches |
| `derived` | A cached calculation from reactive inputs | Recomputed when inputs change |

## Separate saved data from temporary input

<<< @/snippets/todo-state.kn

The to-do collection survives a restart. The draft is temporary, so reopening starts with an empty field. The number left is calculated from saved tasks and needs no independent storage.

`List<Todo>` tells the compiler what the empty list will contain. The default `[]` is the starting value when there is no saved data for that state. `derived left` uses a predicate to count only tasks whose `done` flag is false.

## Change state through an event

<<< @/snippets/todo-add.kn

The handler appends one new value and clears the draft. Controls that read those values update after the event. A bound checkbox can also change a field in a stored collection, triggering the same update and persistence path.

Do not change state while constructing a view. E0411 catches that pattern. Derive values instead of writing manual synchronization handlers whenever the result can be calculated from existing state.

## Understand what persistence guarantees

Stored state uses the platform storage backend, including SQLite on native devices, with atomic writes. Persistence is local to the app; it does not upload data or resolve server conflicts. A state schema change may produce a migration warning, so check upgrade behavior when changing saved models.

The [Notes example](/examples#offline-first-notes) combines stored state with an explicit upload loop. Saving happens locally first; each note keeps an unsynced flag until a server response confirms it. Keeping those responsibilities separate lets the app remain useful offline.

For shared in-memory data, app-owned state is accessible from screens through `app.name`. For text documents rather than structured app state, see [files](/docs/storage-files).
