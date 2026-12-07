---
title: "Crash reports"
description: "Read crash reports from an Android phone."
lastUpdated: 1796601600000
prev: {"text":"Driving an app","link":"/docs/drive"}
next: {"text":"App configuration","link":"/docs/app-configuration"}
---

# Crash reports

`kente crashes` prints the crash reports that Kente apps logged on the connected Android phone or emulator.

```sh
kente crashes
kente crashes --clear
```

`--clear` empties the phone's main log buffer, so old reports stop showing. The command reads the `KenteCrash` log tag through `adb`. Each app also keeps its latest 64 KB of reports in `files/kente/crashes.log`.

A report names the screen, the message and the trace through your `.kn` source. In a release build, a crash boundary around each screen shows a recovery screen instead of closing the app, and stored state survives.

`kente crashes` doesn't read iPhone reports yet.

<!-- TODO: Document a verified workflow for collecting iOS crash reports. -->

**Next:** set your app's name, ID and icon in [App configuration](/docs/app-configuration).
