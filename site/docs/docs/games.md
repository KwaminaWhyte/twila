---
title: "Games"
description: "A canvas, a tick loop, sprites and sound. In development."
lastUpdated: 1796947200000
prev: {"text":"Over-the-air updates","link":"/docs/updates"}
next: {"text":"Native modules","link":"/docs/native-modules"}
---

# Games

<Badge type="warning" text="In development" />

A `game` is a canvas scene with a tick loop, drawn on the GPU, that sits alongside your native screens. This is the game from the [Dodge example](%GITHUB%/blob/main/examples/dodge.twl):

<<< @/snippets/dodge-play.twl

Tilt the phone, or hold a finger down, to steer the ship. Rocks fall faster over time; coins (`Shape.circle`) sparkle when caught, and a hit plays a sound and replaces the game with the Game Over screen.

## The loop

- `canvas(width: 360, height: 640, fit: .contain)` sets the game's own coordinate space. `fit` is `.contain` (show it all, with bars if needed), `.cover` (fill and crop the edges) or `.fill` (stretch).
- `on tick(dt)` runs 60 times a second by default; `canvas(..., tick: 120)` changes that. `dt` is the time since the last tick, in seconds, so `speed * dt` moves things at a speed per second, whatever the frame rate.
- `view` describes the scene: a `Background`, `draw` for sprites, and `Text` placed with `at:`. The renderer draws frames in between ticks smoothly.

Change the game's state in `on tick`, and describe it in `view`.

## Sprites and input

| Use | For |
| --- | --- |
| `Sprite("ship.png", at: (180, 560))` | An image you move; `x`, `y`, `rotation`, `alpha`, `visible` |
| `Shape.circle(...)`, `Shape.rect(...)` | Plain shapes |
| `Particles(...)` | A burst of particles: `burst()` |
| `Timer(every: 0.6)` | Something that happens every so often: `fire(dt)` is true when it's time |
| `a.hits(b)` | A collision check |
| `input.tilt`, `input.touches` | The phone's tilt and the fingers on screen |
| `Sound.play("crash.wav")` | A sound effect from `assets/` |

Sprites are [entities](/docs/entities): `for rock in rocks { rock.y += ... }` moves the same rock that's drawn and checked for hits. `input` only exists inside a `game`.

On iOS, touches and Core Motion gravity reach the game; on Android, touches and the gravity sensor (the accelerometer on phones without one). The sensor runs only while a game shows. A headless run has no tilt or touch unless something supplies it.

## Games and screens together

A game can be a screen of its own, as `Play` is, or sit inside any view with `Canvas(Play())`: Dodge's menu shows a second, small game with `Canvas(Drift(), height: 160)`. `go`, `replace`, `back`, `state` and `stored state` work as in apps: Dodge's best score is `stored state` on the app, read as `app.best`, and its store spends `app.coins` on ships.

## Run and package

With the [Android](/docs/android) or [iOS](/docs/ios) dev host installed, from the repository root:

```sh
twila dev --android examples/dodge.twl
twila dev --ios examples/dodge.twl --simulator
```

Use a real phone to try tilt. The browser preview doesn't run games. Images and sounds go in `assets/` in the [project folder](/docs/glossary#project-folder); [dev mode](/docs/dev-mode#native-code-and-assets) explains which files it sends while you work.

Release builds include the game renderer when the program has a `game`, and copy `assets/`: `twila build android examples/dodge.twl`, or `twila build ios examples/dodge.twl --team ABCDE12345` with your own team ID.

## Where it stands

Dodge has run as a release build on an Android phone (a Galaxy S24). It ran at 119 frames a second on the phone's 120 Hz screen, with no dropped frame once a round is running. The run covered touch and tilt steering, sound, the menu's embedded game and every move between the game and the screens. It used 128 MB of memory while playing (145 before a memory pass), over the 60 MB goal, though on this screen even a plain counter app uses 64.5 MB. The [memory record](%GITHUB%/blob/main/bench/results/2026-12-11-galaxy-scg25-game-memory.md) says where it goes. The low-end phone and an iPhone haven't been measured yet, so treat game performance figures as goals there.

Every canvas in an app shares one GPU device. On Android, a game on a screen that another screen covers holds still until it shows again. The coin sparkles (`Particles`) ran in that session, but no screenshot caught one, so particles haven't been confirmed on a phone yet. On iOS these changes compile and haven't run on a phone yet.

**Next:** call your own Swift and Kotlin with [Native modules](/docs/native-modules).
