# Android flinging and chat CPU on a phone (11 Dec 2026)

The two Android perf tasks from the scorecard (docs/07 Phase 8), rechecked
on a real phone instead of the emulator: list flinging (Twila 2.7-4.8 %
late frames on the emulator, React Native and Flutter 0 %) and CPU in the
chat (Twila 0.83 % of a core, Flutter 0.75 %).

**Short version.**

- **Flinging: no user-visible jank on the phone, and on par with React
  Native.** SurfaceFlinger's FrameTimeline counts 0-2 frames per run of
  about 930 where Twila's work missed its deadline (0-0.22 %), React
  Native 0-7 (0-0.72 %). The emulator's "late frames" were most likely the
  pause when a finger lands on a moving list (below), which the old metric
  counted as late. Nothing in Twila was causing it; nothing was changed for
  it.
- **Chat CPU: Twila lost on the phone (1.77 % of a core against Flutter's
  1.50 %), and now wins (1.34 %).** Every message drew two frames; the
  second, identical one came from Android resizing a recycled bubble's
  background in the middle of a draw. Fixed in the host (`TwilaBox`).

Device: Samsung Galaxy SCG25 (Snapdragon 8 Gen 3, SM8650), Android 17,
1080 x 2340, 120 Hz (adaptive: it drops as low as 10 Hz when nothing
moves), 8 GB ([device.txt](raw/2026-12-11-android-scg25/device.txt)). A
high-end phone: the low-end reference phone in docs/06 §1 is still to do.

## Builds

Release builds, arm64-v8a, installed with `adb install -r` (no Play, so no
cloud profiles; the same for every app):

| | |
|---|---|
| Twila | this branch; `twila build android bench/list10k.twl`, `bench/chat.twl` (R8, LTO, `opt-level = "s"`) |
| React Native | 0.88.1 on Expo SDK 58.1.1, Hermes, New Architecture, R8 (`bench/compare.sh build`) |
| Flutter | 3.50.1, Dart 3.14.0, `flutter build apk --release --split-per-abi` |

