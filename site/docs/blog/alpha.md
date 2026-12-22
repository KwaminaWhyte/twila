---
title: Twila 0.1.0-alpha.1
description: The first alpha of Twila, one language for native Android and iOS apps and games. What works, what doesn't yet, and how to tell us how it went.
prev: { text: Twila 0.1.0-alpha.2, link: /blog/alpha-2 }
next: { text: Install and run, link: /docs/quick-start }
---

# Twila 0.1.0-alpha.1

*The first alpha, released 9 December 2026.*

Twila is one language for native Android and iOS apps and games. Today it's ready for its first outside developers. This post says what works, what doesn't yet, and how to tell us how it went.

## Why another language

Most of the world's phones are cheap. They have 2 or 3 GB of RAM, a slow chip, and a network that comes and goes. Data costs real money. Those are the phones most people will run your app on, wherever you live.

The tools we have make you choose. A JavaScript runtime on top of native views costs memory and can drop rows when you scroll fast. Drawing your own widgets isn't truly native and makes the app bigger. Writing it twice, in Swift and Kotlin, costs twice. And none of them let you write a game scene in the same language as your settings screen.

Twila's answer is one small language that compiles ahead of time:

<<< @/snippets/counter.twl

That `Text` is a real `UILabel` on an iPhone and a real `TextView` on Android. There's no JavaScript and no WebView. The name comes from twill, a woven fabric: views and game scenes woven from the same threads.

## What works

- **Native apps on both phones.** `twila dev --android` and `twila dev --ios` run your app on a phone with hot reload that keeps state. `twila dev --web` previews it in a browser.
- **Release builds.** `twila build android` makes APKs or an App Bundle; `twila build ios` makes a signed `.ipa` and can upload it.
- **Tests that tap.** A `test` block launches the app on a headless host, taps and types like a person, and checks what's on screen, in milliseconds. The same tests run on phones with `twila test --android` and `--ios`.
- **Offline first.** HTTP with retries, sockets that reconnect, writes that wait for the network, cached answers, and a local database with migrations.
- **The phone's features.** Location, camera, scanning, audio, push, purchases, payments, sign-in, widgets and Live Activities, each with a stand-in for tests.
- **Games.** Sprites, shapes, particles and touch on a GPU canvas, in the same app as your screens.
- **Errors that teach.** Every error has a code, says what went wrong and how to fix it, and most come with a fix your editor can apply. Write `VStack` or `onClick:` from habit and the error tells you Twila's word.
- **Built for agents.** `twila mcp` gives an AI agent 48 tools, `twila docs --llm` fits the whole reference in about 21,000 tokens, and `twila drive` lets an agent use the running app.

The [examples](/examples) show all of it, up to [Ridge Bank](/examples/ridge-bank), a whole mobile bank.

## How fast is it

Honest answer: we're still measuring. On a Galaxy S24 the chat benchmark shows its first messages in 114 ms, the APK is 2.8 MB, and it uses 75 MB of memory after a minute. On an iPhone 17 it meets the size, memory, CPU and scrolling targets; launch is 140 ms against a plain app's 113 ms.

Those phones are fast. The numbers that matter are on a cheap phone, side by side with React Native, Flutter and the rest. They go in the [scorecard](%GITHUB%/blob/main/bench/results/scorecard.md), with methods and raw data, as they land. Until the scorecard says so, the targets in the README are goals, not results.

## What isn't done

- **macOS and Linux only.** Windows isn't supported; use WSL.
- **Some checks need more phone time:** a Pixel 8a run, a TestFlight upload, the game performance run on a low-end phone.
- **The debugger doesn't reach phones** yet: it works on tests and the browser preview.
- **Android release signing is by hand** for now: the build uses a debug key, and [Building for Android](/docs/android) shows how to sign with yours.
- **One template.** `twila new` writes one two-screen app; more come later.
- **The language may change.** It's an alpha. Breaking changes go in the changelog.

## Try it

Install it with `brew install kwaminawhyte/twila/twila`, or see [Install](/docs/install) for the script and the [release files](%GITHUB%/releases/tag/v0.1.0-alpha.1). [Install and run](/docs/quick-start) takes a few minutes. Then the [tutorial](/docs/tutorial) builds a shopping list in five steps, or ask your agent to read [Using Twila with an agent](/docs/agents) and build something.

## Tell us how it went

We're inviting ten developers first. If you're one of them, or you just tried it:

- **Built something?** Fill in the [alpha feedback form](%GITHUB%/issues/new?template=alpha-feedback.yml). Five minutes: what you built, how long it took to get on a phone, what confused you, and which errors helped.
- **Found a bug?** Open a [bug report](%GITHUB%/issues/new?template=bug-report.yml) with the smallest file that shows it.
- **A question?** Ask in [Discussions](%GITHUB%/discussions).

Twila is dual-licensed under MIT OR Apache-2.0, and built in the open on [GitHub](%GITHUB%).
