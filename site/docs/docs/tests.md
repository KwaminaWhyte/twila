---
title: "Tests"
description: "Drive an app like a user."
lastUpdated: 1796342400000
prev: {"text": "Time and money", "link": "/docs/time-money"}
next: {"text": "The kente CLI", "link": "/docs/cli"}
---

# Tests

Built-in `test` blocks drive the app with `tap`, `enter` and `waitFor`. The same test code can run headless or drive a native dev host.

## Headless tests

From the repository root:

```sh
kente test examples/
kente test examples/notes.kn
kente test examples/ --filter "note"
```

Without a platform flag, tests use the headless host. `--filter` selects tests by name. `--mocks file.json` selects an HTTP mock file; otherwise a companion `.mocks.json` beside each app is used when present.

## On Android

Connect the phone or emulator with the dev host installed:

```sh
kente test --android examples/
```

## On iOS

Install the [iOS dev host](/docs/ios) before running device tests:

```sh
kente test --ios examples/
kente test --ios --simulator examples/
```

The first command prefers a connected iPhone and falls back to the simulator. The second explicitly uses the simulator. A real iPhone uses the same network connection as iOS dev mode.

For native runs, the test code executes on the Mac or development machine and drives the app on the selected dev host. Each `launch(...)` starts the app there with empty storage at the requested screen. The commands start their own test session; an existing manual `kente dev` session is not required.

## The supplied test

The to-do sample includes a test for adding and finishing a task. Its source is unchanged:

<<< @/snippets/todos-test.kn

## Read the assertions

`launch(Todos())` creates a fresh app instance and returns its test driver. `enter` finds the text field by placeholder, `tap` activates a control by its visible text and `waitFor` waits for text to appear. The test checks the derived subtitle after adding, then checks it again after completing the row.

A missing control, a timed-out wait or an app crash fails the test. `waitFor` defaults to five seconds and accepts a named `timeout` when an operation needs a different limit. Prefer waiting for an observable state over adding a fixed delay.

Each launch begins with empty stored data for isolation. This is useful for repeatable UI tests, but a passing launch test does not verify restoring yesterday's data or upgrading a saved schema. Check those behaviors with a separate native restart workflow.

Mocks verify the app's response to known server outcomes. Use the [local Notes server](/docs/http-json#test-without-a-public-service) to exercise a real request failing and later succeeding. Headless tests do not measure native scrolling, accessibility behavior or launch performance.
