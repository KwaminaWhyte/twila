---
title: "What is Twila?"
description: "A small language for native Android and iOS apps, in one page."
lastUpdated: 1796688000000
prev: {"text":"Documentation","link":"/docs/"}
next: {"text":"Install and run","link":"/docs/quick-start"}
---

# What is %PRODUCT%?

%PRODUCT% is a small programming language for native mobile apps and games: you write one set of `.twl` files, and they run with the platform's own controls on Android and iOS.

## A whole app

This is the repository's Counter example, test included:

<<< @/snippets/counter-full.twl

Read it from the top:

- `app Counter` is the program. Every app has one.
- `state count = 0` is a value the screen shows. When it changes, the views that read it update.
- `view` describes what is on screen: a column with a label and a button.
- `{count}` puts a value into text.
- The block after `Button("Tap me")` is a [handler](/docs/glossary#handler). It runs when the person taps.
- `if count > 0` shows the Reset button only once there is something to reset.
- `test` taps the buttons the way a person would and checks what the screen shows.

On Android, `Text` is a `TextView` and `Button` is a Material button. On iOS they are `UILabel` and `UIButton`. Twila draws real native views, not a web page. A `WebView` is only for showing a web page inside a screen. While you work, a browser preview shows the same app without a phone.

## Five ideas

**State drives the screen.** You declare the data a screen owns with [`state`](/docs/state). Views read it. You never find a label and change its text; you change the state and Twila updates every view that reads it. [`stored state`](/docs/state) is saved on the device and comes back after a restart.

**Views describe; handlers change.** A [`view`](/docs/views) says what the screen looks like for the current state. Changes happen only in handlers, such as a button's block. A view that changes state is a compile error.

**Alternatives are explicit.** A value that may be missing is an [optional](/docs/optionals) (`String?`), not null. A value that is one of several cases is an [enum](/docs/enums), and [`match`](/docs/match) makes you handle every case.

**Failure and waiting are visible.** A function that can fail says so in its type (`-> Receipt ! HttpError`), and the compiler makes you [handle it](/docs/errors). A function that takes time is [`async`](/docs/async), and its tasks stop when their screen goes away.

**Errors teach.** Every compiler message says what happened, why, and how to fix it, often with a fix you can apply. `twila explain` gives the long version. See the [error index](/docs/error-index).

## Where it stands

%STATUS% Games, native modules and device APIs work in development. The [language server and VS Code extension](/docs/editor) and the [MCP server](/docs/mcp) for agents work too. Performance figures on this site are goals until a device result is linked.

New words such as screen, component and binding are defined once in the [glossary](/docs/glossary).

**Next:** [Install and run](/docs/quick-start) Counter in your browser, then build your own app in the [tutorial](/docs/tutorial).
