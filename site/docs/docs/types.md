---
title: "Types"
description: "Declare the data your app works with."
lastUpdated: 1796342400000
prev: {"text": "Basics", "link": "/docs/basics"}
next: {"text": "Enums", "link": "/docs/enums"}
---

# Types

Use `type` to give a related set of values a name. A to-do has an identity, a title, a completion flag and a creation date:

<<< @/snippets/value-type.kn

## Construct a value

Each field has a name and a type. Fields with `=` have defaults, so `Todo(title: draft.trim())` supplies the only required field. That expression creates an ID and creation date once, and starts `done` at `false`.

Keep an item's ID when updating it. Generating a new ID for an existing item makes a list treat it as a different row and makes an upload retry look like a new record. The [Notes example](/examples#offline-first-notes) retains IDs when marking an upload as synced.

## Understand value semantics

Assigning a `type` gives the recipient its own value. Another part of the program cannot mutate that copy behind its back. The implementation can share storage until a change requires a copy.

Use `.with(...)` to produce a changed copy while retaining other fields. A type's methods can read fields directly, but cannot mutate them; return a new value instead. Updating a value held in `state`, or writing through a [binding](/docs/bindings), lets the owner store the change and update its UI.

A field with `String?` can be missing and uses `none` for that absence. An `enum` represents a choice among cases. A `List<Todo>` is a collection whose elements must all be `Todo` values.

## Choose a data model

Default to `type` for API data, settings and list items. Use an [enum](/docs/enums) when different situations carry different fields, such as a payment that is pending, paid or failed. Use an [entity](/docs/entities) only when shared identity and mutation are part of the model, such as one game object referenced from several places.

See [HTTP and JSON](/docs/http-json) for decoding typed data and how defaults and optional fields affect decoding.
