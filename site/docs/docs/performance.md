---
title: "Performance and benchmarks"
description: "twila bench on your phone, the scorecard against React Native, Flutter, Compose Multiplatform, Nitro UI and Exact, and the first results from a real phone."
lastUpdated: 1796947200000
prev: {"text":"Crash reports and logs","link":"/docs/crashes"}
next: {"text":"App configuration","link":"/docs/app-configuration"}
---

# Performance and benchmarks

Twila apps are native: the program is compiled ahead of time, views are the platform's own, and lists fill their rows as they scroll. This page shows how to measure your app on a phone, and how Twila compares with React Native and Flutter on the same three apps.

## Measure your app

`twila bench` builds the app for release, installs it on the connected phone and measures it:

```sh
twila bench app.twl            # a connected phone first, else an emulator or the simulator
twila bench app.twl --android  # or --ios
twila bench app.twl --runs 20 --minute
```

| Measure | Android | iPhone |
| --- | --- | --- |
| Cold launch | The median of `--runs` launches (10), each after a force stop: the first frame (`am start -W`) and the first frame with content (`Fully drawn`) | From process start to the first frame with content |
| Size | The APK for the phone's ABI | The `.app` |
| Memory | `dumpsys meminfo` total PSS, 10 s after launch (`--minute`: 60 s) | The footprint 5 s after launch (`--minute`: CPU and footprint over 60 s) |
| Frames | For an app with a `List`: 40 flings, janky frames and frame times from `dumpsys gfxinfo` | |

It writes the numbers and the raw output to `bench/results/<date>-<app>-<device>.md`. An emulator or the simulator runs on your computer's CPU and GPU, so the file says so: use those numbers to compare one change with another, not to promise anything about phones.

## The scorecard

`bench/compare.sh` builds the same three apps in Twila, React Native (Expo, release build) and Flutter (release build), and measures each the same way:

- **counter**: a title and a button, like [examples/counter.twl](https://github.com/KwaminaWhyte/twila/blob/main/examples/counter.twl)
- **list10k**: 10,000 rows, each a checkbox and a title, with a count of ticked rows
- **chat**: 2,000 messages in a list that opens at the newest, a new message every second, and a field to send your own

The full method, every number and the raw data are in [bench/results/scorecard.md](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/scorecard.md).

### First results

Measured on 8 December 2026 on an Android emulator (Android 14, arm64) and the iPhone 17 Pro simulator, on one Mac. **These are not phone numbers.** Emulators run on a fast computer, so read them as a comparison between frameworks, not as what a phone does. Medians of 3 rounds, each round's launch times the median of 10 cold launches.

| Android emulator | Twila | React Native | Flutter |
| --- | --- | --- | --- |
| APK size, arm64 | **3.9 MiB** | 19.5 MiB | 14.2-15.5 MiB |
| Cold start to content: counter, list10k, chat | **142, 162, 160 ms** | 180, 182, 193 ms | 204, 212, 207 ms |
| Memory after load (PSS): counter, list10k, chat | **22, 29, 28 MiB** | 46, 71, 78 MiB | 54, 58, 63 MiB |
| Chat CPU, a message a second | 0.83 % | 3.25 % | **0.75 %** |
| Late frames while flinging: list10k, chat | 4.8 %, 2.7 % | **0 %, 0 %** | **0 %, 0 %** |

| iOS simulator | Twila | React Native | Flutter |
| --- | --- | --- | --- |
| iPhone .app size | **4.3 MiB** | 27.7 MiB | 13.4-14.9 MiB |
| Cold start to content, from process start | **414-462 ms** | 464-479 ms | no release mode on the simulator |
| Memory after load: counter, list10k, chat | **24, 28, 30 MiB** | 26, 37, 82 MiB | no release mode on the simulator |

Against these two on the emulator, Twila is smallest, shows content first and uses the least memory. It was behind on smooth flinging on Android, and Flutter's chat used a little less CPU. Both were rechecked on a phone.

### Against Compose Multiplatform, Nitro UI and Exact

Measured on 22 December 2026 on a clean Android 14 emulator, medians of 3 rounds. It's another emulator than the tables above, so compare only these columns.

| Android emulator | Twila | Compose Multiplatform | Nitro UI | Exact |
| --- | --- | --- | --- | --- |
| APK size, arm64 | 4.0 MiB | **0.8-1.1 MiB** | 21.8-21.9 MiB | 7.1-7.8 MiB |
| Cold start to content: counter, list10k, chat | 296, 291, 316 ms | 295, 313, 321 ms | 301, 313, 312 ms | **239, 250, 272 ms** |
| Memory after load (PSS): counter, list10k, chat | 24, 30, 29 MiB | 23, 29, 30 MiB | 41, 53, 55 MiB | 25, 32, 30 MiB |
| Chat CPU, a message a second | **1.15 %** | 2.47 % | 3.32 % | 1.32 % |
| Late frames while flinging: list10k, chat | 9.1 %, 10.5 % | **3.2 %**, 2.6 % | 8.0 %, **0.9 %** | 7.7 %, 8.8 % |

Twila uses the least CPU in the chat, and its memory is level with Compose and Exact. Compose's apps are far smaller, Exact opens faster, and Twila is last at flinging. The flinging hasn't been checked against these three on a phone yet. None of them has been measured on iOS.

### On a phone

On 11 December the two Android rows Twila lost were run again on a Galaxy S24 (model SCG25: Snapdragon 8 Gen 3, 8 GB, a 120 Hz screen, Android 17). It's a fast phone, not the low-end phone the goals are set for, so these numbers say how Twila compares, not that it meets the goals.

| Galaxy S24 | Twila | React Native | Flutter |
| --- | --- | --- | --- |
| Chat CPU, a message a second | **1.32-1.38 %** | 8.4-8.7 % | 1.47-1.53 % |
| Frames late from the app while flinging: list10k | **0-0.22 %** | 0-0.72 % | can't be measured the same way |
| Frames late from the app while flinging: chat | **0-0.10 %** | 0.10-1.34 % | can't be measured the same way |

- **Chat CPU.** On the phone Twila lost at first, 1.73-1.80 % against Flutter's 1.47-1.53 %: every message drew a second, identical frame. The cause was in the Android host (a recycled bubble's background resized during a draw), and fixing it put Twila about 11 % below Flutter.
- **Flinging.** No jank anyone would see, level with React Native. Late frames are counted by Android's own FrameTimeline: frames that missed their deadline because the app was late. The emulator's late frames were most likely the pause when a finger lands on a moving list, which the old count took for a late frame.

