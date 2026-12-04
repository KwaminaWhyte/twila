---
title: "Modules"
description: "Bring library features into a file."
lastUpdated: 1796342400000
prev: {"text": "Entities", "link": "/docs/entities"}
next: {"text": "Views and layout", "link": "/docs/views"}
---

# Modules

Each `.kn` file is a module. Separate data models and reusable operations into files when that makes their responsibilities clearer. Use `pub` to expose a declaration to other modules.

## Import a standard library module

The checkout begins with `use http` and `use money`. `use http` makes module-qualified calls such as `http.post(...)` available and imports types such as `HttpError`. `use money` brings currency constructors such as `GHS` into scope.

Built-in language and UI types do not need imports. `List`, `String`, `Text` and `Button` are already available. Standard library modules such as `http`, `json`, `files` and `time` are imported when used.

## Import a local file

The language reference uses `use "./models" { User, Order }` to select public declarations from `models.kn` beside the importing file. The path is relative to the importing file, rather than the terminal's working directory.

Keep a model and the functions that explain its behavior together. Put reusable UI in a component rather than making another screen import the internals of a screen.

## Understand name lookup

A local name is available from its declaration to the end of its block. Lookup then considers the enclosing type's members, the current app or screen's members and parameters, file declarations, imports and built-ins. Members and file declarations can be used above their declaration; locals cannot.

A block-local `let` may shadow an outer name until the block ends. Declaring the same name twice in one scope is an error. Clear names reduce the need to reason about shadowing.

## Package and native module status

The specification describes registry packages and `kente add`, but package installation is **Coming later**. The current [`kente.toml`](/docs/app-configuration) supports app metadata; it is not yet a package-manager workflow. Custom [native modules](/docs/native-modules) now generate Swift and Kotlin contracts and include app-specific native sources during release builds. Built-in [device APIs](/docs/device-apis) already have phone-host implementations.
