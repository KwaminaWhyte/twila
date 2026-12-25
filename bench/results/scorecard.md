# Benchmark scorecard: Twila, React Native, Flutter

8 December 2026, **emulator and simulator**, with the two Android rows
where Twila lost rechecked on a phone on 11 December (Galaxy SCG25,
Snapdragon 8 Gen 3, Android 17: [2026-12-11-galaxy-scg25-android.md](2026-12-11-galaxy-scg25-android.md)).
Launch, memory, chat CPU and flinging were run on that phone again with
alpha.8 on 25 December ([2026-12-25-galaxy-scg25-alpha8.md](2026-12-25-galaxy-scg25-alpha8.md)).
Apart from those rows nothing here was measured on a phone, so no other
number stands in for the reference devices in docs/06 §1 (a low-end
Android phone, a Pixel 8a, an iPhone). Read the rest as a like-for-like
comparison on one machine.

Compose Multiplatform, Nitro UI and Exact were measured on 22 December, on
Android: see [their section](#compose-multiplatform-nitro-ui-and-exact-22-december).
The summary below is against React Native and Flutter.

## Summary

Three apps, the same screens in each framework, release builds, measured
the same way. Each number is the median of 3 rounds; each round's launch
times are the median of 10 cold launches.

| Category | Android emulator | iOS simulator |
|---|---|---|
| Install size | **Twila** (3.9 MiB vs 14.2-15.5 Flutter, 19.5 RN) | **Twila** (4.3 MiB .app vs 13.4-14.9 Flutter, 27.7 RN) |
| Cold start to content | **Twila** (142-162 ms vs 179-193 RN, 204-212 Flutter) | **Twila** (414-462 ms vs 464-479 RN; Flutter not measurable) |
| Cold start to first frame | Mixed: Twila on counter; **React Native** on list10k and chat (its first frame is blank, before the JS bundle renders) | not measured |
| Memory after load | **Twila** (22-28 MiB PSS vs 46-78 RN, 54-63 Flutter) | **Twila** (24-30 MiB vs 26-82 RN; Flutter not measurable) |
| CPU, chat, 1 message/s | Emulator: **Flutter**, narrowly (0.75 % vs Twila 0.83 %, RN 3.25 %). **Phone (11 Dec): Twila** (1.32-1.38 % vs Flutter 1.47-1.53 %, RN 8.4-8.7 %), after a host fix; before it Twila lost there too (1.73-1.80 %) | not measured |
| Frames while flinging | Emulator: Flutter, then React Native, Twila last (2.7-4.8 % "late", most likely touch-down pauses the metric counted). **Phone (11 Dec): Twila level with React Native** on list10k (0-0.22 % of frames late from the app, RN 0-0.72 %) and ahead on the chat (0-0.10 %, RN 0.10-1.34 %); Flutter not measurable the same way | not measured |

On the emulator Twila lost two categories on Android: scrolling
smoothness and CPU in the chat. On a phone neither loss holds (the CPU one
did until a host fix on 11 December); see the perf tasks below. React Native shows its first frame sooner on two apps, but that frame
is an empty view; it shows content 20-38 ms after Twila does.

The Phase 8 exit check ("Twila wins at least 6 of the 8 categories on both
platforms") can't be judged from this: the three newer competitors ran on Android only, no phones, and no agent-cost run.

## The apps

| App | Twila | React Native | Flutter |
|---|---|---|---|
| counter: a title and a button (the hello-world app) | [examples/counter.twl](../../examples/counter.twl) | [react-native/counter](../competitors/react-native/counter/App.tsx) | [flutter/counter](../competitors/flutter/counter/lib/main.dart) |
| list10k: 10,000 rows, each a checkbox and a title, with a ticked count on top | [bench/list10k.twl](../list10k.twl) | [react-native/list10k](../competitors/react-native/list10k/App.tsx) (`FlatList`) | [flutter/list10k](../competitors/flutter/list10k/lib/main.dart) (`ListView.builder`) |
| chat: 2,000 messages in a list opened at the newest, a new message every second, a field and a Send button | [bench/chat.twl](../chat.twl) | [react-native/chat](../competitors/react-native/chat/App.tsx) (inverted `FlatList`) | [flutter/chat](../competitors/flutter/chat/lib/main.dart) (reversed `ListView.builder`) |

Each is written the way the framework's docs suggest: React Native with a
memoised row and `FlatList`, Flutter with `ListView.builder` and Material.
None uses a third-party list library (FlashList, for example), so these are
the frameworks as they come.

## Versions and build settings

| | |
|---|---|
| Machine | Apple M4 Pro, 14 cores, 24 GB, macOS 27.2.1, Xcode 27.2 |
| Android | Emulator `Pixel_8a` AVD: `sdk_gphone64_arm64`, Android 14, arm64-v8a, 1080 x 2400, 60 Hz, 8 GB |
| iOS | iPhone 17 Pro simulator, iOS 26.5 |
| Twila | this repo at `74a03e6` plus this branch; `twila build android` (R8, `opt-level = "s"`, LTO), `twila build ios` |
| React Native | 0.88.1 on Expo SDK 58.1.1 (`expo prebuild`), Hermes, New Architecture; R8 and resource shrinking on (`expo-build-properties`), arm64-v8a only (`-PreactNativeArchitectures=arm64-v8a`) |
| Flutter | 3.50.1 stable, Dart 3.14.0, installed for this run with `brew install --cask flutter`; `flutter build apk --release --split-per-abi`, `flutter build ios --release --no-codesign` |

React Native got the settings a size-minded team would use (R8 on, one
ABI); Flutter's split per ABI does the same.

## Method

All from [`bench/compare.sh`](../compare.sh): `ROUNDS=3 bench/compare.sh build android ios`.
Same commands for every framework; the only code each app adds for the
benchmark is a marker that says "content is on screen" (below).

**Cold start.** Force stop, wait 1 s, clear logcat, `am start -W`; repeated
10 times after one warm-up launch; the median. Two numbers on Android:

- *first frame*: `am start -W`'s `TotalTime`, the first frame Android draws for the activity;
- *content*: `Fully drawn` in logcat, from the same launch intent. Every app
  calls `reportFullyDrawn()` at its first frame with content: Twila's host
  does it already, the React Native apps through a small Expo module
  ([bench-marker](../competitors/react-native/bench-marker)) from the first
  row's `onLayout`, the Flutter apps through a method channel from a
  post-frame callback after `runApp`.

On the simulator: `simctl launch --console-pty`, and each app prints
"content in N ms" from process start (`kinfo_proc` start time) to the
commit of the frame with content, as Twila's host already did. One warm-up
launch, then 10.

**Memory.** Android: `dumpsys meminfo` TOTAL PSS 10 s after launch (chat:
after 60 s, with a message arriving each second). Simulator: `footprint -f
bytes` on the app's process (the simulator runs apps as Mac processes) at
the same times.

**CPU.** Chat only, Android: `utime + stime` from `/proc/<pid>/stat` over
the same 60 s, as a percentage of one core.

**Frames.** Android, list10k and chat: 3 s after launch, reset
`dumpsys gfxinfo`, then 40 flings (`input swipe`, 80 ms, from 80 % to 30 %
of the screen; the chat the other way, towards older messages). Two
readings:

- `gfxinfo`'s janky frames and p90: Android's own measure, but it only sees
  frames drawn by Android's UI toolkit, and Flutter draws into its own
  surface, so it has no gfxinfo numbers;
- SurfaceFlinger's present times for the app's layer
  ([`bench/sf_frames.py`](../sf_frames.py)), which see every app: the gaps
  between frames while the list moves (gaps over 100 ms are idle and left
  out), and *late frames*, gaps over 1.5 refresh periods (25 ms at 60 Hz).

**Size.** The arm64-v8a APK; the iPhone (arm64, `iphoneos`) release `.app`,
and that `.app` zipped as a stand-in for the download. Twila's `.app` is
signed (personal team), the others unsigned; a signature adds a few KB.

## Results, Android emulator

Median of 3 rounds (range across rounds in brackets). Raw:
[raw/2026-12-08-android-sdk_gphone64_arm64](raw/2026-12-08-android-sdk_gphone64_arm64).

### counter

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| APK, arm64 (MiB) | **3.93** | 19.47 | 14.16 |
| Cold start, first frame (ms) | **140.5** (135.5-169) | 144.5 (139-147) | 203.5 (188.5-207.5) |
| Cold start, content (ms) | **142** (136-171) | 179.5 (174-183) | 203.5 (188.5-207.5) |
| Memory, PSS after 10 s (MiB) | **22.1** (21.9-22.4) | 45.9 (45.8-46) | 53.6 (53.6-53.8) |

### list10k

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| APK, arm64 (MiB) | **3.92** | 19.47 | 14.66 |
| Cold start, first frame (ms) | 159 (145-182.5) | **146.5** (138-162.5) | 211.5 (210.5-211.5) |
| Cold start, content (ms) | **161.5** (146.5-184.5) | 182 (172-209) | 211.5 (210.5-211.5) |
| Memory, PSS after 10 s (MiB) | **28.5** (28.5-28.7) | 71 (70.9-71.2) | 57.9 (57.8-58.2) |
| Flinging: janky frames, gfxinfo (%) | 5.29 (0.56-11.88) | **0.28** (0.28-0.28) | n/a |
| Flinging: p90 frame time, gfxinfo (ms) | 17 | 17 | n/a |
| Flinging: late frames, SurfaceFlinger (%) | 4.8 (0.29-11.71) | **0** (0-0) | **0** (0-0) |
| Flinging: p90 between frames, SurfaceFlinger (ms) | 17.9 (17.2-33.6) | 17.5 (17.3-19.5) | **17.2** (17.1-18.4) |
| Flinging: p99 between frames, SurfaceFlinger (ms) | 34.6 (19.7-34.6) | 19.2 (18.9-20.7) | **18** (17.7-19.5) |

### chat

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| APK, arm64 (MiB) | **3.95** | 19.47 | 15.47 |
| Cold start, first frame (ms) | 157.5 (156.5-181) | **145** (145-149.5) | 206.5 (199.5-207.5) |
| Cold start, content (ms) | **159.5** (159-183) | 193 (192-200) | 206.5 (199.5-207.5) |
| Memory, PSS after 60 s at 1 msg/s (MiB) | **28.2** (28.1-28.3) | 77.8 (77.7-77.9) | 62.6 (62.5-62.7) |
| CPU over those 60 s, % of one core | 0.83 (0.48-0.9) | 3.25 (2.48-4.1) | **0.75** (0.73-1.05) |
| Flinging: janky frames, gfxinfo (%) | 2.87 (1.13-3.46) | **0.28** (0.28-4.18) | n/a |
| Flinging: p90 frame time, gfxinfo (ms) | 17 | 17 (17-27) | n/a |
| Flinging: late frames, SurfaceFlinger (%) | 2.65 (0.87-3.25) | **0** (0-5.93) | **0** (0-0) |
| Flinging: p90 between frames, SurfaceFlinger (ms) | 18.2 (17.7-19.1) | 17.6 (17.3-20.3) | **17.2** (17.2-17.4) |
| Flinging: p99 between frames, SurfaceFlinger (ms) | 33.5 (24.6-33.9) | 19.1 (18.4-44) | **18.1** (18-19) |

## Results, iOS simulator

Median of 3 rounds. Raw:
[raw/2026-12-08-ios-simulator-iphone-17-pro](raw/2026-12-08-ios-simulator-iphone-17-pro).
Flutter has no release mode on the simulator (only debug, which is JIT and
not comparable), so its iOS launch and memory are left out; its sizes come
from `flutter build ios --release`.

### counter

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| iPhone .app (MiB) | **4.28** | 27.66 | 13.35 |
| iPhone .app zipped (MiB) | **2.08** | 7.52 | 5.77 |
| Cold start, content, from process start (ms) | **414** (413.1-432.6) | 464.1 (463-467.6) | n/a |
| Memory, footprint after 10 s (MiB) | **23.6** (23.6-23.7) | 26.1 (26-26.1) | n/a |

### list10k

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| iPhone .app (MiB) | **4.26** | 27.66 | 13.96 |
| iPhone .app zipped (MiB) | **2.06** | 7.52 | 6.01 |
| Cold start, content, from process start (ms) | **445.4** (443.1-462.6) | 475.4 (469.1-479.8) | n/a |
| Memory, footprint after 10 s (MiB) | **28.1** (28-28.1) | 36.9 (36.8-37) | n/a |

### chat

| Metric | Twila | React Native | Flutter |
|---|---|---|---|
| iPhone .app (MiB) | **4.29** | 27.66 | 14.85 |
| iPhone .app zipped (MiB) | **2.07** | 7.52 | 6.36 |
| Cold start, content, from process start (ms) | **462.1** (454.7-465.9) | 478.7 (478.6-480.8) | n/a |
| Memory, footprint after 60 s at 1 msg/s (MiB) | **29.7** (27.3-29.9) | 82.3 (79-86.6) | n/a |

On the simulator about 350 ms of every launch is the simulator starting a
process (dyld and the simulator's frameworks) before any app code runs, so
the gaps between frameworks are what to read, not the totals. On an iPhone
17 the chat took 140 ms (bench/results/2026-12-04-iphone-17.md).

## Compose Multiplatform, Nitro UI and Exact, 22 December

The same three apps, Android only, release builds, arm64: Compose
Multiplatform 1.13.0 ([kmp](../competitors/kmp)), Nitro UI 0.7.0
([nitro-ui](../competitors/nitro-ui)) and Expo's Exact 0.1.0, built from its
repository that day ([exact](../competitors/exact)). A new, empty emulator:
Android 14, 1080 x 2400, 60 Hz. Compare these columns with each other, not
with the 8 December tables. Medians of 3 rounds, the range in brackets
where it matters. Raw data: `raw/2026-12-22-android-14-emulator`.

| | Twila | Compose | Nitro UI | Exact |
|---|---|---|---|---|
| APK (MiB): counter, list10k, chat | 4.0, 4.0, 4.0 | **0.8, 0.9, 1.1** | 21.8, 21.9, 21.9 | 7.1, 7.8, 7.8 |
| Cold start, content (ms): counter | 296 (267-313) | 295 (272-327) | 301 (268-311) | **239** (237-278) |
| Cold start, content (ms): list10k | 291 (284-306) | 313 (288-346) | 313 (293-387) | **250** (237-250) |
| Cold start, content (ms): chat | 316 (311-317) | 321 (307-396) | 312 (308-355) | **272** (245-273) |
| Memory, PSS (MiB): counter, list10k, chat | 23.6, 30.0, 29.3 | 23.3, 28.6, 30.3 | 41.4, 52.9, 55.0 | 24.6, 31.9, 30.4 |
| CPU, chat, % of one core | **1.15** (1.08-1.17) | 2.47 (2.10-2.58) | 3.32 (3.28-3.35) | 1.32 (1.23-1.33) |
| Late frames flinging (%): list10k | 9.1 (7.7-10.9) | **3.2** (2.1-6.7) | 8.0 (3.9-8.1) | 7.7 (3.9-9.7) |
| Late frames flinging (%): chat | 10.5 (5.5-11.4) | 2.6 (2.1-3.6) | **0.9** (0.9-2.9) | 8.8 (8.7-9.0) |

- **Twila wins** CPU in the chat. Memory is level with Compose and Exact,
  and a little over half of Nitro UI's.
- **Twila loses** size to Compose, which runs on what Android already has
  while Twila brings a native library of about 3.5 MiB; launch to Exact, by
  40 to 60 ms; and flinging, where it's last on both lists.
- **Flinging needs a phone.** The 8 December emulator run had Twila last too,
  and on a Galaxy S24 it was level with React Native.
- **Not quite the same views.** Nitro UI has no button or checkbox, and
  Exact's Android host doesn't draw its own yet, so those are made of plain
  views, which is less work a row than the platform's checkbox that Twila
  and Compose use. Exact's chat times count from launch, not the clock.
- Nitro UI and Exact are weeks old. Exact calls itself an early preview, with
  Android "ready to try".
- An earlier run the same day, Twila against Compose on another emulator
  (`raw/2026-12-22-android-sdk_gphone64_arm64`), was noisy: that emulator was
  nearly full and another build was running. This run replaces it.

## Where Twila loses: perf tasks

Tasks 1 and 2 were rechecked on a Galaxy SCG25 on 11 December
([2026-12-11-galaxy-scg25-android.md](2026-12-11-galaxy-scg25-android.md)):

- **Task 1, phone:** no user-visible jank. FrameTimeline counts 0-2 frames
  in about 930 where Twila's work was late (React Native 0-7). The
  emulator's late frames were most likely the pause when a finger lands on
  a moving list, which `sf_frames.py` counted as late: Twila draws nothing
  until the finger moves, React Native draws an identical frame.
  `gfxinfo`'s "slow issue draw commands" are the RenderThread waiting for a
  free buffer while ahead, presented on time. Nothing changed for it; the
  low-end phone is still to measure.
- **Task 2, phone:** a real loss there (1.77 % of a core against Flutter's
  1.50 %), from two frames drawn for every message: a recycled bubble's
  background was resized during a draw, which invalidated it and drew a
  second, identical frame. `TwilaBox` now sizes backgrounds at layout:
  1.32-1.38 %, below Flutter.

The emulator notes, as written on 8 December:

1. **Flinging on Android: late frames.** list10k 4.8 % and chat 2.65 % of
   frames late (SurfaceFlinger), p99 about 34 ms (two refresh periods);
   Flutter 0 %, React Native 0 %. Every janky frame gfxinfo counts for Twila
   is "Slow issue draw commands" (the RenderThread sending a frame to the
   GPU), none "Slow UI thread": row binding and layout are not the cost
   (raw `twila-*-gfxinfo.txt`). Suspects: the platform `CheckBox`'s
   animated vector drawable and the bubbles' rounded backgrounds being
   drawn fresh on new cells. Not a cheap fix without a profile: next step
   is a Perfetto trace of list10k on the Pixel 8a and the low-end phone,
   since the emulator draws through the Mac's GPU and may exaggerate it.
   The 4 Dec runs on a Galaxy S24 saw 0.55-1.26 % janky in the chat.
2. **CPU in the chat, Android.** 0.83 % of one core against Flutter's
   0.75 % (ranges overlap: Twila 0.48-0.9, Flutter 0.73-1.05). Within the
   noise of three emulator rounds; recheck on a phone with a longer run
   before working on it.
3. **First frame on Android.** React Native draws its first (empty) frame
   10-13 ms before Twila draws its first frame, which already has the
   content. Not a loss in time to content, which is what users see and what
   docs/06 measures; recorded so nobody reads the first-frame row as a win.

Found and fixed during this run (in this branch):

- **Two Twila apps built one after the other could ship the first one's
  program.** Every app's release build shares one Cargo target folder and
  Cargo knows the app crate by its name, not its folder, so the second
  build reused the first app's library when its sources were older (the
  first list10k and chat APKs here showed the counter). `twila build` now
  marks an app's sources changed when the last build there was another
  app's (`build::claim_target`).
- A half-downloaded NDK (Gradle fetches NDKs on its own; Flutter's build
  did here) was picked as the newest one and failed the build: `twila
  build android` now skips an NDK folder without `source.properties`.

## Caveats

- **Emulators are not phones.** The Android emulator runs arm64 code on an
  M4 Pro, much faster than the low-end phones docs/06 is about, and draws
  through the Mac's GPU. The simulator is a Mac process. Real-device
  numbers, above all on the low-end Android reference phone, are still
  needed before any of this goes in public copy.
- Other agents were building and testing on the same Mac during the runs:
  the first round's Twila list10k flings (11.88 % janky) ran during two
  `cargo` builds at full CPU; rerun alone, the same app gave 0.28 %. Three
  rounds and medians are the defence; the ranges show the spread.
- Launches are "cold" as far as Android and iOS go (process not running),
  but the file cache is warm: neither emulator nor simulator can drop it.
  The same for every framework.
- `Fully drawn` for Flutter equals its first frame: its post-frame callback
  fires before Android reports the first frame, and Android then counts both
  at the first frame. For React Native and Twila the marker comes after.
- Frame stats come from robot flings (`input swipe`), which are steadier
  than a hand; there is no blank-row check here (the 4 Dec phone runs have
  one for Twila).
- iOS: no frame or CPU numbers. The simulator renders with the Mac's GPU,
  so frame times there say nothing about an iPhone.
- Compose Multiplatform, Nitro UI and Exact haven't been built or measured on
  iOS.
- The comparison video's numbers (docs/06 §2) used a different app and
  method; don't set these next to them.

## Reproduce

```
cargo build --release -p twila-cli
ROUNDS=3 bench/compare.sh build android ios
```

`ANDROID_SERIAL` picks the Android device (a phone works the same way),
`IOS_DEVICE` a simulator or a physical iPhone (`xcrun devicectl list
devices`; launch times only, no memory, on a phone), `TWILA_TEAM` signs
Twila's iPhone build. Every command's output lands in
`bench/results/raw/<date>-<platform>-<device>/round-<n>/`, the numbers in
each round's `results.csv`, and `bench/summarize.py` prints these tables.
For one Twila app on a phone: `twila bench app.twl`.
