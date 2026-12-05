---
title: "Games"
description: "Game runtime, renderer, current host integration and remaining work."
lastUpdated: 1796428800000
prev: {"text": "Building for iOS", "link": "/docs/ios"}
next: {"text": "Native modules", "link": "/docs/native-modules"}
---

# Games

<Badge type="warning" text="In development" />

Games use a fixed-step simulation and a canvas scene rather than a tree of native controls. The fixed-step runtime, wgpu renderer, iOS Metal canvas and Android SurfaceView canvas are implemented in source. Native builds include games and assets, and both phone hosts implement sound effects. The Phase 6 low-end game-performance check remains open. The separate SwiftUI/Compose integration criterion is now marked complete through the [Bank chart](/docs/native-modules#follow-the-bank-chart-implementation); it is not a game-performance result.

## Understand the game loop

The repository's [Dodge example](%GITHUB%/blob/main/examples/dodge.kn) combines native menu screens, a saved high score and a game named `Play`. Read it alongside the source assets in `examples/assets/`.

A `canvas(width: 360, height: 640, fit: .contain)` gives the game its coordinate space. `on tick(dt)` advances its state; `dt` is elapsed simulation time in seconds. Multiplying movement speed by `dt` expresses speed per second instead of per rendered frame.

The default simulation rate is 60 ticks per second, with a configurable `tick` argument. The renderer interpolates between simulation scenes for display frames. Keep simulation updates in the tick handler and drawing descriptions in `view`.

## Objects, input and drawing

Sprites are entities: moving a rock obtained from a collection changes that same rock. Dodge advances the falling rocks, removes those outside the play area and checks `hits(ship)` for collisions. `Timer(every: 0.6)` controls spawning through `fire(dt)`.

`input.tilt` supplies device tilt and `input.touches` represents touch input. The iOS canvas forwards touches and Core Motion gravity; Android forwards touches and accelerometer input. A headless runtime has no physical device input unless supplied by its host.

`Background`, `draw` and canvas-positioned `Text` describe the scene. The wgpu renderer implements batched sprites, shapes, particles and a text atlas. The `fit` modes are `.contain` (show all, with bars if needed), `.cover` (fill and crop edges) and `.fill` (stretch).

## Combine games with native UI

A game can be a destination or be embedded through `Canvas(Dodge())`, using the game name appropriate to the program. Normal navigation returns to native menus or results screens. App-owned stored state can retain a best score across launches.

Both native integrations use the FFI crate's `game` feature, enabled by default for development builds. Rebuild an older Android or iOS dev host to include the canvas and bridge. Release builders detect a game declaration and include the renderer automatically; an ordinary UI app does not need that game feature. The browser preview is not a GPU game host.

## Run and package Dodge

After installing the current [Android](/docs/android) or [iOS](/docs/ios) dev host, run from the repository root:

```sh
kente dev --android examples/dodge.kn
kente dev --ios examples/dodge.kn
```

Choose one platform command for the session; add `--simulator` for an iOS simulator. A physical device supplies actual tilt input. The native dev server sends top-level image and sound files from the `assets/` folder beside the app when the program changes. Its current transfer list excludes nested folders, hidden files and filenames containing whitespace; keep development assets directly in that folder with simple filenames. Hosts currently compare cached file sizes, so same-size replacements may remain cached until the host asset cache is refreshed.

For release builds, use `kente build android examples/dodge.kn` or `kente build ios examples/dodge.kn --team YOURTEAMID`, replacing the team placeholder as in the [iOS guide](/docs/ios). The builders copy non-hidden asset files and folders into the native package. Refer to an asset by its path relative to that `assets/` folder, as Dodge does with `ship.png` and `crash.wav`.

## Play sound effects

`Sound.play("crash.wav")` is implemented through the built-in native bridge. It uses AVAudioPlayer on iOS and SoundPool on Android; see [Device APIs](/docs/device-apis#play-an-effect) for volume, file handling and platform behavior. Headless runs and the web preview log or mock sound calls instead of playing them.

The renderer now bounds temporary frame memory and caches drawing resources, but that implementation change is not a new benchmark result. The 60 fps and memory figures in the roadmap remain goals until the required device run is recorded.

<!-- TODO: Record the required Phase 6 low-end native game performance run. -->
