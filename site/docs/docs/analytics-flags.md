---
title: "Analytics and flags"
description: "track() events sent by the app's on track(event), and feature flags with flags.enabled and flags.set."
lastUpdated: 1796688000000
prev: {"text":"Environments and secrets","link":"/docs/environments"}
next: {"text":"Building for Android","link":"/docs/android"}
---

# Analytics and flags

Twila doesn't ship an analytics or remote-config SDK. It gives two hooks the app owns: `track(...)` hands events to the app's `on track(event)`, which sends them to whatever analytics you use, and `flags` keeps feature flags the app sets, often from its server. No vendor code, and nothing leaves the phone unless the app sends it.

## A whole program

<<< @/snippets/standalone/flags/flags.twl

## Track events

`track(event, props:)` notes that something happened. `props` is a `Map<String, String>`:

<<< @/snippets/bank-log-track.twl

Once the code that called `track` returns, the app's `on track(event)` runs with a `Tracked`:

| `Tracked` member | Gives |
| --- | --- |
| `name` | The event's name: "sent money" |
| `props` | `Map<String, String>`, what came with it |

Send it with `http`, as the program above does, or with a [native module](/docs/native-modules) that calls your provider's SDK. Without `on track`, nothing leaves the phone. Ridge Bank writes each event to the log, so a [crash report](/docs/crashes) shows what led up to it.

## Feature flags

`use flags`, then:

| Function | Does |
| --- | --- |
| `flags.enabled(name) -> Bool` | Whether the flag is on. A flag never set is off |
| `flags.set(values: Map<String, Bool>)` | These flags take these values; others stay as they were |

Where flags come from is up to the app: its server at launch, as the program above does, or a remote-config service. Flags are kept between launches, so the last values hold offline and at the next launch. Setting them draws every view again, so screens follow without extra state:

<<< @/snippets/bank-flag-banner.twl

Flags aren't checked by name, so a misspelled flag reads as off.

## Test it

`tracked()` gives the names the app gave `track(...)` since launch, oldest first. `flags([...])` sets flags as the app's `flags.set(...)` would:

<<< @/snippets/bank-flag-test.twl

Both work on the headless host and on phones (`twila test --ios`, `twila test --android`).

In a [driven app](/docs/drive), `twila drive tracked` prints the names one per line, and `twila drive flags newHome=on beta=off` sets flags. Both work in a `twila dev` session and in an app started with `twila drive launch`:

```sh
twila drive flags newHome=on
twila drive tracked
```

**Next:** build for a phone: [Android](/docs/android) or [iOS](/docs/ios).
