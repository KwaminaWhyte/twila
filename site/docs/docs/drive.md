---
title: "Driving an app"
description: "Let an agent see and use the running app."
lastUpdated: 1796342400000
prev: {"text": "Dev mode and hot reload", "link": "/docs/dev-mode"}
next: {"text": "Crash reports", "link": "/docs/crashes"}
---

# Driving an app

`kente drive` drives a running app like a user. Android and iOS dev modes send commands to the app on the selected phone or simulator. Browser dev mode shares the session shown in the preview.

## Start a session

From the repository root, start Android dev mode:

```sh
kente dev --android examples/notes.kn
```

For iOS with its dev host installed, use `kente dev --ios examples/notes.kn`, or append `--simulator` to select the simulator explicitly. Keep the dev process running. In another terminal, from the same directory:

```sh
kente drive tree
kente drive type "Write a note" "Buy kenkey"
kente drive tap "Save"
kente drive wait "All synced"
kente drive state
```

This example loads `notes.mocks.json` automatically and uses its successful response. To exercise actual offline retries, use the [local API setup](/docs/dev-mode#use-a-local-api) and start `python3 bench/syncserver.py` only after saving a note while it is stopped.

## Commands available today

| Command | Purpose |
| --- | --- |
| `kente drive help` | List supported commands. |
| `kente drive launch app.kn` | Start a headless session. |
| `kente drive tree` | Read the screen as a tree of views. |
| `kente drive tree --frames` | Include view positions. |
| `kente drive tap "Save"` | Tap a view by text. |
| `kente drive type "Write a note" "Buy kenkey"` | Enter text into a field by its placeholder. |
| `kente drive wait "All synced" 10` | Wait up to ten seconds for text to appear. |
| `kente drive state` | Read the current screen's state. |
| `kente drive logs` | Read logs since the last call. |
| `kente drive stop` | Stop the active dev session. |

Tap and type also accept a `#id` selector. Without an explicit timeout, `wait` allows five seconds. Use `launch` when you want a new headless session; it stops a session already running in this directory.

## Visible controls and tabs

The driver matches views on the current screen. Tapping a visible tab label switches tabs; controls in inactive tabs are excluded from matching. Checkbox taps update the native control as well as app state.

Commands follow the platform launched by the active dev session. Starting a session for a different target changes where subsequent driver commands go.
