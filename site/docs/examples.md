---
title: Examples
description: Whole apps from the repository's examples folder, each with a guide you can follow, from a counter to a full mobile bank.
---

# Examples

Whole apps from the repository's [`examples/` folder](%GITHUB%/tree/main/examples), each with a guide. Every guide says what the app does, how to run it, and walks through its code in order, with links to the docs for each idea it uses. The full source is at the end of each page.

Every example passes `twila check` and its tests pass. %STATUS%

## Pick one

- **New to Twila?** Read [Counter](/examples/counter), then [Todos](/examples/todos). Together they cover state, views, lists, saving and tests.
- **Know the basics?** [Checkout](/examples/checkout) and [Offline Notes](/examples/notes) talk to a server. [Gallery](/examples/gallery) shows a photo grid with favourites and zoom, and [Habits](/examples/habits) works with dates, streaks and a reminder. [Pulse](/examples/pulse) talks to a heart rate strap over Bluetooth. [Quiz](/examples/quiz) is a game made of native views; [Dodge](/examples/dodge) draws on a canvas, with a native menu and store. [ghphone](/examples/ghphone) is a package.
- **Want to see a real app?** [Natter](/examples/chat) is a chat app with live messages and offline sending. [Dispatch](/examples/delivery) tracks a delivery on a map, live. [Tearaway](/examples/tearaway) is a calendar whose pages you tear off and decorate, with a camera screen, drawing and widgets. [Ridge Bank](/examples/ridge-bank) is a mobile bank with tabs, payments, push, purchases, maps, French and Arabic, charts, travel eSIMs, a home screen widget and 98 tests.

<ExampleCards />

## Run any example

Build the `twila` command first ([Install and run](/docs/quick-start)), then run these from the repository root:

```sh
twila check examples/todos.twl
twila test examples/todos.twl
twila dev --web examples/todos.twl
```

`check` finds errors, `test` runs the `test` blocks at the bottom of the file, and `dev --web` opens the app in your browser and reloads it when you save. To build an app of your own step by step, follow the [tutorial](/docs/tutorial).

## Ridge Bank

Ridge Bank is big, so its guide has a page per area of the app. Start with the [overview](/examples/ridge-bank).

<ExampleCards group="Ridge Bank" />

<ExampleCards group="Under the hood" />
