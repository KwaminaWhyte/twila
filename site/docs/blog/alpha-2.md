---
title: Twila 0.1.0-alpha.2
description: The second alpha of Twila. Loops with two names, if let with a pattern, throw and new list functions; then Bluetooth, and games and speed checked on a real phone.
prev: { text: Twila 0.1.0-alpha.7, link: /blog/alpha-7 }
next: { text: Twila 0.1.0-alpha.1, link: /blog/alpha }
---

# Twila 0.1.0-alpha.2

*Released 10 December 2026, a day after the [first alpha](/blog/alpha).*

The second alpha is about writing less. A few things you reach for every day got shorter, and errors got better at pointing you there. Since the release we've also added Bluetooth, and run games and the benchmarks on a real phone. Those shipped a day later in [0.1.0-alpha.3](%GITHUB%/releases/tag/v0.1.0-alpha.3).

Upgrade with `brew upgrade twila`, or run the [install script](/docs/install) again.

## The language

**Loops with two names.** Get each item and its place, or each key and value of a map. Use `_` when you don't need the name:

```twl
for i, name in names {
  lines.append("{i + 1}. {name}")
}

for fruit, count in counts {
  if count < 3 {
    low.append(fruit)
  }
}

for _ in 0..<times {
  out += "Hip hip! "
}
```

**`if let` with a pattern.** Check one case of an enum without a whole `match`:

```twl
if let .loaded(items) = load {
  "{items.count} items"
} else {
  "Nothing yet"
}
```

**`throw`.** Fail a function with your own error, in any function marked `! YourError`:

```twl
fn checkName(name: String) -> String ! SignUpError {
  let clean = name.trim().lowercase()
  if clean.count < 3 {
    throw .tooShort
  }
  if takenNames.contains(clean) {
    throw .taken(name: clean)
  }
  clean
}
```

**List functions:** `min(by:)`, `max(by:)`, `indexOf`, `flatMap`, `reduce`, `unique`, `toSet`, and `Set.toList()`. `expect` and `==` work with `none`, `[]` and `.case` on either side, and `Notifications.schedule` takes `every: .hour`, `.day` or `.week`.

If you write `fold`, `maxBy`, `raise` or `for (i, x)` from habit, the error names Twila's word and most offer a fix. [Basics](/docs/basics), [Match](/docs/match), [Errors](/docs/errors) and [Lists](/docs/lists) have the details.

## Tools and apps

- In `twila dev`, a save that doesn't build shows its error in a small box at the bottom of the app, and the app keeps running the last code that built.
- An app that crashes shows Something went wrong, with Try again and Go back.
- Every command has `--help`, and a mistyped command or flag gets a did-you-mean.
- A test tap that finds nothing lists what's on screen to tap.
- Charts draw a base line and say No data yet when empty. Screen readers announce banners.
- Three new examples: [Gallery](/examples/gallery), [Habits](/examples/habits) and [Quiz](/examples/quiz).

The [changelog](%GITHUB%/blob/main/CHANGELOG.md) has the full list. It lists no breaking changes.

## New in alpha.3: Bluetooth

Apps can now talk to Bluetooth Low Energy devices, like heart rate straps, locks, scales and sensors, with no Swift or Kotlin. Scan, connect, read, write and subscribe; what the device sends arrives in `on reading`. This screen connects to a strap, reads its battery and listens for its pulse:

<<< @/snippets/bluetooth-strap.twl

Tests fake the devices, so you can test it all with no hardware. [Pulse](/examples/pulse) is the whole app, and [Device APIs](/docs/device-apis#bluetooth) has the details.

## New in alpha.3: on a real phone

**Games.** [Dodge](/examples/dodge) ran as a release build on a Galaxy S24. Running it found four bugs, all fixed: a game inside a screen (`Canvas(...)`) showed nothing, a game under another screen kept running, each canvas made its own GPU device, and particle bursts between frames were lost. Dodge grew too: you can steer with a finger, catch coins, spend them in a store, and the menu has a small game inside it.

It ran at 119 frames a second on the phone's 120 Hz screen, with no dropped frame once a round was going. But it used 145 MB of memory in play, more than twice our 60 MB goal. A second pass brought that to 128 MB. Most of the rest is the size of the screen: on this phone even a plain counter app uses 64.5 MB, so the goal gets judged on the cheap phone it was set for.

**Apps.** We ran the two Android benchmarks Twila lost on the emulator again on the same phone. Flinging a long list: no jank anyone would see, level with React Native. CPU in a chat app: Twila lost at first, because every message drew two frames. We fixed that in the Android host, and Twila now uses about 11 % less CPU than Flutter there.

A Galaxy S24 is a fast phone. Our goals are for a cheap one, and that run is still to do. The [performance page](/docs/performance#on-a-phone) has every number, and links to the methods and raw data.

## New in alpha.4: paper you can draw on

We built a tear-off calendar, [Tearaway](/examples/tearaway), to find what Twila couldn't do, then added what it needed. You can [draw with a finger](/docs/animation#draw-turn-and-size) and turn, size and drag a sticker at once. [`CameraView()`](/docs/device-apis#a-camera-in-your-own-screen) puts the camera inside your own screen, and [`Picture`](/docs/device-apis#pictures-your-app-makes) cuts a thing out of its photo or draws a view into one. A list [opens at an item](/docs/lists#open-at-an-item-or-go-to-one), and an app can [read the phone's calendar](/docs/purchases#read-the-calendar).

It runs on the iOS simulator and the Android emulator. A run on real phones is still to do.

## Tell us how it went

Built something on an alpha? Fill in the [alpha feedback form](%GITHUB%/issues/new?template=alpha-feedback.yml), open a [bug report](%GITHUB%/issues/new?template=bug-report.yml), or ask in [Discussions](%GITHUB%/discussions).
