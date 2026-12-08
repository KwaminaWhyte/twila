---
title: "Types"
description: "Name your data with a type and its fields."
lastUpdated: 1796601600000
prev: {"text":"Basics","link":"/docs/basics"}
next: {"text":"Enums","link":"/docs/enums"}
---

# Types

A `type` gives a group of related values a name and checked fields. The Todos example's to-do:

<<< @/snippets/value-type.twl

Each field has a name and a type. Fields with `=` have a default, so `Todo(title: "Buy plantain")` is a complete `Todo`: it gets a new ID, `done` starts `false`, and `created` is the time it was made.

## Make and change a value

Call the type like a function, with named fields: `Todo(title: draft.trim())`. A field without a default must be given.

Types are values: assigning one gives the receiver its own copy, so nothing else can change your copy behind your back. A value held in `state` can have its fields written directly, and the screen updates:

<<< @/snippets/standalone/types.twl{20,21}

Through a [binding](/docs/bindings), a control can write a field for you: `Checkbox(checked: $todo.done)`.

To build a changed copy, call `with` and name only the fields that change: `todo.with(done: true)` is a new `Todo` with the same `id` and `title`, and `todo` itself stays as it was. Because the `id` is kept, it's still the same to-do.

## Methods

Put functions inside the type's braces, as `label()` is above. They can read fields and call the type's other methods directly, but can't change fields: that is error E0208. Return a new value instead; `with(...)` on its own in a method is `self.with(...)`, a changed copy of this value:

```twl
type Card {
  type: String
  title: String

  fn renamed(to: String) -> Card {
    with(title: to)
  }
}
```

An [entity](/docs/entities) is the one kind of declaration whose methods change its own fields.

## Field types

- `String?` is an [optional](/docs/optionals): the field may be `none`.
- `List<Todo>` holds only `Todo` values.
- An [enum](/docs/enums) field is one of a fixed set of cases.
- A field may take a keyword's name: `type: String` is made as `Card(type: "news")`, read as `card.type` (`self.type` in its methods) and written as the key `"type"` in JSON. The same goes for `state:` and `theme:`. A function's parameter can't, so add a `_` there: `fn label(type_: String)`, still given as `label(type: "news")`.
- Any type a built-in gives can be a field's type, such as `PermissionStatus` or `TextStyle`.
- `Id` is an identity. `Id.new()` makes a fresh one; `Id("twila-01")` wraps text you already have.

## Keep IDs stable

A list uses an `id` field to tell rows apart. Keep an item's ID when you edit, sort, save or upload it. A new ID makes the same item look like a new one: a list redraws it as a different row, and a server retry looks like a second record.

## When to use something else

| Use | When |
| --- | --- |
| `type` | One record whose fields all describe it at once: list items, settings, API data. The default choice |
| [`enum`](/docs/enums) | The value is one of several situations, each with different data: pending, paid or failed |
| [`entity`](/docs/entities) | Several parts of the program must share one changing object, as in a game |

**Next:** model situations with [Enums](/docs/enums).
