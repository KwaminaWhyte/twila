---
title: "What is Twila?"
description: "A small language for native Android and iOS apps, in one page."
lastUpdated: 1796688000000
prev: {"text":"Documentation","link":"/docs/"}
next: {"text":"Install","link":"/docs/install"}
---

# What is %PRODUCT%?

%PRODUCT% is a small programming language for native mobile apps and games. You write one set of `.twl` files, and they run with the platform's own controls on Android and iOS.

## A whole app

This is the repository's Counter example, test included:

<<< @/snippets/counter-full.twl

Read it from the top:

- `app Counter` is the program. Every app has one.
- `state count = 0` is a value the screen shows. When it changes, the views that read it update.
- `view` describes what is on screen: a column with a label and a button.
- `{count}` puts a value into text.
- The block after `Button("Tap me")` is a [handler](/docs/glossary#handler). It runs on each tap.
- `if count > 0` shows the Reset button only once there is something to reset.
- `test` launches the app, taps the buttons and checks what the screen shows.

On Android, `Text` is a `TextView` and `Button` is a Material button. On iOS they are `UILabel` and `UIButton`. There's no web page underneath; `WebView` is a view for showing one inside a screen. While you work, `twila dev --web` previews the app in a browser.

## How it works

**State.** You declare the data a screen owns with [`state`](/docs/state). When you change it, Twila updates every view that reads it. [`stored state`](/docs/state) is saved on the device and comes back after a restart.

**Views and handlers.** A [`view`](/docs/views) says what the screen looks like for the current state. Changes happen only in handlers, such as a button's block. A view that changes state is a compile error.

**Missing values and cases.** A value that may be missing is an [optional](/docs/optionals) (`String?`), not null. A value that is one of several cases is an [enum](/docs/enums), and [`match`](/docs/match) makes you handle every case.

**Errors and waiting.** A function that can fail says so in its type (`-> Receipt ! HttpError`), and the compiler makes you [handle it](/docs/errors). A function that takes time is [`async`](/docs/async), and its tasks stop when their screen goes away.

**Compiler messages.** Each one says what went wrong, why, and how to fix it, often with a fix you can apply. `twila explain` gives a longer explanation. See the [error index](/docs/error-index).

## Where it stands

%STATUS% It's early, and things still change between releases. The [changelog](%GITHUB%/blob/main/CHANGELOG.md) lists what changed, and [Performance](/docs/performance) says what has been measured and what is still a goal.

New words such as screen, component and binding are defined once in the [glossary](/docs/glossary).

**Next:** [Install and run](/docs/quick-start) Counter in your browser, then build your own app in the [tutorial](/docs/tutorial).
