---
title: "Crash reports"
description: "Inspect release crash reports."
lastUpdated: 1796342400000
prev: {"text": "Driving an app", "link": "/docs/drive"}
next: {"text": "Error index", "link": "/docs/error-index"}
---

# Crash reports

`kente crashes` currently collects Android crash reports using `adb`. The command does not collect iOS reports yet.

## Read and clear Android logs

```sh
kente crashes
kente crashes --clear
```

Run these with an Android phone or emulator connected. Reports are written under the `KenteCrash` log tag. Android apps also keep the most recent 64 KB in `files/kente/crashes.log`.

A release report includes the screen, message and `.kn` source trace. The screen's crash boundary lets it restart without resetting stored state.

<!-- TODO: Document a verified workflow for collecting iOS crash reports. -->