The React Native apps crashed at launch on a fresh checkout ("Cannot find
native module 'BenchMarker'"): the competitors' `.gitignore` also ignored
the marker module's Android code. It is committed now.

## Method

Scripts: [`bench/android_phone.sh`](../android_phone.sh) (flings, traces,
CPU), [`bench/fling_trace.py`](../fling_trace.py) and
[`bench/fling_trace.cfg`](../fling_trace.cfg) (Perfetto),
[`bench/threads.py`](../threads.py) (CPU per thread). One app at a time,
the phone on USB power, nothing else of ours running.

**Flinging.** Launch, wait 4 s, reset `gfxinfo`, then 40 flings
(`input swipe`, 80 ms, 80 % to 30 % of the height; the chat the other way,
towards older messages), wait 2 s, dump `gfxinfo` and `framestats`. Three
runs per app. Two readings:

1. `dumpsys gfxinfo`'s janky frames: Android's UI toolkit's own count.
   Flutter draws into its own surface, so it has none.
2. A Perfetto trace of the same 40 flings (`sched`, `gfx`, `view`,
   `input`, and `android.surfaceflinger.frametimeline`), read by
   `fling_trace.py`:
   - *app deadline missed*: frames SurfaceFlinger's FrameTimeline marks as
     late because the app's work was late. This is what a person sees.
     FrameTimeline only knows frames that carry a vsync id; Flutter's
     surface doesn't send one on this phone, so Flutter has no number here;
   - *gaps while moving*: time between frames presented (Flutter: between
     frames queued), counting gaps over 1.5 vsync periods (12.5 ms at
     120 Hz), and those left after removing gaps that start at a finger
     going down.

   Tracing loads the phone (the counts above go up for every app), so
   traced runs are compared with traced runs only.

`bench/sf_frames.py`, which the scorecard's "late frames" came from, gets
nothing on Android 17: `dumpsys SurfaceFlinger --list` no longer prints
layer names `--latency` accepts. That is why the traces.

**CPU.** Launch, wait 5 s, read `utime + stime` of the process and of each
thread from `/proc`, wait 60 s (a message a second), read again: ticks per
second as % of one core. Three runs per app. Then once more after
`cmd package compile -m speed-profile -f` for every app (what Play or the
phone's idle job would do), to rule out the JIT as the difference.

**Profiling.** 12 s Perfetto traces of the chat sitting idle (12
messages), with trace sections the host now writes ("Twila tick", "Twila
apply N bytes").

## 1. Flinging list10k

### Before any change

`gfxinfo`, untraced (raw: [before/](raw/2026-12-11-android-scg25/before)):

| Run | Twila frames | Twila janky | React Native frames | React Native janky |
|---|---|---|---|---|
| 1 | 919 | 1 (0.11 %) | 906 | 1 (0.11 %) |
| 2 | 927 | 2 (0.22 %) | 914 | 6 (0.66 %) |
| 3 | 928 | 2 (0.22 %) | 925 | 1 (0.11 %) |

(Twila's run 1 file was overwritten by a trial traced run, kept as
`before-traced/twila-list10k-gfx-trial.txt`; the numbers are from the
console.)

Perfetto, traced (raw:
[before-traced/fling_trace.csv](raw/2026-12-11-android-scg25/before-traced/fling_trace.csv)):

| | Frames | App deadline missed (FrameTimeline) | Long gaps | Long gaps not at a touch-down | `gfxinfo` janky (same runs) |
|---|---|---|---|---|---|
| Twila | 929-936 | **0-2 (0-0.22 %)** | 20-29 | 2-7 (0.22-0.75 %) | 1.35-4.40 % |
| React Native | 946-970 | 0-7 (0-0.72 %) | 0-15 | 0-6 (0-0.64 %) | 0.15-0.62 % |
| Flutter | 772-789 (queued) | n/a | 32-39 | 24-28 (3.05-3.63 %, queue times) | n/a |

### What the emulator's "late frames" were

Twila's long gaps come at touch-downs. Each `input swipe` lands while the
previous fling still moves the list; RecyclerView stops the fling on the
finger going down, and nothing changes on screen until the finger has moved
past the touch slop, so Twila draws nothing for one or two vsyncs. The
trace shows it every time: last fling frame, `MotionEvent DOWN`, no frame,
first drag frame 16-17 ms after the previous one. React Native draws a
frame at the touch-down anyway, so it has no such gap. A frame that shows
what the previous one showed is not a frame anyone sees missing.

`sf_frames.py` counted every gap over 1.5 refresh periods as late. With
40 flings that is 20-29 gaps in about 580 frames on the 60 Hz emulator,
3.4-5 %: the scorecard's 2.7-4.8 %. This wasn't rerun on the emulator
(only the phone was used for this), so it is the likely cause, not a
proven one; the gaps that remain on the phone once touch-downs are left
out (0.22-0.75 %) are where React Native is (0-0.64 %), and the ones looked
at are an injected move event missing in a vsync, the same in both.

### `gfxinfo`'s "slow issue draw commands"

Under a trace `gfxinfo` flags more Twila frames than React Native frames
(1.35-4.40 % against 0.15-0.62 %), all "slow issue draw commands", as on
the emulator. FrameTimeline says those frames were presented on time. In
the trace they are frames where the RenderThread waited in `dequeueBuffer`
for a free buffer (3.9 ms on average in frames over 6 ms, against 1.8 ms
in all frames) while the buffer queue was full ("Buffer Stuffing"): the
app was ahead, not behind. Twila's RenderThread does less than React
Native's (median `DrawFrames` 4.8 ms against 6.4 ms; drawing 2.0 against
2.8 ms a frame) and runs on the same cores (2-4). Without a trace the two
are level (table above).

So the roadmap's diagnosis ("the render thread gets less CPU, or runs on
a slower core") doesn't hold on a phone, and the `twila-background` and
`twila-storage` threads used no CPU while flinging here either.

### After the host change (below)

Same method (raw: [after/](raw/2026-12-11-android-scg25/after),
[after-traced/](raw/2026-12-11-android-scg25/after-traced)):

| | `gfxinfo` janky, untraced | App deadline missed, traced | Long gaps not at a touch-down, traced |
|---|---|---|---|
| Twila list10k | 0.11 %, 0.65 %, 0.11 % | 0, 0, 0 (of 930-937) | 0.85-0.97 % |
| React Native list10k (same session) | 0.11 %, 0.11 %, 0.11 % | | |

No regression. (The `twila-list10k-early-*` files are a first after-run
that dumped `gfxinfo` before the last fling settled, which drops its
smooth tail from the count: 0.45-1.02 %. Same app, a different window.)

## 2. Flinging the chat

Measured after the change only (raw: [after/](raw/2026-12-11-android-scg25/after),
[after-traced/](raw/2026-12-11-android-scg25/after-traced)); `gfxinfo`
here was dumped right after the last fling, for both apps:

| | `gfxinfo` janky, untraced | Frames, traced | App deadline missed, traced | Long gaps not at a touch-down |
|---|---|---|---|---|
| Twila | 2.15 %, 1.34 %, 0.14 % (all "slow issue draw commands") | 951-968 | **0-1 (0-0.10 %)** | 0.54-0.87 % |
| React Native | 0.15 %, 0.44 %, 1.06 % | 1014-1041 | 1-14 (0.10-1.34 %) | 3.63-4.10 % (p99 gap 76-78 ms) |
| Flutter | n/a | 779-814 (queued) | n/a | 3.21-7.38 % (queue times) |

React Native's chat stalls on the JS thread while flinging (p99 gap 76
ms); Twila presents every frame on time. `gfxinfo` again flags Twila's
buffer waits, not late frames.

## 3. CPU in the chat

### Before

| Run | Twila | Flutter | React Native |
|---|---|---|---|
| 1 | 1.80 % | 1.50 % | 9.12 % |
| 2 | 1.73 % | 1.47 % | 9.18 % |
| 3 | 1.78 % | 1.53 % | 9.17 % |

PSS at 65 s: Twila 66-69 MiB, Flutter 119-130, React Native 120-126.
(Higher than the emulator's for every app: the phone's GPU driver maps
more.)

So the emulator's "inside the noise" was a real loss on the phone: 18 %
more CPU than Flutter. Per thread over 60 s (median ticks, 100 a second;
[threads.py](../threads.py)):

| Thread | Twila | Flutter |
|---|---|---|
| main (Twila's UI; Flutter's platform and UI) | 53 | 54 |
| RenderThread (Flutter: `1.raster`) | 33 | 22 |
| binder | 11 | 7 |
| JIT | 6 | 0 |

### Cause

The trace: **22 frames for 12 messages.** Each message drew its frame,
then a second one 1 vsync later (40 ms: the screen idles at 24 Hz) with no
layout and nothing new on screen, which still cost the main thread 1.7 ms,
the RenderThread a full-window redraw (about 4 ms) and SurfaceFlinger a
composition. Flutter draws one frame a message.

The second frame's invalidation (found by logging `onDescendantInvalidated`
in a test build) came from inside the first frame's draw:
`View.draw` → `drawBackground` → `setBackgroundBounds` →
`Drawable.setBounds` → `invalidateSelf` → `invalidate`. The list recycles
a bubble cell for the new message; the bubble's rounded background had the
old message's size; Android resizes a background lazily, while drawing, and
a drawable whose bounds were not empty invalidates its view when they
change. An invalidation during a draw schedules another frame.

