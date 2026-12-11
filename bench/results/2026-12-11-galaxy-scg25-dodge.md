# Dodge on a phone, Galaxy S24 (SCG25), 11 Dec 2026

Phase 6 game run: `examples/dodge.twl` as a release APK on a real Android
phone, played by a robot for 60 s.

**Not the low-end phone.** The SCG25 is a Galaxy S24 (Snapdragon 8 Gen 3,
8 GB, 1080 x 2340, 120 Hz, Android 17). The roadmap's exit criterion names
the low-end phone, which wasn't run. Frame pacing on a fast phone flatters
Twila; memory doesn't (a 1080p screen needs bigger buffers than a 720p one).

## Results

| Check | Result | Goal |
|---|---|---|
| Frames during play, 60 s session (14 rounds, 46.6 s of play) | 5,548 frames, 119.1 fps on the 120 Hz screen; interval p50/p90/p99 8.33 ms | steady 60 fps |
| Frames over 25 ms (one missed frame at 60 fps) | 5 of 5,548 (0.09 %), 42-92 ms, all in the first 0.25 s of a round | |
| Frames after a round's first 0.25 s over 12.5 ms | 0 | |
| Game code / drawing per frame (the app's own log, 14 rounds) | 0.08-0.09 ms / 1.19-1.33 ms | |
| Memory (PSS) during play | 141-146 MB (12 samples, 5 s apart) | <= 60 MB |
| PSS on the menu (native UI plus the menu's small game) | 78 MB | |
| PSS of a Twila app with no game (`examples/counter.twl`), same phone | 42 MB | |
| CPU over the session | 27 % of one core | |
| APK download size, arm64 | 7.3 MB | |

60 fps holds: the game renders at the screen's 120 Hz with no dropped
frame once a round is running. The memory goal fails by more than double,
on this phone; see [Where the memory goes](#where-the-memory-goes).

## What was proven on the phone

- **Sprites, text, shapes**: the ship, rocks, background and score text
  draw in one wgpu pass (Vulkan on the Adreno 750); gold coins are
  `Shape.circle` (`12-round-5.png`). Screens `03-play.png`, `04-play-20s.png`.
- **Particles: not seen on the phone.** A coin pickup's `burst` ran in the
  session (the coin counted, nothing crashed), but no screenshot caught the
  0.9 s sparkle. Off the phone, the particle simulation has unit tests and
  particles draw as the circles the offscreen GPU test covers.
- **Fixed-step tick and interpolation**: `on tick` runs at 60 Hz and frames
  are drawn at 120 Hz between ticks; per-round logs in `logcat.txt`.
- **`input.touches`**: the robot's `input swipe` drags steer the ship (it
  heads for the finger). Every round in the session was driven this way.
- **`input.tilt`**: the gravity sensor is registered at 50 Hz while a round
  runs and released between rounds (`sensorservice-during-play.txt`); with
  the phone lying slightly tilted and no touch, the ship drifted (first run,
  `00-tilt-*.png`).
- **`Timer`, `hits`**: rocks and coins spawn on timers; 14 crashes ended 14
  rounds; a coin pickup counted (`Coins: 1` after the session).
- **Audio on Android**: each crash called `sound.play` (14 in `logcat.txt`)
  and the phone made a `SoundPool` player with `USAGE_GAME` for the app
  (`audio.txt`). Checked through the platform's audio state, not by ear.
- **`Canvas` inside native UI**: the menu shows a second game, `Drift`, in a
  `Canvas(Drift(), height: 160)` (`01-menu.png`).
- **Navigation between game and screens**: Menu -> Store -> back, Menu ->
  Play -> Game over -> Play again (14 times) -> Menu, system back to the
  menu (from a running game in the first run, from Game over in
  `13-back-to-menu.png`), and a cold restart keeping the best time and coins
  (`stored state`): `08-menu-after.png`, `09-menu-restarted.png`.
- **The demo** ("a game with a native menu, native store screen and saved
  high scores, all in one .twl project"): Dodge now has a store that sells
  ship colours for coins picked up in play (`02-store-empty.png`,
  `10-store-coins.png`). Buying itself is covered by
  `dodge_store_sells_a_ship_for_coins` (headless); the robot only earned
  1 coin, so the phone run didn't buy one.

## Bugs found and fixed

1. **`Canvas(...)` showed nothing, anywhere.** The checker strips the
   trailing underscore from `Canvas(game_:)`'s parameter, so the view
   carried `game`, and the runtime looked for `game_`. Every embedded game
   was dropped silently. Fixed in `twila-runtime`; test
   `a_canvas_shows_a_game_inside_ui`.
2. **A game on a covered screen kept running.** Pushing a screen hides the
   one below (`INVISIBLE`), but its `SurfaceView` keeps its surface, so the
   menu's game ticked and drew at 120 fps under the game and every other
   screen (`covered-game-before-fix.txt`: 1,200 frames of the menu's game in
   the 10 s under Play and Game over).
   `TwilaCanvasView` now pauses when it isn't visible
   (`onVisibilityAggregated`) and resumes where it was. Second run: one
   report for the menu's game, none during the 60 s.
3. **Every canvas made its own GPU device.** About 13 MB of driver memory
   each on this phone. Canvases now share one device (`gpu::Gpu`), released
   with the last canvas. In-game PSS went from 155-159 MB to 141-146 MB.
4. **Particles lost bursts.** When two ticks burst an emitter before the
   next frame, only one burst showed. Every burst since the last frame now
   throws its particles (up to 4 a frame); test
   `bursts_between_frames_all_show`.

## Where the memory goes

From `dumpsys meminfo` (MB, PSS; in play is the last session sample):

| | counter (no game) | Dodge menu | Dodge store (menu below) | Dodge in play |
|---|---|---|---|---|
| Graphics (EGL + GL mtrack) | 23.6 | 45.5 | 77.3 | 99.7 |
| Native heap | 6.8 | 14.9 | 17.1 | 25.0 |
| Code | 4.0 | 7.8 | 7.4 | 7.6 |
| Total PSS | 42.3 | 77.8 | 111.6 | 145.8 |

- The game's own swapchain is about 17 MB (EGL): about four 720 x 1461
  buffers (the canvas draws at 2 pixels a dp).
- Pushing any screen over the menu adds about 20 MB EGL and 12 MB GL with
  no game running (the store column), and it stays: the native host's
  push animation, not the game. The same happens in apps without a game;
  that's a host finding for the general memory budget, not fixed here.
- The shared Vulkan device and the menu game's resources are about 17 MB of
  GL.

A 720p low-end phone needs about half the buffer memory, but even halving
Graphics leaves Dodge near 95 MB in play. The 60 MB goal needs: the push
animation's retained buffers gone, fewer swapchain images, and the game
drawn at fewer pixels a dp on dense screens. Not done here; the exit
criterion stays open.

**Update, same day:** [game memory](2026-12-11-galaxy-scg25-game-memory.md)
found where this goes and took Dodge in play to 128 MB (median, from
145), the menu to 69 and the store to 84. Two corrections to the above:
the counter's 42 MB is a fresh launch that has drawn 2 frames; after 6
taps it is 64.5 MB (the window's 4 buffers, 39 MB, which every app that
draws holds). Of the 32 MB a push keeps, 20 MB is those buffers and about
10 MB is the UI toolkit's cached layer for the push's fade; neither is
the game's. The raw `meminfo-counter-baseline.txt` and `meminfo-menu.txt`
were swapped and are now named for what they hold.

## Not proven here

- The low-end phone (the exit criterion's phone).
- Particles on screen (see above).
- iOS: audio, `Canvas` and the covered-game pause are unverified on an
  iPhone in this run (the iOS host compiles with the shared device).
- 5 frames of 42-92 ms in the first 0.25 s of a round, while the screen
  slides in: likely the push/replace animation moving the `SurfaceView`
  (each round's first frames), not the game's code. Unfixed.

## Method

- Build: `cargo run -p twila-cli --release -- build android
  examples/dodge.twl` (debug-key signed release APK, R8, arm64), installed
  with `adb install -r`; `pm clear` before the run.
- Session: `bench/game_session.py dev.twila.app.dodge 60 <dir> --again
  540,700 --again 540,820`. A finger drags across the bottom of the screen
  (`input swipe`, 450 ms each way), then taps where "Play again" can be.
- Frames: `dumpsys SurfaceFlinger --latency` on each of the app's
  `SurfaceView(BLAST)` layers, polled every 0.4 s (a round's canvas is a new
  layer). Intervals over 100 ms are between rounds and left out.
- Memory: `dumpsys meminfo dev.twila.app.dodge` every 5 s; CPU: utime +
  stime from `/proc/<pid>/stat`.
- Screen states: `uiautomator dump` text and `adb exec-out screencap`.

Raw files: [raw/2026-12-11-galaxy-scg25-dodge/](raw/2026-12-11-galaxy-scg25-dodge/)
(`summary.txt`, `sf-frames.txt`, `meminfo*.txt`, `cpu.txt`, `logcat.txt`,
`audio.txt`, `sensorservice-during-play.txt`, `gfxinfo.txt`, `screens/`).
