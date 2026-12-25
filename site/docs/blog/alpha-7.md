---
title: Twila 0.1.0-alpha.7
description: The seventh alpha of Twila. A debugger, a Zed extension, apps in a Mac window, and three new rivals in the benchmark.
prev: { text: Twila 0.1.0-alpha.8, link: /blog/alpha-8 }
next: { text: Twila 0.1.0-alpha.2, link: /blog/alpha-2 }
---

# Twila 0.1.0-alpha.7

*Released 22 December 2026.*

Upgrade with `brew upgrade twila`, or run the [install script](/docs/install) again. Some changes can break your code: see [What can break](#what-can-break).

## A debugger

Set a breakpoint, press F5, and look around: the call stack, the locals, and the `state` of the screen and the app. Step over an `await` and you land on the next line, once the answer is in. It also pauses where a crash or a failed `expect` happens.

It works on tests and in the browser preview, not on a phone yet. [Debugging](/docs/editor#debugging) shows how.

## VS Code and Zed

The VS Code extension has the debugger, a Testing view that runs or debugs one test, and snippets. A [Zed extension](/docs/editor#zed) is new, with highlighting, everything the language server does, and run buttons. Neither is in its editor's store yet, so both install from the repository.

## A window on the Mac

`twila dev --mac` opens an app in a Mac window, with the Mac's own controls. We built two apps to try it: a planner and a notes app, each with three panes that become one in a narrow window. It's an [experiment](/docs/dev-mode#a-window-on-the-mac): there's no way to build a Mac app to ship yet, and there are no menus or shortcuts.

## Three new rivals in the benchmark

We wrote the three benchmark apps in Compose Multiplatform, Nitro UI and Expo's Exact, and ran them against Twila on an Android emulator.

Twila uses the least CPU in the chat, less than half of Compose's, and its memory is level with Compose and Exact. It loses on the rest: Compose's apps are 0.8 to 1.1 MiB against Twila's 4.0, Exact opens 40 to 60 ms sooner, and Twila drops the most frames in a fast scroll.

The size is a real gap: Twila brings its own native library to every app. The scrolling we still have to check on a phone, where an earlier gap like it went away. The [performance page](/docs/performance#against-compose-multiplatform-nitro-ui-and-exact) has the numbers.

## What can break

These gave a wrong answer without saying so:

- `String` counts the characters a person sees, so `"👍🏽".count` is 1. It was 2.
- `Date.parse("2026-12-04")` is that day where the phone is, not midnight UTC.
- A `Float` too big for an `Int` stops the app in `round()`, `floor()` and `ceil()`.
- `try` with a `catch` after it is an error, with a fix. The `catch` never ran.

The [changelog](%GITHUB%/blob/main/CHANGELOG.md) has the full list.

## Tell us how it went

Fill in the [alpha feedback form](%GITHUB%/issues/new?template=alpha-feedback.yml), open a [bug report](%GITHUB%/issues/new?template=bug-report.yml), or ask in [Discussions](%GITHUB%/discussions).