### Fix

`TwilaBox.onLayout` sizes each child's background as it places the child
(the same `0, 0, width, height` Android would use), so the draw finds it
already sized and doesn't invalidate. Any view with a background that
changes size benefits, not just bubbles.

After: **12 frames for 12 messages**; RenderThread 93 ms → 51 ms and main
thread 111 ms → 99 ms in the same 12 s window.

### After

| Run | Twila | Twila, compiled (`speed-profile`) | Flutter, compiled | React Native, compiled |
|---|---|---|---|---|
| 1 | 1.35 % | 1.37 % | 1.52 % | 8.73 % |
| 2 | 1.35 % | 1.37 % | 1.52 % | 8.38 % |
| 3 | 1.32 % | 1.38 % | 1.50 % | 8.65 % |

Twila 1.32-1.38 % against Flutter 1.47-1.53 %: **about 11 % less CPU
than Flutter** (medians 1.35 % and 1.52 %), from 18 % more. Per thread (median ticks over 60 s): main 48,
RenderThread 19, binder 3, JIT 5.

Compiling every app with `speed-profile` changed nothing for Twila or
Flutter (Twila's compile came out as `verify`: no profile to compile from,
see below) and took React Native from about 9.15 % to 8.6 %.

### Tried and dropped

- **A baseline profile for the host** (`dev/twila/**` hot paths), so the
  Kotlin that applies op buffers would be compiled at install instead of
  interpreted. It couldn't be shown to help on this phone:
  `profileinstaller` 1.3.1 (which RecyclerView brings) answers
  `RESULT_UNSUPPORTED_ART_VERSION` on Android 17, and a `.dm` built from
  the APK's profile is rejected ("the profile is in the wrong format"). CPU
  stayed at 1.32-1.38 %. Not committed; worth another look with a
  `profileinstaller` that knows Android 17, or through Play.
