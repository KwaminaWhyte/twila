---
title: "State and stored state"
description: "Keep values in memory or on the device."
lastUpdated: 1796342400000
prev: {"text": "Reactivity", "link": "/docs/reactivity"}
next: {"text": "HTTP and JSON", "link": "/docs/http-json"}
---

# State and stored state

`state` holds changing values. `stored state` is saved on the device, survives a crash or kill mid-write, and is restored on launch. `derived` values update on their own.

## In the supplied example

<<< @/snippets/todos.kn

## Queue work while offline

The [Notes example](/examples#offline-first-notes) stores notes on the device before sending them. Its `synced` field stays false until the server returns HTTP 200. A screen task retries failed sends while the app is open.

This sync policy is written in the example. `stored state` provides persistence; it does not upload data on its own. The S24 demo recorded unsent notes surviving a force-stop and reopening, followed by a successful sync when the test server returned.

## IDs across launches

Notes creates an ID once when saving a record, then sends that same ID on retries. `Id.new()` now uses a fresh seed on first use instead of repeating the same fixed ID sequence on every launch. Keep the stored ID when updating a record so retries refer to the same note.

## Reference details

<!-- TODO: fill from docs/02-language.md §12 -->
