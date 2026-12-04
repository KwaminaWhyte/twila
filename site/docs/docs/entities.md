---
title: "Entities"
description: "Shared identity and mutation, and when to use them."
lastUpdated: 1796342400000
prev: {"text": "Interfaces and generics", "link": "/docs/interfaces"}
next: {"text": "Modules", "link": "/docs/modules"}
---

# Entities

An `entity` is an object with identity and shared mutation. Several references can point to the same object, so changing it through one reference is visible through the others.

<<< @/snippets/player.kn

`x` and `y` are required when creating this player. `hp` begins at three unless supplied. The `var` fields can change on the existing object; the object keeps its identity while its position or health changes.

## Choose identity deliberately

Use an entity when multiple parts of a model must refer to the same changing object. Game objects are a typical example: moving a rock found in a collection must move the rock used for drawing and collisions too.

A [`type`](/docs/types) has value semantics instead. Passing a value does not grant someone else the ability to change your copy. That behavior is usually easier to reason about for settings, API records and form data, so default to `type`.

An `id` field on a value is useful for matching records, but does not turn the value into a reference object. Two copies can have the same business ID and still be independent values.

## Mutation and threading

An entity's methods can change its fields. A type's methods return changed values instead. Shared identity therefore affects how a method's caller must reason about side effects.

Entities cannot cross a [`background`](/docs/async#move-expensive-computation-to-a-worker) worker boundary. Copy the value data needed by the worker and apply its result back on the UI side. Do not use shared mutable objects as a way to communicate between threads.

Language-level entities are available in development. The [games guide](/docs/games) covers native rendering and audio, along with the device checks still needed.
