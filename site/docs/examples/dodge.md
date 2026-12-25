---
title: "Example: Dodge"
description: A game on a GPU canvas with a native menu and store. Steer by tilt or touch, catch coins, buy ships, and keep your best time on the phone.
---

# Dodge

A small game with a native menu and a store. Tilt the phone, or hold a finger down, to steer a ship past falling rocks, which speed up the longer you last. Catch gold coins on the way and spend them on new ships in the store. The menu, the store and the game-over screen are ordinary native screens; the game is a GPU canvas, and the menu has a second, small game inside it. Your best time, your coins and your ships are saved on the phone.

**Level:** next. **Files:** [`examples/dodge.twl`](%GITHUB%/blob/main/examples/dodge.twl) and the pictures and sound in [`examples/assets/`](%GITHUB%/tree/main/examples/assets)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/dodge-menu.webp" alt="The Dodge menu: rocks tumbling across a small starry game at the top, then DODGE, Best: 12s, Coins: 1, and Play and Store buttons." width="390" height="614" loading="lazy"><figcaption>The menu, with a game inside it, on a Galaxy S24.</figcaption></figure>
<figure class="example-shot"><img src="/examples/dodge-art.webp" alt="The game running: a starry background with four grey rocks, a gold coin, a white ship near the bottom, the time, 2s, and the coin count, 0, in gold." width="390" height="692" loading="lazy"><figcaption>Two seconds into a round, on a Galaxy S24.</figcaption></figure>
<figure class="example-shot"><img src="/examples/dodge-store.webp" alt="The store: You have 1 coins, then three ships. Dart is free and Flying; Gold costs 10 coins and Ember 25, each with a Buy button that is greyed out." width="390" height="343" loading="lazy"><figcaption>The store, with too few coins to buy.</figcaption></figure>
</div>

## What you'll learn

- A `game` with a `canvas`, an `on tick(dt)` loop and `draw`.
- Sprites, shapes, particles, `Timer`, `hits`, `input.tilt`, `input.touches` and `Sound`.
- A game inside a native screen with `Canvas(...)`.
- App-wide `stored state`, read and changed from any screen as `app.best`, `app.coins` and `app.owned`.
- A store built from a list of plain `type` values, with buttons that turn off when you can't pay.
- Moving between native screens and a game with `go`, `replace` and `back`.

## Run it

The browser preview shows the menu and the store, but it doesn't run games. Check the file and run its test, then run it on a phone:

```sh
twila check examples/dodge.twl
twila test examples/dodge.twl
```

```text
✓ checked 1 file: no errors
examples/dodge.twl
  ✓ the store sells a ship for coins and flies it (0 ms)
✓ 1 passed
```

