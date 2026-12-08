A small Twila game: native menus around a GPU canvas, on iPhone and Android from one
codebase. Catch the green orbs with the paddle and dodge the red ones. Drag a finger
to move (or tilt the phone). Three lives; it speeds up the longer you last. The best
score is kept on the phone.

The menu and game over screens are ordinary native screens; `Play` is a `game`, a
canvas with a fixed-step `on tick(dt)` loop. The browser preview shows the screens
but doesn't draw games: run it on a phone or simulator to play.

## Make it yours

- **Tune it** in `app/rules.twl`: fall speed, how often orbs come, the chance of red,
  the paddle's size, lives. The rules are plain functions, so tests check them directly.
- **Change what's drawn** in `Play`'s `view` (`app/screens/play.twl`). It draws plain
  shapes, so there are no images to ship. To use pictures, put PNGs in `assets/` and use
  `Sprite("ship.png", at: (180, 560))` in place of a `Shape`; `Background("sky.png")`
  fills the canvas, and `Sound.play("pop.wav")` plays a sound from `assets/`.
- **Colors** are theme tokens in `app/app.twl` (`.good`, `.bad`, `.sky`), so the menus and
  the canvas match.
- **More to keep** between launches: add `stored state` to the app, as `best` is.
