# alpha.8 on a phone (25 Dec 2026)

alpha.8's speedups (ADR-068, ADR-070) were measured on a Mac. These are
the same things on a phone, with alpha.7 beside alpha.8, and the React
Native and Flutter apps from the [11 December run](2026-12-11-galaxy-scg25-android.md).

**Short version.**

- **The program's own code is much faster**, by about as much as on the Mac:
  numbers 23 to 70 times, a tick in the 10,000-row list 7 times.
- **Launch is the same as alpha.7**, 1 to 4 ms apart, which is less than
  the runs vary. Twila shows content about 35 to 50 ms before React Native
  and Flutter; React Native's first frame, still without content, comes 3 to
  10 ms before Twila's.
- **Chat CPU 1.1 %**, Flutter 1.5 %, React Native 8.7 %. Same as alpha.7.
- **Flinging: no change that stands out from the noise.**
- **One claim didn't hold in release code.** `rows[i].done = !rows[i].done`
  over 20,000 rows still copied the list each time: 3.6 s in alpha.7 and in
  alpha.8. Fixed after alpha.8: 0.014 s.

## Conditions

Samsung Galaxy SCG25 (Snapdragon 8 Gen 3), Android 17, 1080 x 2340,
120 Hz, 8 GB. A fast phone, not the low-end reference phone of docs/06 §1.

- The phone was charging and warm: 37.7 °C at the start, 40.6 °C at the
  hottest, with Android's thermal status going from 0 to 1 (light) during
  the launches ([temp.csv](raw/2026-12-25-android-scg25-alpha8/temp.csv),
  [heat.txt](raw/2026-12-25-android-scg25-alpha8/heat.txt)). Apps took
  turns, so the heat falls on all of them; the times may be a little slow.
- For launch, flinging, CPU and memory, every app was compiled with
  `cmd package compile -m speed -f`: fresh installs were `verify` and the
  older ones `speed-profile`, which wouldn't have been fair.
- alpha.7 is Homebrew's (`4ca2ce6d`), alpha.8 is `3844daf`. React Native and
  Flutter are the 11 December builds.

## Launch

Cold, 12 rounds, apps in a different order each round. Median (range), ms.

| | First frame | First frame with content |
|---|---|---|
| hello, alpha.7 | 103 (91-113) | 104 (92-114) |
| hello, alpha.8 | 101 (85-126) | 102 (86-127) |
| list10k, alpha.7 | 125 (119-143) | 126 (119-144) |
| list10k, alpha.8 | 124 (116-139) | 125 (117-140) |
| list10k, React Native | 114 (102-121) | 160 (141-178) |
| list10k, Flutter | 172 (153-194) | 172 (153-194) |
| chat, alpha.7 | 121 (109-135) | 122 (111-136) |
| chat, alpha.8 | 117 (108-127) | 118 (109-128) |
| chat, React Native | 114 (99-121) | 167 (154-176) |
| chat, Flutter | 166 (154-179) | 166 (154-179) |

## The program's own code

`twila-native-tests`' `perf` tests, built for arm64 and run on the phone:
three rounds, alpha.7 and alpha.8 in turn. Median of the rounds' medians, µs,
release code.

| | alpha.7 | alpha.8 | |
|---|---|---|---|
| `sumLoop` | 1,904 | 27 | 70x |
| `fib(18)` | 1,217 | 36 | 34x |
| `primes` to 3,000 | 3,605 | 155 | 23x |
| `orbit` | 2,687 | 84 | 32x |
| `report` | 916 | 173 | 5.3x |
| `balls` | 4,544 | 1,923 | 2.4x |
| `sales` | 1,512 | 961 | 1.6x |
| list10k: start and first layout | 11,434 | 7,491 | 1.5x |
| list10k: a tick, counting the done ones | 1,151 | 163 | 7x |
| list10k: binding a row | 14.9 | 14.8 | same |
| chat: start and first layout | 3,708 | 1,829 | 2x |
| chat: a message arrives | 59.5 | 59.4 | same |
| chat: binding a row | 29.9 | 30.1 | same |

The 4 ms list10k saves at the start doesn't show in the launch times above.

## Changing 20,000 rows

[lists.twl](raw/2026-12-25-android-scg25-alpha8/lists.twl), a release app
with two buttons, three runs of each, in turn. Seconds, as the app timed
itself.

| | alpha.7 | alpha.8 | after alpha.8 |
|---|---|---|---|
| 20,000 `rows.append(..)` | 1.79-1.81 | 0.016-0.022 | 0.019-0.024 |
| `rows[i].done = !rows[i].done` for each | 3.63-3.65 | 3.59 | 0.011-0.018 |

**Cause.** Release code kept what it had read until the end of the block:
the list, read for `!rows[i].done`, was still held when the change ran. With
a second owner the change copied all 20,000 rows, 20,000 times. The VM lets
go of a value as it reads it, so `twila test` and `twila dev`, where alpha.8's
numbers came from, never showed it.

**Fix.** The generated code drops a value after its only read
(`drop_read` in `crates/twila-codegen-rust/src/typed/pass.rs`). The table of
the program's own code was run on it in the same rounds: `primes` 174 µs
and `sumLoop` 33 µs, against 155 and 27; the ranges overlap for both, and
the rest are within 4 %.

## Chat CPU and memory

CPU over 60 s with a message a second, two rounds. Memory is total PSS.

| | alpha.7 | alpha.8 | Flutter | React Native |
|---|---|---|---|---|
| Chat CPU, % of a core | 1.08, 1.10 | 1.10, 1.12 | 1.48, 1.48 | 8.75, 8.58 |
| Chat after the CPU run, MiB | 69, 69 | 69, 68 | 142, 130 | 131, 131 |
| list10k after 10 s, MiB | 52 | 51 | 140 | 113 |
| hello after 10 s, MiB | 30 | 30 | | |

Twila was 1.32-1.38 % on 11 December. Compiling with `speed` this time is
the likely reason; it wasn't tested apart.

## Flinging

40 flings a run, three runs. From Perfetto traces
([fling_trace.csv](raw/2026-12-25-android-scg25-alpha8/fling/fling_trace.csv)):

| | alpha.7 | alpha.8 | React Native |
|---|---|---|---|
| list10k: late because of the app | 0-0.11 % | 0-0.11 % | 0-0.42 % |
| chat: late because of the app | 0-0.11 % | 0-0.10 % | 0.30-0.97 % |
| list10k: long gaps while moving | 0.22-0.77 % | 0.32-1.19 % | 0.10-0.82 % |
| chat: long gaps while moving | 0.22-0.67 % | 0.43-0.65 % | 4.64-6.34 % |

`gfxinfo` counts more janky frames for Twila while tracing: 2.1-4.3 % for
alpha.8 and 0.1-2.5 % for alpha.7, React Native 0.1-0.2 %. alpha.8 looked
worse, so both were run again without tracing: alpha.8 0.11-0.87 %, alpha.7
0.11-3.37 %. The order turned round, so it isn't the version. Nearly all of
them are "slow issue draw commands", which the 11 December traces showed to
be waits for a buffer, in frames that were still on time.

Flutter's flinging can't be measured the same way on this phone.

## Not done

- The low-end phone, and an iPhone.
- React Native and Flutter weren't rebuilt.
- `rows[i].done = true` wasn't run on the phone, only the form that reads
  the row first.

Raw files: [raw/2026-12-25-android-scg25-alpha8](raw/2026-12-25-android-scg25-alpha8).
The traces (about 50 MB each) aren't in the repo.
