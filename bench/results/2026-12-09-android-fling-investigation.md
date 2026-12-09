# Android fling jank: what it isn't (9 Dec 2026)

The scorecard has Twila last on flinging a long list on Android (2.7-4.8 % late frames, React Native and Flutter 0 %). This records one investigation on the Android emulator (emulator-5554, 1080 x 2400, Apple silicon host), so the next one starts here. **Not fixed yet.**

Method: 40 flings (`input swipe`, 80 ms, 80 % to 30 % of the height) per run, `dumpsys gfxinfo` after each run; `atrace gfx view hwui` over 14 flings for the render thread.

| App (release builds) | Janky frames per run | "Slow issue draw commands" | Slow UI thread |
|---|---|---|---|
| React Native `list10k` | 0-1 (0-0.06 %) | 0-1 | 0 |
| Twila `list10k` | 15-20 (0.84-1.12 %) | 14-20 | 0-1 |
| Twila, same list with `Text` for the checkbox | 12-17 (0.67-0.95 %) | 12-17 | 0 |

What it isn't:

- **Binding rows.** The adapter logs any bind over 8 ms: none in 40 flings. The UI thread missed 0-1 frames per run.
- **The `CheckBox`** (animated drawable, ripple). Text-only rows jank as much.
- **Redraws while idle.** Neither app draws a frame in 5 s idle.
- **The window.** Same layers in SurfaceFlinger, no translucent or wide-colour window, neither APK debuggable, both target SDK 36.
- **What's drawn.** The render thread issues the same Skia operations per frame (4 `AtlasTextOp`, 2 `FillRectOp`).

What it is, so far: Twila's render thread takes about twice as long on everything, not just drawing (`DrawFrames` 3.5 ms against 1.6 ms, `eglSwapBuffers` 2.1 against 0.7, even `reportMetricsWithPresentTime` 0.07 against 0.01). Frames over 12 ms: 23 against 0. That pattern suggests the render thread gets less CPU, or runs on a slower core, in Twila's process, rather than drawing more.

Thread priorities: Twila's `twila-storage` and three `twila-background` threads run at nice -10, the render thread's priority (React Native's workers: -4 to 0). Over 20 flings they used no CPU, so they don't cause this jank, but they should drop to a background priority: a storage write or background job during a scroll would compete with drawing. The render thread and main thread used 155 and 135 ticks.

Next steps:

1. A Perfetto trace with `sched` to see where the render thread runs and what preempts it (the Rust runtime's threads, `twila-background`).
2. Lower the Rust worker threads to a background priority (above), then measure again.
3. Repeat on a real low-end phone: the emulator encodes GL through the host, which can magnify a CPU difference.