Every number, the method and the raw files are in [the phone run's record](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/2026-12-11-galaxy-scg25-android.md).

On 25 December the same phone ran alpha.8 against the same React Native and Flutter builds. It was charging and warm (38 to 41 °C), and the apps took turns.

| Galaxy S24, alpha.8 | Twila | React Native | Flutter |
| --- | --- | --- | --- |
| Cold start to content: list10k, chat | **125, 118 ms** | 160, 167 ms | 172, 166 ms |
| Cold start to the first frame, content or not: list10k, chat | 124, 117 ms | **114, 114 ms** | 172, 166 ms |
| Memory (PSS): list10k, chat | **51, 69 MiB** | 113, 131 MiB | 140, 130-142 MiB |
| Chat CPU, a message a second | **1.10-1.12 %** | 8.6-8.8 % | 1.48 % |
| Frames late from the app while flinging: list10k, chat | **0-0.11 %**, **0-0.10 %** | 0-0.42 %, 0.30-0.97 % | can't be measured the same way |

React Native puts a frame on screen 3 to 10 ms sooner, but it has no content yet. [The 25 December record](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/2026-12-25-galaxy-scg25-alpha8.md) also compares alpha.7 with alpha.8, and has a list change that alpha.8 still did slowly. [alpha.9](/blog/alpha-9) fixed it.

### A game on a phone

The [Dodge](/examples/dodge) game ran as a release build on the same phone, played by a script for 60 seconds. The goal for games is a steady 60 frames a second in 60 MB or less, on the low-end phone.

| Dodge, Galaxy S24 | Result | Goal |
| --- | --- | --- |
| Frames a second in play | 119 on the 120 Hz screen | a steady 60 |
| Frames over 12.5 ms once a round is running | 0 (the only slow ones, 5 of 5,548, came in a round's first quarter second) | |
| Memory in play (PSS) | **128 MB (was 145): misses the goal** | 60 MB or less |
| APK download size, arm64 | 7.3 MB | |

Frame rate meets the goal on this phone. Memory doesn't. A second pass cut play from 145 to 128 MB: a covered game gives back its buffers, the GPU device is let go when no game is on screen, and games share their shaders and images. Most of what's left is the screen's size: at 1080x2340, Android's own window buffers are 39 MB for any app, and a plain counter app reaches 64.5 MB here. So the 60 MB goal can only be judged on the low-end phone it was set for. Details are in [the memory run's record](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/2026-12-11-galaxy-scg25-game-memory.md).

Still to come: the same runs on a low-end Android phone, which is what the goals are for, and on an iPhone.

**Next:** settings for release builds in [App configuration](/docs/app-configuration).
