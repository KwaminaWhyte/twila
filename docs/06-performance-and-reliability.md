# 06 — Performance and Reliability

Rule: **if it isn't measured on a real cheap phone, it isn't done.**

## 1. Reference devices

| Tier | Device | Why |
|---|---|---|
| Low-end Android | An Android Go-class phone with 2 GB RAM (e.g. a Tecno, Itel or Samsung Galaxy A0x model, the kind most of the world buys); ideally one 32-bit `armeabi-v7a` device too | Our core users. If it's smooth here, it's smooth everywhere |
| Mid Android | Pixel 8a | Same phone as the video's benchmark, so numbers compare directly |
| iPhone | Your iPhone (and the oldest iPhone running the minimum iOS we support) | Same comparison for iOS |

Buy the low-end phone in Phase 0. It sits on the desk from day one.

## 2. Budgets

### Benchmark targets (chat-style app, same method as the video)

| Metric | Best in video | Twila target |
|---|---|---|
| Time to content (cold), iPhone | 112 ms, Nitro UI | ≤ 90 ms |
| Time to content (cold), Pixel 8a | 83 ms, Exact | ≤ 70 ms |
| Install size, iPhone | 26 MB, Nitro UI | ≤ 15 MB |
| Install size, Android | 27 MB, Exact | ≤ 12 MB |
| Memory after 60 s, 1 msg/s, iPhone | 22 MB, Exact | ≤ 20 MB |
| Memory after 60 s, 1 msg/s, Pixel | 141 MB, Exact | ≤ 110 MB |
| CPU over the same 60 s, iPhone | 1.5 %, Nitro UI | ≤ 1.5 % |
| Manual scroll to first message | 8 s, Nitro UI | ≤ 8 s |
| Robot fling stress (8 flings/s) | only Exact reached the top every run | reach the top **every** run |
| Blank rows during fling | seen in React Native | **0** |

### Always-on budgets (CI fails if exceeded)

