# Game memory on a phone, Galaxy S24 (SCG25), 11 Dec 2026

Follow-up to [the Dodge run](2026-12-11-galaxy-scg25-dodge.md): where
Dodge's 141-146 MB in play goes, what a pushed native screen keeps, and the
long frames at the start of a round. Same phone (Galaxy S24, SCG25, 1080 x
2340, 120 Hz, Android 17), same release APK build, same robot session.

## Results

PSS in MB (`dumpsys meminfo`). Before: `main` at 4ad8f10a. After: this
branch.

| State | Before | After |
|---|---|---|
| Counter (`examples/counter.twl`), launched | 42.6 | same (no canvas) |
| Counter after 6 taps | 64.5 | same |
| Two native screens, no game: home / after a push / back home / 30 s later | 42.7 / 76.1 / 76.2 / 76.0 | same |
| Dodge menu (native UI with the small game in it) | 77.4 | 69.4 |
| Dodge store pushed over the menu, after 6 s | 115.7 | 103.4 |
| The same store, after 14 s | not sampled (nothing was let go) | 84.1 |
| Dodge menu, back from the store | 117.9 | 106.1 |
| Dodge in play, 12 samples over 60 s: median (min-max) | 144.8 (139.6-156.4) | 128.1 (110.0-134.5) |
| Dodge at the end of the session | 155.2 | 128.2 |
| Frames over 25 ms in 14 rounds | 4 (42-92 ms) | 0, 2, 1, 1 in four runs (33-67 ms) |
| A round's canvas ready (UI thread) | 35 ms | 4-6 ms |
| First canvas (a new GPU device) | 31-33 ms | 14-16 ms |

Play holds 119.9 fps on the 120 Hz screen after as before; CPU 29 % of a
core (28 % before).

The 60 MB goal is not met, and on this phone no app that draws meets it:
the counter is 64.5 MB once it has drawn a few frames (see the window's
buffers below). The exit criterion stays open; see
[What's left](#whats-left).

## The 32 MB a pushed screen keeps

Two plain native screens, no game (`pushy/pushy.twl` in the raw files):
a push takes PSS from 42.7 to 76.1 MB, and it stays after going back and
30 s idle. Two causes, neither the game's:

- **19.6 MB (EGL mtrack): the window's own buffers.** Android's UI
  toolkit (HWUI) draws the window into 4 buffers of 1080 x 2340 (9.7 MB
  each); PSS counts one once the GPU has drawn into it. A fresh app has
  drawn 2 frames, so the counter shows 2 buffers (42.6 MB); 6 taps on its
  button draw enough frames to use all 4 (64.5 MB), with no push.
  Android's Settings app holds the same 4 buffers (40 MB EGL). The push
  only draws frames; any 4 frames do it. This is the platform's cost of a
  window this size, the same for any Android app.
- **9.5 MB (GL mtrack): the push's fade.** A pushed screen comes in from
  25 % of the width while fading in from 0. Fading a whole screen draws it
  into an offscreen layer the size of the screen, and HWUI then keeps that
  texture in its GPU cache as purgeable scratch memory (`gfxinfo`:
  `TextureRenderTarget: 9.30 MB`, "9.48 MB is purgeable"; this phone's
  cache budget is 121 MB). It isn't released after 30 s idle, nor after
  more frames draw (`pushy-taps`); it goes when Android trims the app's
  memory (background, memory pressure), and the next fade reuses it, so
  it doesn't grow. **Not changed:** without the offscreen layer, a fading
  screen's overlapping views show through each other mid-fade (a button's
  label over its background), which changes how every push looks. A
  slide with no fade would avoid it; that is a design change for the
  Android host's transitions, not made here.

Dodge's store added more on top, which is fixed:

- **3.2 MB: the menu's game under the store.** A canvas on a covered
  screen was paused, but its `SurfaceView` kept its surface: 4 buffers of
  592 x 320. A covered canvas now lets its surface go
  (`TwilaCanvasFrame`), and its GPU resources with it; showing again
  makes them again (3.6-10 ms on a live device), and the game goes on
  where it was.
