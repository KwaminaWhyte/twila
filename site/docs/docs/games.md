---
title: "Games"
description: "Game runtime, renderer, current host integration and remaining work."
lastUpdated: 1796342400000
prev: {"text": "Building for iOS", "link": "/docs/ios"}
next: {"text": "Native modules", "link": "/docs/native-modules"}
---

# Games

<Badge type="warning" text="In development" />

Games use a fixed-step simulation and a canvas scene rather than a tree of native controls. The runtime, GPU renderer and initial iOS Metal canvas integration are implemented in source. Android canvas integration, audio and the Phase 6 device exit checks are still **Coming later**. This is not yet a complete cross-platform game release workflow.

## Understand the game loop

The repository's [Dodge example](%GITHUB%/blob/main/examples/dodge.kn) combines native menu screens, a saved high score and a game named `Play`. Read it alongside the source assets in `examples/assets/`.

A `canvas(width: 360, height: 640, fit: .contain)` gives the game its coordinate space. `on tick(dt)` advances its state; `dt` is elapsed simulation time in seconds. Multiplying movement speed by `dt` expresses speed per second instead of per rendered frame.

The default simulation rate is 60 ticks per second, with a configurable `tick` argument. The renderer interpolates between simulation scenes for display frames. Keep simulation updates in the tick handler and drawing descriptions in `view`.

## Objects, input and drawing

Sprites are entities: moving a rock obtained from a collection changes that same rock. Dodge advances the falling rocks, removes those outside the play area and checks `hits(ship)` for collisions. `Timer(every: 0.6)` controls spawning through `fire(dt)`.

`input.tilt` supplies device tilt and `input.touches` represents touch input. The iOS canvas forwards touches and Core Motion gravity. A headless runtime has no physical device input unless supplied by its host.

`Background`, `draw` and canvas-positioned `Text` describe the scene. The wgpu renderer implements batched sprites, shapes, particles and a text atlas. The `fit` modes are `.contain` (show all, with bars if needed), `.cover` (fill and crop edges) and `.fill` (stretch).

## Combine games with native UI

A game can be a destination or be embedded through `Canvas(Dodge())`, using the game name appropriate to the program. Normal navigation returns to native menus or results screens. App-owned stored state can retain a best score across launches.

The iOS integration is behind the FFI crate's `game` feature, enabled by default for development builds. Rebuild an older dev host to include the matching Swift canvas sources and runtime. Android and browser preview support must be assessed separately from language-level game checking.

Dodge contains `Sound.play("crash.wav")` as target example code; audio playback is still pending. Do not infer implemented sound from the example compiling. The 60 fps and memory figures in the roadmap are goals until the required device run is recorded.

<!-- TODO: Add the verified end-to-end native game setup and device result once the platform hosts and audio workflow are complete. -->