`scripts/budgets.py` holds `twila check` and the editor to theirs on every push, and `--apk` the APK's size every night; the `perf` test holds launch, list rows and state updates on a desktop. The rows that need a low-end phone are checked by hand with `twila bench` until there's one on a runner. (No job has run on GitHub since the account's billing lock; the commands pass locally, 22 Dec 2026.)

| Budget | Limit |
|---|---|
| Hello-world release APK (per ABI) | ≤ 4 MB |
| Hello-world cold start, low-end Android | ≤ 400 ms to content |
| Main-thread time per state update, low-end Android | ≤ 2 ms (p95) |
| Frames on time while scrolling a 10k-row list, low-end Android | ≥ 99 % at 60 Hz |
| Game: Dodge example, low-end Android | steady 60 fps, ≤ 60 MB memory |
| Hot reload (save → visible on device) | ≤ 300 ms |
| `twila check`, 10k lines, incremental | ≤ 300 ms |
| Release build, small app, warm cache | ≤ 90 s |
| Program work while animations, transitions, shared views and Lottie play | 0 functions run per frame (`animations_cost_no_vm_work_per_frame`) |

## 3. Where the speed comes from

1. **AOT native code:** no JS engine, no interpreter warm-up, no bridge
2. **Compile-time reactivity:** a state change runs pre-generated "set this label's text" code; no virtual DOM, no diffing
3. **Same-frame updates:** events, handlers, layout and native view updates all finish inside one frame on the main thread
4. **Synchronous list cells:** the native list asks Rust to fill each recycled cell before drawing it
5. **One JNI crossing per frame** on Android (batched op buffer)
6. **No GC:** reference counting with compiler-removed counts; copy-on-write values; per-frame scratch arena
7. **Images decoded at display size,** with a bounded cache scaled to the device's memory class
8. **Small binaries:** R8 on, dead-code elimination across Twila + runtime, LTO, `opt-level = "s"` for all but the VM and layout, assets compressed and deduplicated
9. **Lazy screens:** code for screens not yet visited isn't initialized until needed

## 4. Benchmark method

Matches the video so results are comparable, then goes further.

- Release builds only, on real devices, airplane mode on, phone rested and cool
- **Launch:** 10 cold launches; measure until messages are actually on screen (not the first, possibly blank, frame); report the median
- **Size:** installed size from the OS settings, plus download size
- **Memory and CPU:** app left open 60 s with one message arriving per second; Android via `dumpsys meminfo` (PSS) and `top`; iOS via Instruments
- **Scrolling:** manual fling-to-top timing, plus the robot stress test (8 flings/s); frame stats via `dumpsys gfxinfo` / Instruments
- **Agent cost:** same prompt, same model, track tokens and dollars until UI tests pass
- Competitors: React Native, Nitro UI, Expo Exact, Flutter, KMP (Compose Multiplatform). Use the open-source chat benchmark from the video where possible; write the Twila version to the same spec.
- `twila bench app.twl` measures one Twila app on the connected phone (a phone before an emulator or the simulator): release build, cold launch to content (median of 10), size, memory after load and frames over 40 flings; it writes `bench/results/<date>-<app>-<device>.md`
- `bench/compare.sh` runs the comparison: the counter, list10k and chat apps in Twila, React Native and Flutter (`bench/competitors/`), measured the same way on Android and iOS, raw output under `bench/results/raw/`. Method and results: [`bench/results/scorecard.md`](../bench/results/scorecard.md)
- **Regression gate:** any metric more than 5 % worse than `main` blocks the merge
- **Runtime costs on the desktop:** `cargo test -p twila-native-tests --release -- --ignored --nocapture perf` times what the hosts call (launch, binding a list row, a state update, copying op buffers) for `bench/` programs on both backends. `TWILA_PERF_ONLY=chat TWILA_PERF_REPEAT=20` makes a run long enough for a profiler

**Comparison (8 Dec 2026, emulator and simulator only):** [`bench/results/scorecard.md`](../bench/results/scorecard.md). Against React Native (Expo) and Flutter on the same three apps, Twila is smallest (3.9 MiB APK against 14-19.5; 4.3 MiB iPhone .app against 13-28), first to content (Android 142-162 ms against 179-212; simulator 414-462 ms against 464-479 for React Native) and lightest (22-28 MiB PSS against 46-78). It loses on smooth flinging on Android: 2.7-4.8 % late frames against 0 % for Flutter and React Native, all of them in the RenderThread's draw, filed as a perf task there; and Flutter's chat CPU is a hair lower (0.75 % against 0.83 %, inside the noise). No phone numbers yet.

**Runtime speed on the desktop (24 Dec 2026, M4 Pro, ADR-068, ADR-070).** Medians in µs, release code; on a phone the gains are about the same, [measured on 25 Dec](../bench/results/2026-12-25-galaxy-scg25-alpha8.md):

| | Before | Now |
|---|---|---|
| list10k: a tick, with `rows.count { it.done }` over 10,000 rows | 450 | 78 |
| `sumLoop`: a loop with arithmetic, 20,000 turns | 1,007 | 34-48 |
| `fib(18)`: calls | 670 | 35-43 |
| `primes` to 3,000 | 1,787 | 73 |
| `orbit`: floats, 5,000 steps | 1,288 | 58 |
| `balls`: a list of records, 200 steps | 1,613 | 640 |
| `sales`: building and grouping records | 445 | 283 |
| `report`: filtering, sorting and adding up 2,000 records | 151 | 90 |
| 20,000 `append`s to a `state` list, in `twila test` | 736,000 | 9,000 |

`cargo test -p twila-native-tests --release -- --ignored --nocapture compute` prints them (`bench/compute.twl`). In the same change the hello-world APK (arm64) went from 4.01 to 3.78 MB, and stored state opens on another thread while Android makes the window: 2 to 3 ms less on the emulator, where a launch takes about 150 ms and varies by 10.

**Where we stood before it (8 Dec 2026):** [`docs/audits/performance-2026-12.html`](audits/performance-2026-12.html), raw numbers in `bench/results/2026-12-08-perf-audit.md`. Hello-world APK 3.92 MB arm64 (budget 4); state update in the chat 27 µs on a desktop; a tick in the 10,000-row list 462 µs on a desktop, most of it the program's own `rows.count { it.done }`, which is likely over the 2 ms budget on a low-end phone. Not yet measured on the reference phones.

## 5. Reliability guarantees

**From the language**
- No null; exhaustive `match`
- Every failure is typed and must be handled (`!`, `try`, `catch`)
- No data races: only values cross threads
- Tasks are cancelled when their screen closes, so no updates to dead screens
- Int overflow traps instead of silently wrapping

**From the runtime**
- Written in Rust; `unsafe` allowed only in the FFI modules (`hosts` glue), each block documented and covered by Miri where possible
- Crash boundary per screen in release builds; the app survives a screen's failure
- Stored state writes are atomic (SQLite transactions); a crash mid-write never corrupts data
- Network: timeouts, retries with backoff and offline detection are on by default in `http`
- Untrusted input can't overflow the stack: JSON nests at most 256 deep and `RichText` HTML 128 deep (deeper text fails to decode, or its tags are read as words); an update bundle's names and lengths are checked before anything is written (ADR-049)
- A panic in the runtime never crosses into Swift or Kotlin: every entry point catches it and shows it as an error; an update that panics before its first screen is rolled back

**From the process**
- Lexer, parser, type checker, formatter and op-buffer decoder fuzzed (`scripts/fuzz.sh`): a minute each on every push, an hour each every night. Each find's input stays in `crates/twila-syntax/test_data/fuzz`
- Property tests for the reactive runtime (any sequence of state changes yields the same UI as a fresh render)
- Snapshot test for every diagnostic; every fix-it applied and recompiled in CI
- Device CI: three examples' tests on an iOS simulator every night (`.github/workflows/nightly.yml`). Android devices (Firebase Test Lab, or your own phones via a runner) are still to do
- Target: **≥ 99.95 % crash-free sessions** across showcase apps

## 6. Testing pyramid

| Layer | Tool | Runs |
|---|---|---|
| Compiler unit tests | `cargo test` | every commit |
| Diagnostics snapshots | `insta` | every commit |
| Twila programs, headless | `twila test` | every commit |
| Budgets | `scripts/budgets.py`, the `perf` test | every push; APK size nightly |
| UI tests with the driver | `twila test --ios`, `twila test --android` | iOS simulator nightly; Android by hand |
| Benchmarks | `twila bench` | by hand, before releases |
| Fuzzing | `scripts/fuzz.sh` | every push, 1 min per target; nightly, 1 h |
| Agent evals | `scripts/eval.sh` | monthly, and after changes to errors or the reference |