The [Games guide](/docs/games#run-and-package) has the commands for Android and iOS. Use a real phone to steer by tilt.

The pictures and the crash sound come from `examples/assets/`, next to the app. They're drawn in code by `examples/assets-src/make.py`, so the repository holds no binary sources for them.

Dodge has run as a release build on a Galaxy S24: 119 frames a second on its 120 Hz screen once a round is running, but 128 MB of memory in play, over the 60 MB goal (a plain counter app uses 64.5 MB on that screen). [Games: where it stands](/docs/games#where-it-stands) has the details.

## Walk through the code

### The app

<<< @/snippets/examples/dodge/app.twl

The app holds what every screen shares, all in `stored state` so it survives restarts: the best time, the coins, the ships you own (a `Set` of picture names) and the one you fly. It has no view of its own; `start Menu` opens the menu.

### The ships for sale

<<< @/snippets/examples/dodge/skins.twl

`theme` adds a colour, `gold`, that both the game and the store can use as `.gold`. Each ship is a plain `type`: a name, its picture and its price. `skins` is the store's stock, made once at the top of the file. See [Types](/docs/types) and [Theming](/docs/theming).

### The menu

<<< @/snippets/examples/dodge/menu.twl

The menu is a normal native screen. `Canvas(Drift(), height: 160)` puts a whole game inside it, 160 points tall, between ordinary views. It reads the shared values as `app.best` and `app.coins`. `go Play` pushes the game on top; `go Store` opens the store.

### A game inside the menu

<<< @/snippets/examples/dodge/drift.twl

`Drift` is a small `game` where rocks drift across and spin. `fit: .cover` fills the space and crops the edges. On Android, when another screen covers the menu, `Drift` holds still until the menu shows again, so it costs nothing while you play.

### The game and its state

<<< @/snippets/examples/dodge/game-state.twl

`game Play` is like a screen, but it draws on a canvas. `canvas(width: 360, height: 640, fit: .contain)` sets the size the game is written for; it's scaled to fit the phone. The ship's picture is whichever ship you fly, `app.skin`. Rocks are sprites, coins are gold circles (`Shape.circle`), and `sparkle` is a burst of particles for each coin caught. Two timers drop rocks and coins.

### The loop

<<< @/snippets/examples/dodge/tick.twl

`on tick(dt)` runs 60 times a second; `dt` is the seconds since the last tick. Each tick:

1. Add `dt` to the time.
2. Steer. The tilt sets the speed; a finger on the screen wins, and the ship heads for it, fast when it's far and slowly as it gets close. `if let finger = input.touches.first` reads the first finger, if there is one. The ship stays between 20 and 340.
3. When a timer fires, drop a rock or a coin at a random spot above the top.
4. Move everything down: rocks faster as time goes on, coins at a steady pace. Drop the ones past the bottom.
5. If a coin touches the ship, count it, move the sparkle to the ship and `burst` it, and take the coin away.
6. If a rock hits the ship, play the crash and `replace` the game with the game-over screen, so Back doesn't return to a finished game.

See [The loop](/docs/games#the-loop) and [Sprites and input](/docs/games#sprites-and-input).

### Drawing

<<< @/snippets/examples/dodge/view.twl

A game's `view` draws in order, back to front: the background, coins, rocks, the ship and the sparkle, then the time and the coins caught, in gold.

### Game over

<<< @/snippets/examples/dodge/game-over.twl

`isRecord` is plain `state`, set once in `on appear`. The comment explains why it isn't `derived`: as soon as `app.best` is updated, a derived "score > best" would flip back to false. The coins from the round go into `app.coins`. **Play again** replaces this screen with a new game; **Menu** goes back.

### The store

<<< @/snippets/examples/dodge/store.twl

One row per ship, from `for s in skins`. Each row ends in one of three things: Flying for the ship you fly, a Fly button for one you own, or a Buy button. `enabled: app.coins >= s.price` greys Buy out until you can pay. Buying takes the coins, adds the ship to `app.owned` and flies it, and every screen that shows these values updates.

### The test

<<< @/snippets/examples/dodge/test.twl

A test can't play the game, but it can open the store: a new player has 0 coins and flies the free ship. See [Tests](/docs/tests).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `game`, `canvas`, `on tick`, `draw` | `Play` and `Drift` | [Games](/docs/games) |
| `Sprite`, `Shape.circle`, `Particles`, `Timer`, `hits` | Ship, rocks, coins, sparkle | [Games](/docs/games#sprites-and-input) |
| `input.tilt`, `input.touches` | Steering | [Games](/docs/games#sprites-and-input) |
| `Canvas(...)` | `Drift` inside the menu | [Games](/docs/games#games-and-screens-together) |
| App-wide `stored state` | `app.best`, `app.coins`, `app.owned`, `app.skin` | [State and stored state](/docs/state#share-state-across-screens) |
| `type` and a list | The store's ships | [Types](/docs/types) |
| `Button(enabled:)` | Buy only when you can pay | [Built-in views](/docs/built-in-views#input) |
| `go`, `replace`, `back` | Moving between screens | [Navigation and screens](/docs/navigation#move-through-the-stack) |
| `Sound` and assets | The crash, from `assets/` | [Dev mode](/docs/dev-mode#native-code-and-assets) |

## Things to try

Run it on a phone with dev mode, so each save shows at once.

1. **More rocks.** Change `Timer(every: 0.6)` to `Timer(every: 0.3)`.
2. **Richer rounds.** In `GameOver`, make it `app.coins += coins * 2`, and the store opens up sooner.
3. **A snappier finger.** Raise the `10` in `(finger.position.x - ship.x) * 10`, and the ship catches up with your finger faster. The `400` does the same for tilt.

## Full source

<<< @/snippets/examples/full/dodge.twl
