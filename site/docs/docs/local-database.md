---
title: "Local database"
description: "Records kept in SQLite on the phone with stored entity: typed queries, indexes and migrations."
lastUpdated: 1796601600000
prev: {"text":"Storage and files","link":"/docs/storage-files"}
next: {"text":"Secure storage and biometrics","link":"/docs/secure-storage"}
---

# Local database

`stored state` keeps one value per name. For a growing set of records, such as saved recipients or contacts, write `stored entity`. Its records are kept in SQLite on the phone, beside stored state, and the entity's name is its table. There's no SQL to write and nothing to open.

<<< @/snippets/bank-payee.twl

## A whole program

Contacts you can add, search, star and remove:

<<< @/snippets/standalone/contacts/contacts.twl

## Declare a stored entity

- Every stored entity has `id: Id`, which never changes, so it can't be a `var` (E0214). `Id.new()` gives each new record its own; `Id("...")` keeps one from a server.
- Fields hold plain data: text, numbers, dates, ids, enums, records and lists of them. A field can't hold another entity (E0215). Keep its id instead, and find it with `Other.get(id)`.
- `Contact(...)` on its own is a draft, and isn't kept until you insert it.

## The table

A table works like a list of its records:

| Member | Gives |
| --- | --- |
| `all` | `List<T>`, every record |
| `count`, `isEmpty` | `Int`, `Bool` |
| `get(id)` | `T?`, the record with that id |
| `filter { keep }` | `List<T>`, the records that pass |
| `find { test }` | `T?`, the first record that passes |
| `count { test }` | `Int`, how many pass |
| `contains(record)` | `Bool` |
| `insert(record)` | Adds the record, or replaces the one with its id |
| `remove(record)` | Takes the record away |
| `removeWhere { test }` | Takes away every record that passes |
| `clear()` | Takes every record away |

The type is `Table<T>`, in [`core.twl`](%GITHUB%/blob/main/crates/twila-types/std/core.twl). `get` twice gives the same record, not a copy.

Ridge Bank saves a few recipients on the first launch, and someone new after a first transfer:

<<< @/snippets/bank-seed-payees.twl

<<< @/snippets/bank-save-payee.twl

## Changes save themselves

When you change a field of a record the table holds, such as `c.starred = true`, it's saved before the next query of that table, and at the end of the event, in the same write as stored state. Views and `derived` values that read a table show the change, so the Contacts list redraws when a record is starred, added or removed.

## Fast queries with `indexed`

`indexed` before a field gives it a column and an SQLite index. In `filter`, `find` and `count`, SQLite answers comparisons of an indexed field with a value: `==`, `!=`, `<`, `>`, `<=`, `>=`, `contains` and `startsWith`, joined with `&&`. The rest of the test, such as `it.name.lowercase()`, `||` or a field that isn't indexed, is checked record by record, so the answer is the same either way. Ridge Bank's search reads every record, since it ignores case:

<<< @/snippets/bank-payees-search.twl

Without an index, a query reads every record: fine for hundreds or a few thousand. Index the fields you search when there are more. An indexed field holds text, a number, `Bool`, `Id`, `Date`, `Duration` or an enum case without values (E0216).

## Change the fields

When the fields change, the records already kept move over on the next launch, the first time the table is used:

- A removed field goes.
- A new field takes its default.
- A renamed field says what it `was`, and keeps its values: `var mobile: String was phone`.

`twila check` writes `stored.lock` in the [project folder](/docs/glossary#project-folder), beside twila.toml, with the fields as phones keep them. Commit it. Ridge Bank's:

<<< @/snippets/bank-stored-lock.txt

The check compares your code with the lock and stops changes saved records can't follow: a new field with no default that isn't optional, or a field whose type changed. Making a field optional, `T` to `T?`, is fine. Adding `var email: String` to the contacts above gives:

<<< @/snippets/e0217.txt

## Test it

A test reaches records through the app it launches, which starts with none, as just installed. The Contacts tests above add records through the screen, then check what shows. A test has no table of its own.

## Limits

- Records live on the main thread, so `background { }` can't read them (E0503). Read them first and send the values.
- Relations are ids, such as `account: Id` then `Account.get(id)`, not references.
- The first use of a table after its fields change rewrites it once, on the main thread.

| Code | Means |
| --- | --- |
| E0214 | A stored entity needs an `id: Id` that never changes |
| E0215 | A stored record keeps plain data |
| E0216 | `indexed` is for a simple field of a stored entity; `was` belongs to one too |
| E0217 | Records kept on phones can't follow this change |

Run `twila explain` with the code for a wrong and a right example.

**Next:** keep a token or a PIN in the Keychain or Keystore with [Secure storage and biometrics](/docs/secure-storage).
