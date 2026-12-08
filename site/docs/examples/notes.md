---
title: "Example: Offline Notes"
description: Notes saved on the phone at once and sent to a server when it answers, one at a time, with a retry loop.
---

# Offline Notes

A notes app that works with no connection. Each note is saved on the phone the moment you tap **Save**. A loop sends waiting notes to the server one at a time, and when a send fails it waits and tries again. The title bar says how many are waiting.

**Level:** next. **Files:** [`examples/notes.twl`](%GITHUB%/blob/main/examples/notes.twl) and [`examples/notes.mocks.json`](%GITHUB%/blob/main/examples/notes.mocks.json)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/notes-waiting.webp" alt="Notes with one note, Buy kenkey, marked waiting, the subtitle 1 waiting to sync and the message Offline. Notes will sync when the connection is back." width="390" height="330" loading="lazy"><figcaption>Offline: saved, waiting to send.</figcaption></figure>
<figure class="example-shot"><img src="/examples/notes.webp" alt="Notes with two notes and the subtitle All synced." width="390" height="330" loading="lazy"><figcaption>Back online: all synced.</figcaption></figure>
</div>

## What you'll learn

- Saving first and uploading later, with `stored state` as the queue.
- A loop in `on appear` that runs as long as the screen shows.
- `http.post` with `catch` for a request that fails, and checking the status code.
- `if let` for a value that may be missing.
- Replacing an item in a list with `map`.

## Run it

```sh
twila dev --web examples/notes.twl
twila test examples/notes.twl
```

```text
examples/notes.twl
  ✓ a note saved offline syncs (0 ms)
✓ 1 passed
```

The mock file answers each `POST` to `/notes` with a 200 after half a second, so in the preview notes sync almost at once.

### Watch it wait, then sync

You can switch the preview's network off from a second terminal with [`twila drive`](/docs/drive). Start the preview on a port of your own, then drive that session with `--port`:

```sh
twila dev --web examples/notes.twl --port 7710
```

In another terminal, from the repository root:

```sh
twila drive --port 7710 offline on
twila drive --port 7710 type "Write a note" "Buy kenkey"
twila drive --port 7710 tap Save
twila drive --port 7710 wait "1 waiting to sync"
twila drive --port 7710 offline off
twila drive --port 7710 wait "All synced" 10
```

```text
offline on
typed into TextField #5 "Write a note"
tapped Button #6 "Save"
saw "1 waiting to sync"
offline off
saw "All synced"
```

While offline, the note shows "waiting" and the app says it's offline. Once the network is back, the next pass of the loop sends it. The repository's [`examples/README.md`](%GITHUB%/blob/main/examples/README.md#offline-first-notes) also shows a run on an Android phone against a small local server, `bench/syncserver.py`, including closing and reopening the app while the server is down.

## Walk through the code

### Two types: what's kept and what's sent

<<< @/snippets/examples/notes/types.twl

`Note` is what the phone keeps, including whether the server has it (`synced`). `Upload` is only what the server needs. The note's `id` is made once on the phone and sent with every try, so the server can tell a retry from a new note and never store it twice.

### State

<<< @/snippets/examples/notes/state.twl

`notes` is `stored state`: saved on the device, sent or not. `problem` holds a message to show when sending fails. `waiting` counts the notes not yet synced.

### The view

<<< @/snippets/examples/notes/view.twl

The subtitle comes from `status()`. The problem text only shows when there is one. Each note is a `NoteRow`.

### The send loop

<<< @/snippets/examples/notes/loop.twl

`on appear` runs when the screen shows, and its work stops when the screen goes away. This one never ends while the app is open: with nothing waiting it sleeps a second; otherwise it sends the next note, and if that failed it waits three seconds before trying again. `time.sleep` comes from `use time`. This retry policy is written right here in the example; it isn't a hidden sync service. See [Async and threads](/docs/async).

### Save, then pick the next one

<<< @/snippets/examples/notes/save.twl

`save()` only appends to the stored list. Nothing waits for the network. `sendNext()` takes the oldest unsynced note: `unsent.first` may be missing, so `if let next = ...` runs the block only when there is one. See [Optionals](/docs/optionals).

### Send one note

<<< @/snippets/examples/notes/send.twl

Two kinds of failure, handled separately:

- No answer at all (no connection, a timeout): the `catch e { ... }` block runs. It sets the offline message and returns `false`.
- An answer that isn't 200: the status check sets a different message.

On success, `notes.map { ... }` builds a new list where this note has `synced: true` and the rest are unchanged. Assigning it to `notes` saves it and redraws the screen. See [HTTP and JSON](/docs/http-json) and [Errors](/docs/errors).

### The row and the test

<<< @/snippets/examples/notes/row.twl

<<< @/snippets/examples/notes/test.twl

<<< @/snippets/examples/full/notes.mocks.json

The test types a note, saves it, sees "1 waiting to sync", then waits for the loop to send it to the mock and show "All synced".

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `stored state` as a queue | `notes` | [State and stored state](/docs/state#what-stored-state-promises) |
| `on appear` | The send loop | [Async and threads](/docs/async) |
| `http.post` with `catch` | `send` | [HTTP and JSON](/docs/http-json), [Errors](/docs/errors) |
| `if let` | `sendNext` | [Optionals](/docs/optionals) |
| `time.sleep` | Waiting between tries | [Time and money](/docs/time-money) |
| Mocks | `notes.mocks.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |
| `twila drive` | Going offline and back | [Driving an app](/docs/drive) |

For writes that wait for the network without a loop of your own, Twila also has `queue: true` on a request; see [Realtime and offline](/docs/realtime). Ridge Bank uses it for [transfers made offline](/examples/ridge-bank/send-money#send-and-its-four-outcomes).

## Things to try

1. **Change the retry wait.** Make the failed-send pause `time.sleep(10.0)`, go offline and back with `twila drive`, and see how much longer "All synced" takes.
2. **Clear what's sent.** Add a button that keeps only the notes still waiting: `notes = notes.filter { !it.synced }`. `sendNext()` uses the same `filter`.
3. **Send everything at once.** Change the loop so it calls `sendNext()` until it returns `false` or nothing is left, before sleeping.

## Full source

<<< @/snippets/examples/full/notes.twl
