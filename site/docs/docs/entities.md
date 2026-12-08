---
title: "Entities"
description: "Shared, changing objects, and when to use them."
lastUpdated: 1796601600000
prev: {"text":"Interfaces and generics","link":"/docs/interfaces"}
next: {"text":"Modules","link":"/docs/modules"}
---

# Entities

An `entity` is an object with an identity: several parts of the program can hold the same one, and a change made through one is seen by all. Use them sparingly; a [`type`](/docs/types) is the default.

<<< @/snippets/standalone/entities.twl

`let p = players[0]` doesn't copy the player; it is the same player. After `p.hit()`, `players[0].hp` is 2 as well.

## How entities differ from types

| | `type` | `entity` |
| --- | --- | --- |
| Assigning it | Copies the value | Shares the same object |
| Fields | Plain fields | `var` fields can change |
| Methods | Can't change fields | Can change fields, as `hit()` does |
| Can cross into `background` | Yes | No |

## When to use one

Use an entity when several parts of a model must refer to the same changing thing. Game objects are the usual case: the rock you move in the tick loop is the rock that's drawn and checked for collisions. In a game, `Sprite` is an entity.

For settings, API data, form input and list items, use a `type`. An `id` field doesn't make a value an entity: two copies with the same ID are still separate values.

## Entities and threads

An entity can't go into a [`background`](/docs/async#move-heavy-work-off-the-ui-thread) block or come out of one (E0503). Copy the values the worker needs into it, and apply its result on the UI side.

**Next:** split an app into files with [Modules](/docs/modules).
