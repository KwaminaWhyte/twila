- `app/app.twl`: the theme (the canvas uses its colors too) and `stored state best`, the best score,
  read anywhere as `app.best`. `start Menu()`.
- `app/rules.twl`: the game's numbers (`width`, `paddleY`, `startLives`) and rules (`fallSpeed`, `spawnEvery`,
  `redChance`, `caught`, `keepIn`) as plain functions, with tests. Change the feel of the game here.
- `app/screens/menu.twl`: `Menu`, the native title screen; Play does `go Play()`.
- `app/screens/play.twl`: `Play`, a `game`: `canvas(...)`, state of `Shape`s and `Particles`, `on tick(dt)`
  moves things, `view` draws them with `draw`. `input.touches` and `input.tilt` steer. Out of lives, it does
  `replace GameOver(score:)`.
- `app/screens/game-over.twl`: `GameOver(score:)`, a native screen; it updates `app.best`. Play again replaces it
  with a new `Play`; Menu goes back.
- Games only exist inside a `game` (`input` too). Tests can't touch the canvas: they use `wait(seconds)` to let
  the game run, and test the rules in `rules.twl` directly.
