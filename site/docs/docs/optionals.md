---
title: "Optionals"
description: "Represent missing values without null."
lastUpdated: 1796342400000
prev: {"text": "Enums", "link": "/docs/enums"}
next: {"text": "Match", "link": "/docs/match"}
---

# Optionals

`T?` means a value may contain a `T` or be absent. The absent value is `none`. An optional is useful for a missing email address, an empty list's first item or an unsuccessful search. It is distinct from a function failing with an error.

## Check before using the value

The Notes app chooses the first unsynced note:

<<< @/snippets/optional.kn

`filter` returns a list, which may be empty. `first` therefore has type `Note?`. Inside `if let next = unsent.first`, `next` is a `Note` and can be passed to `send`. If the list is empty, the body is skipped; the surrounding function returns `true` because there is nothing to upload.

The new name is available only inside that block. You do not need a separate check and an unchecked read that could disagree.

## Supply a default

The `??` operator selects a fallback when the left side is `none`. The language reference uses `email ?? name` to return an email when present and a name otherwise. The fallback must fit the expected result type.

Choose `if let` when there is work to perform only for an existing value. Choose `??` when the rest of the code needs a value either way. A missing value should not become an empty string or zero unless that is a sensible meaning for your app.

## Know which APIs return optionals

`List.first`, `List.last`, `List.get(index)` and `List.find` may return `none`. A map lookup may also be absent. Direct list indexing is different: an out-of-range index traps, so use `get` for uncertain positions.

The language specification also defines `?.` optional chaining. Optional method calls remain a known preview-runtime gap in the roadmap; use the checked `if let` form above for executable examples today. See [errors](/docs/errors) for operations that fail with a reason instead of simply having no value.