- **12 MB GL + 5 MB native: the GPU device, with no game in sight.** The
  device now goes 10 s after the last canvas (HWUI's own GPU context
  timeout on this phone is also 10 s, `gfxinfo`'s memory policy), and the heap's free pages are
  handed back (`mallopt(M_PURGE)`, what Android does on a memory trim):
  the store is 84.1 MB at 14 s. A game back within 10 s reuses the device;
  after that, the first canvas makes a new one (27-28 ms, once).

## Where Dodge's memory goes in play

After, end of session (`dodge-after/meminfo-after-session.txt`,
`gfxinfo-after-session.txt`), MB:

| | MB | What |
|---|---|---|
| Window buffers (EGL) | 38.9 | 4 x 1080 x 2340, HWUI's; any app that has drawn |
| Game swapchain (EGL) | 17.1 | 4 x 720 x 1461 (the canvas draws at 2 px a dp) |
| HWUI GPU cache (GL) | 11.6 | 9.5 of it the last fade's layer (above) |
| wgpu's GPU memory (GL) | 8.0 | 2 blocks of 4 MB; 2.2 MB used (`GPU memory` in the log) |
| GPU device, driver side (GL) | about 9 | the Vulkan device itself |
| Native heap | 20.4 | runtime, Vulkan driver |
| Code, Java, stacks, other | about 23 | |
| Total | 128.2 | |

Before, the same session ended at 155.2: the menu's canvas kept its 4
buffers under the game (3.2 MB EGL), wgpu reserved 12 MB for 5 MB used,
both canvases held their own copy of `space.png`, the game's glyph atlas
was 1 MB (and 1 MB more in the app's heap), a second HWUI layer was cached (20.9 MB), and
wgpu's GLES backend had made an EGL context at start though the phone
draws with Vulkan.

**Tried, no gain:** asking wgpu for 1 frame of latency instead of 2: the
swapchain stayed 4 images (the fewest wgpu and Android's Vulkan
swapchain give on this phone). Reverted.

## The round-start frames

Before: each round's new canvas was made inside the `replace`
transition's traversal, 35 ms on the UI thread (Perfetto, one per round:
swapchain 3-4 ms, `vkCreateGraphicsPipelines` 6-9 ms, the image decoded
again, the rest of the renderer). Canvases on one device now share the
pipeline, layouts, sampler and images, so a round's canvas is ready in
4-6 ms.

The long frames went from 4-5 per 14 rounds to 0-2 (four runs), not to
none. They aren't late frames from the game: in the trace the app queued
every frame on time and SurfaceFlinger latched the canvas's buffer every
8.3 ms through a 91.7 ms "gap" (`dodge-before/trace-round-start.txt`).
The gap is frames that `dumpsys SurfaceFlinger --latency` reports without a
present time while the new screen comes in; whether the person sees
anything then is not established. Unresolved.

## What's left

- **The 60 MB goal, as written, can't hold on a 1080 x 2340 phone:** the
  window's buffers are 39 MB in any app that has drawn. On a 720 x 1600
  low-end phone they are 4 x 4.4 MB, and the game's swapchain shrinks with
  the screen too. The low-end phone run decides it; until then the honest
  measure on this phone is the counter plus 64 MB.
- The fade layer (9.5 MB, cached): a slide-only push on Android would
  drop it, at the cost of the current look.
- Rendering the game below 2 px a dp would cut the 17 MB swapchain; not
  done (text and shape edges get softer; it would need an ADR).
- The round-start "gaps" above.
- iOS: the shared renderer's changes reach it too (shared pipeline and
  images, 4 MB allocator blocks, the growing atlas, no GLES instance); the
  iOS host compiles; not measured on an iPhone. The covered-canvas
  release and the idle device timer are Android only.

## Method

- Build: `cargo run -p twila-cli --release -- build android
  examples/dodge.twl` (and `examples/counter.twl`, `pushy.twl`), release
  APK, arm64, `adb install -r`, `pm clear` first.
- States: `bench/game_memory.sh dodge <apk> <out> 60` (menu, store at 6
  and 14 s, menu, the robot session, the end); each snap is `dumpsys
  meminfo` and `dumpsys gfxinfo` (the window's and canvases' gralloc
  buffers, HWUI's GPU cache). The counter: 6 taps 0.7 s apart.
- Play: `bench/game_session.py`, as in the first run (PSS every 5 s,
  `--latency` frames, CPU).
- Trace: Perfetto with `bench/fling_trace.cfg`'s data sources plus the
  `dalvik`, `wm`, `am` and `hal` categories, 24 s of play.
- wgpu's own memory: the per-game log line now ends with `GPU memory <used>
  of <reserved> MB in blocks of [...]`.

Raw files: [raw/2026-12-11-galaxy-scg25-game-memory/](raw/2026-12-11-galaxy-scg25-game-memory/):
`dodge-before`, `dodge-after`, the steps between
(`dodge-step1-covered-canvas-and-shared-kit`, `dodge-step1-run2`,
`dodge-step2-vulkan-only`), `counter`, `pushy`, `pushy-taps`,
`settings-window-buffers.txt`.
