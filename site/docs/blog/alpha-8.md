---
title: Twila 0.1.0-alpha.8
description: The eighth alpha of Twila. Changing a list no longer copies it, code on numbers runs 20 to 30 times faster, and tests can try many made-up values.
prev: { text: Development notes, link: /blog }
next: { text: Twila 0.1.0-alpha.7, link: /blog/alpha-7 }
---

# Twila 0.1.0-alpha.8

*Released 25 December 2026.*

Upgrade with `brew upgrade twila`, or run the [install script](/docs/install) again. One change can break your code: see [What can break](#what-can-break).

## Changing a list no longer copies it

Until now, every change to a list in `state` copied the whole list first. You wouldn't notice with 50 rows. With 20,000 you would:

| | alpha.7 | alpha.8 |
| --- | --- | --- |
| 20,000 `append`s to a list in `state` | 736 ms | 9 ms |
| `rows[i].done = true` over 20,000 rows | 1,733 ms | 11 ms |

The same goes for lists in an entity, and for a `var` shared with a closure.

## Faster code

- `filter`, `map`, `count`, `sum` and the others run their closure 5 to 8 times faster.
- Release code that works on numbers runs 20 to 30 times faster. Code that is mostly records, texts and lists gains less.
- Sorting by an `Int`, and building lists of records, takes about a third less time.

These numbers are from a Mac with an M4 Pro, and the table's from `twila test` on it. We haven't measured them on a phone yet.

## Smaller Android apps

The hello-world app for arm64 went from 4.01 to 3.78 MB.

## Tests that try many values

`forAll` runs its block on 100 made-up values, your own types included. When one fails, the test names the simplest value that does. [Try many values](/docs/tests#try-many-values) shows how.

## Tests on a phone

We ran every example's tests on the iOS simulator and an Android emulator, and fixed two things they found:

- `app.wait(30)` passes 30 seconds. A countdown used to move on by less.
- A test writes dates, numbers and amounts as the app it launched does, in the phone's region.

## What can break

A change to an item now works out its indexes first, then its arguments, then makes the change. It matters only when one of them runs code that changes the same value. It also fixes two bugs: `xs[next()] += 5` called `next` twice, and `rows.append(add())` could lose a change that `add` made to `rows`.

The [changelog](%GITHUB%/blob/main/CHANGELOG.md) has the full list.

## Tell us how it went

Fill in the [alpha feedback form](%GITHUB%/issues/new?template=alpha-feedback.yml), open a [bug report](%GITHUB%/issues/new?template=bug-report.yml), or ask in [Discussions](%GITHUB%/discussions).
