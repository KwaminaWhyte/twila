# Performance audit, 8 Dec 2026

Full report with charts: `docs/audits/performance-2026-12.html`.

Machine: Apple Silicon Mac (desktop numbers), Android emulator
`emulator-5554` (arm64, API 36 image), iPhone 17 Pro simulator (iOS 26.5).
Neither emulator is a phone: no number here stands in for the low-end
reference phone in docs/06 §1.

## Runtime on the hosts' path (desktop, `perf` test)

`cargo test -p twila-native-tests --release -- --ignored --nocapture perf`
runs `bench/list10k.twl` and `bench/chat.twl` in `twila_host::App` (what the
iOS and Android hosts call), with `Approx` text measurement. p50 in
microseconds.

| | before | after |
|---|---|---|
| list10k, tick a row's checkbox, native | 700.1 | 461.8 |
| list10k, tick a row's checkbox, VM | 819.5 | 594.2 |
| chat, a message arrives, native | 178.8 | 26.5 |
| chat, a message arrives, VM | 173.6 | 26.3 |
| list10k, bind a row into a recycled cell, native | 7.8 | 6.7 |
| chat, bind a row, native | 15.6 | 13.8 |
| list10k, launch to first frame, native | 4241 | 4020 |
| chat, launch to first frame, native | 1128 | 1176 |
| copy one bind's op buffer (45-93 bytes) | < 0.05 | < 0.05 |

## Sizes (`twila build android`, arm64 / armeabi-v7a APK, MiB)

| | before | after |
|---|---|---|
| examples/counter.twl (hello world, budget 4 per ABI) | 4.05 / 3.30 (already without MapLibre) | 3.92 / 3.23 |
| bench/chat.twl | 16.82 / 12.79 | 3.90 / 3.20 |
| bench/list10k.twl | | 3.91 |

Before: every app carried MapLibre (12.47 MB arm64) whether it showed a
`Map` or not.

## Emulator and simulator (release builds)

| | Android emulator | iOS simulator |
|---|---|---|
| chat, cold launch to content, median | 142 ms (`Fully drawn`, 8 runs: 118-154) | 457 ms from process start, about 90 ms from `didFinishLaunching` (7 runs) |
| chat, memory after 60 s at 1 msg/s | 29.0 MB PSS | |
| chat, CPU over those 60 s | 0.74 % of one core | |
| chat, robot flings | 40 swipes, 576 frames, 0.52 % janky, 0 blank rows in 4 mid-fling captures | 2 runs, top reached each (122 and 134 flings), 0.31 % and 1.23 % late, 0 frames with blank rows |
| list10k, flings | 40 swipes, 586 frames, 0.51 % janky (99.49 % on time), reached row 1,258 | |

## Compiler

| | |
|---|---|
| `twila check examples/` (26 files, 3,687 lines) | 37 ms, median of 7 |
| `twila check` dl-news app (2,620 lines) | 20 ms |
| `twila lsp --bench 10000` (10,314 lines) | open 28 ms; keystroke to errors median 15.9 ms, p95 16.8 ms |
| `twila build android bench/chat.twl`, warm cache | 69 s |
