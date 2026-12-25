---
title: "Crash reports and logs"
description: "log() lines, a crash report with its .twl lines, on crash(report) to send it anywhere, and twila crashes."
lastUpdated: 1796601600000
prev: {"text":"Driving an app","link":"/docs/drive"}
next: {"text":"Performance and benchmarks","link":"/docs/performance"}
---

# Crash reports and logs

Every crash in your Twila code leaves a report: when, which screen, the message, the functions it went through with their `.twl` file and line, and the app's last `log(...)` lines. The app's `on crash(report)` gets each one, to send where you keep crash reports.

## Write to the log

`log(message)` writes a line:

<<< @/snippets/bank-log-track.twl

`twila dev` shows the lines, and so does `twila drive logs`. Every build keeps the last 100, with the time, for crash reports. Release builds don't write them to the system log.

## Send a report

`on crash(report)` on the `app` runs for each crash. Send the report with `http`, to your own server or a service such as Sentry or Bugsnag. Ridge Bank sends it to its server:

<<< @/snippets/bank-on-crash.twl

A report is written to storage before `on crash` starts, and removed when the handler finishes, whether or not it was sent. If the app closes first, or the handler crashes, the next launch hands the report over again, three tries in all. At most ten reports wait. A crash inside `on crash` is logged and never handed to `on crash` again in that launch.

| `CrashReport` member | Gives |
| --- | --- |
| `message` | What went wrong: `fail: paid more than the balance` |
| `screen` | The screen showing when it crashed |
| `trace` | `List<String>`, the functions it went through, innermost first, each with the `.twl` file and the line it starts on: `Wallet.pay (reports.twl:15)` |
| `logs` | `List<String>`, the app's last `log(...)` lines, oldest first, each with its time |
| `at` | `Date`, when it crashed |
| `text` | All of it as text, as `twila crashes` shows it |

The line is the one the function starts on, not the exact expression. Reports need no symbol files, because the program already has its `.twl` names and lines.

## A whole program

A wallet that logs each payment and sends its crashes:

<<< @/snippets/standalone/reports/reports.twl

Run it headless with the mock file beside it, tap "Pay GHS 20" seven times, and the seventh pays more than the balance. `twila drive tree` shows the crash view, and `twila drive logs` the lines, the crash and the report going out:

```text
log: paying 20
log: paid, 0 left
log: paying 20
crash: fail: paid more than the balance
  in Wallet.pay (reports.twl:15)
  in closure (reports.twl:11)
POST https://api.example.com/crashes
```

A crash boundary around each screen shows a recovery screen instead of closing the app: "Something went wrong", a **Try again** button that starts the screen over, and **Go back** when there is a screen to go back to. Stored state survives. In a release build it says so in friendly words; in a dev build it shows the message and where it happened. A crash in a test fails the test, with the same trace.

## Read reports from an Android phone

`twila crashes` prints the reports Twila apps logged on the connected Android phone or emulator:

```sh
twila crashes
twila crashes --clear
```

`--clear` empties the phone's main log buffer, so old reports stop showing. The command reads the `TwilaCrash` log tag through `adb`. Each app also keeps its latest 64 KB of reports in `files/twila/crashes.log`.

`twila crashes` doesn't read iPhone reports yet; send them with `on crash` instead.

## What isn't a Twila crash

A crash of the phone's own code (Swift, Kotlin, or Twila's runtime itself) isn't a crash in your program, and `on crash` doesn't see it. Those go to the platform's own reports: Xcode Organizer and the Play Console.

On an iPhone, those reports reach you two ways. From TestFlight and the App Store, open Xcode's **Window > Organizer > Crashes**; reports show up there once people who share analytics hit them. From a phone connected by cable, open **Window > Devices and Simulators**, pick the phone and choose **View Device Logs**. Android's are in the Play Console under **Android vitals > Crashes and ANRs**, and for a phone connected by cable, in `adb logcat`.

**Next:** measure your app on a phone in [Performance and benchmarks](/docs/performance).