- Skipping `place()`'s layout request when a view's frame hasn't changed:
  not measured separately, not committed.

## What's left

- **The chat's main thread** is still 0.8 % of a core: per message about
  2.6 ms in the tick (1.2 ms in the runtime and JNI, 1.4 ms applying 60
  bytes of ops), 2.6 ms in RecyclerView's layout (1.1 ms binding the new
  row) and 1.4 ms recording the draw. Much of that is interpreted Kotlin
  (the JIT thread still works 5 ticks a minute); a working baseline
  profile is the next thing to try.
- **The low-end phone.** Everything here is a Snapdragon 8 Gen 3; docs/06
  §1's budgets are for the low-end reference phone.
- **`compare.sh`'s frame numbers** still come from `sf_frames.py` and
  `gfxinfo`; on Android 16 and later `sf_frames.py` sees nothing, and its
  gap count includes touch-downs. `fling_trace.py` is the replacement but
  isn't wired into `compare.sh` yet.
- Flutter's frames can't be judged by FrameTimeline on this phone; its
  queue-time gaps above aren't comparable with the others' present-time
  gaps.

## Reproduce

```
cargo build --release -p twila-cli
target/release/twila build android bench/list10k.twl
target/release/twila build android bench/chat.twl
bench/compare.sh build                  # React Native and Flutter (FRAMEWORKS=...)
adb install -r <each APK>
python3 -m venv .venv && .venv/bin/pip install perfetto
bench/android_phone.sh fling dev.twila.app.list10k twila-list10k out 3 up
bench/android_phone.sh trace dev.twila.app.list10k twila-list10k out 3 up
.venv/bin/python bench/fling_trace.py dev.twila.app.list10k out/twila-list10k-*.pftrace
bench/android_phone.sh cpu dev.twila.app.chat twila-chat out 3
python3 bench/threads.py out twila-chat
```

Packages: `dev.twila.app.<app>`, `dev.twila.bench.rn.<app>`,
`dev.twila.bench.flutter.bench_<app>`. The traces themselves (about 50 MB
each) are not in the repo; the CSVs from them are.
