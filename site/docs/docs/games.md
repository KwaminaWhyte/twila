---
title: "Games"
description: "A canvas, a tick loop, sprites and sound. In development."
lastUpdated: 1796601600000
prev: {"text":"Over-the-air updates","link":"/docs/updates"}
next: {"text":"Native modules","link":"/docs/native-modules"}
---

# Games

<Badge type="warning" text="In development" />

A `game` is a canvas scene with a tick loop, drawn on the GPU, that sits alongside your native screens. This is the game from the [Dodge example](%GITHUB%/blob/main/examples/dodge.twl):

<<< @/snippets/dodge-play.twl

Tilt the phone to steer the ship. Rocks fall faster over time, and a hit plays a sound and replaces the game with the Game Over screen.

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

Sprites are [entities](/docs/entities): `for rock in rocks { rock.y += ... }` moves the real rock, the same one that's drawn and checked for hits. `input` only exists inside a `game`.

On iOS, touches and Core Motion gravity reach the game; on Android, touches and the accelerometer. A headless run has no tilt or touch unless something supplies it.

## Games and screens together

A game can be a screen of its own, as `Play` is, or sit inside any view with `Canvas(Play())`. `go`, `replace`, `back`, `state` and `stored state` work as in apps: Dodge's best score is `stored state` on the app, read as `app.best`.

## Run and package

With the [Android](/docs/android) or [iOS](/docs/ios) dev host installed, from the repository root:

```sh
twila dev --android examples/dodge.twl
twila dev --ios examples/dodge.twl --simulator
```

A real phone gives real tilt. The browser preview doesn't run games. Images and sounds go in `assets/` in the [project folder](/docs/glossary#project-folder); [dev mode](/docs/dev-mode#native-code-and-assets) explains which files it sends while you work.

Release builds include the game renderer when the program has a `game`, and copy `assets/`: `twila build android examples/dodge.twl`, or `twila build ios examples/dodge.twl --team ABCDE12345` with your own team ID.

## Where it stands

The fixed-step runtime, the wgpu renderer, the iOS Metal canvas, the Android SurfaceView canvas and sound on both phones work in development. The roadmap's game performance goal, a steady 60 fps on the low-end phone, hasn't been measured on a device yet, so treat any game performance figure as a goal.

<!-- TODO: Record the required Phase 6 low-end native game performance run. -->

**Next:** call your own Swift and Kotlin with [Native modules](/docs/native-modules).
