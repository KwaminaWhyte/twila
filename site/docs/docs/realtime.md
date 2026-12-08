---
title: "Realtime and offline"
description: "Sockets and server-sent events that reconnect, whether the phone is online, writes kept offline and cached answers."
lastUpdated: 1796601600000
prev: {"text":"HTTP and JSON","link":"/docs/http-json"}
next: {"text":"Storage and files","link":"/docs/storage-files"}
---

# Realtime and offline

`use http` also keeps a connection open, so the server can send when it has something: a WebSocket with `http.socket`, or server-sent events with `http.events`. Both connect again by themselves. For the times there's no connection, `device.online()` says so, writes can wait in a queue, and reads can come from a cache. None of it needs new syntax: each is a function or a call option.

## Sockets

`http.socket(url, headers:, receive:)` opens a WebSocket. `receive` hears each message, and `send(text)` sends one. This whole program is a chat room:

<<< @/snippets/standalone/chat/chat.twl

`room?.status` is where the socket is: `.connecting`, `.open` or `.closed`. Views that read it draw again when it changes, so "Connected" shows by itself. A `send` while the socket is down waits and goes once it's open again.

| Member | Gives |
| --- | --- |
| `url` | The address it was opened with |
| `status` | `Connection`: `.connecting` (also while waiting to connect again), `.open`, or `.closed` after `close()` |
| `send(text)` | Sends now, or as soon as the socket is open again |
| `close()` | Closes it for good |

## Server-sent events

`http.events(url, headers:, receive:)` reads a `text/event-stream`. A client has the same call with a path, `api.events(path)`, and sends the client's headers. It gives an `EventStream`, with `url`, `status` and `close()`, but no `send`. Ridge Bank's Home tab hears each credit as it arrives:

<<< @/snippets/bank-live-feed.twl

## Messages

`receive` gets a `Message`, which reads like a `Response`:

| Member | Gives |
| --- | --- |
| `event` | An event stream's event name: "message" unless the server names one. Always "message" from a socket |
| `text()` | The message as text |
| `json<T>()` | The message decoded into your type, or fails with `JsonError`; see [Decoding](/docs/http-json#decoding) |

## Connecting again

When the connection drops, it connects again by itself after 0.5 seconds, then 1, 2, and so on up to 30, and at once when the phone is back online. An event stream sends the last event's id (`Last-Event-ID`), so the server can carry on where it was.

A socket belongs to the screen that opened it and closes when that screen goes away, as its requests are cancelled. One the `app` opened stays open while the app runs. `close()` closes it sooner.

## Online or not

`device.online()` is whether the phone has a connection. Views that ask draw again when it changes. Ridge Bank's Home shows a banner when it's offline, and another while transfers wait to send:

<<< @/snippets/bank-online-banner.twl

On iOS the answer comes from NWPathMonitor, on Android from ConnectivityManager, and in the web preview from `navigator.onLine`. Offline, requests fail at once with status 0, and sockets drop and wait.

## Writes made offline

Give `post`, `put`, `patch` or `delete` the option `queue: true`. The call goes as usual when it can. When it can't, because the phone is offline or the server can't be reached, the write is kept in storage and the call gives a `Response` with `queued` true at once.

<<< @/snippets/bank-queued-send.twl

Kept writes go one at a time, in order, when the phone is back online, even after a restart. One the server turns down (a 4xx) is dropped; one with no answer or a busy server waits for the next try. A write that timed out may have arrived, so it fails as usual and isn't kept. `http.queued()` is how many wait, and views that ask draw again when it changes.

The `live` lines show the transfer on the lock screen while it goes; see [Live Activities](/docs/widgets#live-activities).

Give each kept write an `Idempotency-Key` header, so the server can tell a repeat from a new one. There's no result for each kept write yet: the app sees `http.queued()` go down, and its own data on the next load.

## Cached answers

`get(..., cache: 300)` keeps the answer for 300 seconds, in storage:

- Within those seconds, a call gets it at once, with no request.
- After them, it still comes at once, and the request goes too. If the server's answer differs, the lines after `await` run again with it, so the screen shows it (stale while revalidate).
- Offline, the kept answer comes instead of an error.

`res.cached` says the answer came from the cache. Ridge Bank's Forex screen uses all three:

<<< @/snippets/bank-cached-rates.twl

Since the lines after a cached `await` can run twice, keep them to showing what came. The cache holds up to 100 answers of up to 512 KB each, and `storage.clear()` clears it.

## Both in one program

A shop that caches its prices and keeps orders made offline:

<<< @/snippets/standalone/outbox/outbox.twl

Its mock file answers the price list and the order:

<<< @/snippets/standalone/outbox/outbox.mocks.json

## Mock a socket or an event stream

A `.mocks.json` entry gives a socket or an event stream messages to send once it's connected, each after its `delay` in seconds. The chat room's mock:

<<< @/snippets/standalone/chat/chat.mocks.json

An event stream is mocked the same way with `"events"` for the address, and each message can name its `event`:

```json
{ "events": "https://api.example.com/live", "messages": [
  { "event": "credit", "delay": 45, "body": { "from": "Kwame Asante", "amount": 50.0, "reference": "TX-900001" } }
] }
```

Each message is sent once; connecting again carries on where it was. The desktop preview's plain HTTP transport has no sockets, so they need a mock there.

## Test it

A test sends a message itself with `receive(text, from:, event:)`: `from` is the start of the address of an open socket or event stream. `wait(seconds)` lets time pass at once: sleeps end, retries and reconnects go, cached answers age and `Date.now()` moves.

<<< @/snippets/bank-live-test.twl

`goOffline()` and `goOnline()` cut the connection and bring it back. Ridge Bank checks that a transfer made offline waits, then goes:

<<< @/snippets/bank-queued-test.twl

A [driven app](/docs/drive) does the same with `twila drive receive`, `twila drive pass` and `twila drive offline`:

```sh
twila drive launch chat.twl
twila drive wait "Connected"
twila drive receive wss://chat.example.com/room "Kofi: on my way"
twila drive offline on
twila drive offline off
twila drive pass 1
twila drive wait "Connected"
```

## On the phone

iOS uses `URLSessionWebSocketTask` and a streaming `URLSession` task. Android uses OkHttp's WebSocket and a streamed call, and the build adds the `ACCESS_NETWORK_STATE` permission, which is granted at install. Reconnecting, the queue and the cache run in Twila's runtime, on its own clock, so a test sees what a phone would.

**Next:** keep data on the device with [Storage and files](/docs/storage-files).
