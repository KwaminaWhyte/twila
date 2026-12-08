---
title: "Example: Dodge"
description: A tilt game on a GPU canvas between two native screens, with a timer, sprites, a sound and a best score saved on the phone.
---

# Dodge

A small game. Tilt the phone to steer a ship and dodge falling rocks, which speed up the longer you last. The menu and the game-over screen are ordinary native screens; only the game itself is a canvas. Your best time is saved on the phone.

**Level:** next. **Files:** [`examples/dodge.twl`](%GITHUB%/blob/main/examples/dodge.twl) and the pictures and sound in [`examples/assets/`](%GITHUB%/tree/main/examples/assets)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/dodge-menu.webp" alt="The Dodge menu screen: DODGE, Best: 0s and a Play button." width="390" height="343" loading="lazy"><figcaption>The menu, a native screen, on the iOS simulator.</figcaption></figure>
<figure class="example-shot"><img src="/examples/dodge-art.webp" alt="The game running: a starry background with three grey rocks, a white ship near the bottom and the time, 2s, in the corner, with black bars above and below." width="390" height="848" loading="lazy"><figcaption>Two seconds into a game, on the iOS simulator.</figcaption></figure>
</div>

## What you'll learn

- A `game` with a `canvas`, an `on tick(dt)` loop and `draw`.
- Sprites, a `Timer`, `input.tilt` and `Sound`.
- App-wide `stored state`, read from any screen as `app.best`.
- Moving between native screens and a game with `go`, `replace` and `back`.

## Run it

The browser preview shows the menu, but it doesn't run games. Check the file, then run it on a phone:

```sh
twila check examples/dodge.twl
```

```text
✓ checked 1 file: no errors
```

The [Games guide](/docs/games#run-and-package) has the commands for Android and iOS. A real phone gives real tilt. Dodge has no `test` blocks yet.

The pictures and the crash sound come from `examples/assets/`, next to the app. They're drawn in code by `examples/assets-src/make.py`, so the repository holds no binary sources for them.

## Walk through the code

### The app

<<< @/snippets/examples/dodge/app.twl

The app holds one value every screen shares: the best time, in `stored state`, so it survives restarts. It has no view of its own; `start Menu` opens the menu.

### The menu

<<< @/snippets/examples/dodge/menu.twl

A normal native screen. It reads the shared value as `app.best`. `go Play` pushes the game on top.

### The game and its state

<<< @/snippets/examples/dodge/game-state.twl

`game Play` is like a screen, but it draws on a canvas. `canvas(width: 360, height: 640, fit: .contain)` sets the size the game is written for; it's scaled to fit the phone. The state is the ship, the rocks, a timer that fires every 0.6 seconds and the time survived.

### The loop

<<< @/snippets/examples/dodge/tick.twl

`on tick(dt)` runs every frame; `dt` is the seconds since the last one. Each frame:

1. Add `dt` to the time.
2. Move the ship sideways by the tilt, kept between 20 and 340.
3. When the timer fires, add a rock at a random spot above the top.
4. Move every rock down, faster as time goes on, and drop the ones past the bottom.
5. If any rock hits the ship, play the crash and `replace` the game with the game-over screen, so Back doesn't return to a finished game.

See [The loop](/docs/games#the-loop) and [Sprites and input](/docs/games#sprites-and-input).

### Drawing

<<< @/snippets/examples/dodge/view.twl

A game's `view` draws in order: the background, the rocks, the ship, then the time in the corner.

### Game over

<<< @/snippets/examples/dodge/game-over.twl

`isRecord` is plain `state`, set once in `on appear`. The comment explains why it isn't `derived`: as soon as `app.best` is updated, a derived "score > best" would flip back to false. **Play again** replaces this screen with a new game; **Menu** goes back.

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `game`, `canvas`, `on tick`, `draw` | `Play` | [Games](/docs/games) |
| `Sprite`, `Timer`, `input.tilt`, `Sound` | The ship, rocks and crash | [Games](/docs/games#sprites-and-input) |
| App-wide `stored state` | `app.best` | [State and stored state](/docs/state#share-state-across-screens) |
| `go`, `replace`, `back` | Moving between screens | [Navigation and screens](/docs/navigation#move-through-the-stack) |
| Assets | `assets/` | [Dev mode](/docs/dev-mode#native-code-and-assets) |

## Things to try

Run it on a phone with dev mode, so each save shows at once.

1. **More rocks.** Change `Timer(every: 0.6)` to `Timer(every: 0.3)`.
2. **A gentler start.** Lower the `220` in the rock speed.
3. **A faster ship.** Raise the `400` that multiplies the tilt.

## Full source

<<< @/snippets/examples/full/dodge.twl
