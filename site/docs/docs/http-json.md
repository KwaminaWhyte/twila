---
title: "HTTP and JSON"
description: "Typed requests, clients, retries, uploads, downloads and decoding."
lastUpdated: 1796774400000
prev: {"text":"Localization","link":"/docs/localization"}
next: {"text":"Realtime and offline","link":"/docs/realtime"}
---

# HTTP and JSON

`use http` to send requests and decode the replies into your own types; every request can fail, and the type says so. Checkout sends a payment and expects a receipt:

<<< @/snippets/pay-function.twl

`json: request` sends the `PayRequest` as JSON. `await` waits for the reply and `try` passes a network failure up to the caller. `res.json<Receipt>()` builds a `Receipt` from the body, and fails if the body doesn't fit.

## Requests and responses

| Call | Sends |
| --- | --- |
| `http.get(url)` | A GET |
| `http.post(url, json: value)` | A POST with a JSON body |
| `http.put(url, json: value)` | A PUT with a JSON body |
| `http.patch(url, json: value)` | A PATCH with a JSON body |
| `http.delete(url)` | A DELETE |

All five are `async` and fail with `HttpError`, which has a `message` and a `status`. The status is the server's (404, 500, ...), or 0 when no answer came at all: offline, timed out, or the server can't be reached. The `message` is fine to show people as it is, in a `Banner` say: the server's own reason when its answer gives one (`{"error": "Card declined"}` or a short line of text), else a plain sentence for the status, never raw JSON or a web page. A `Response` has `status`, `headers`, `text()` and `json<T>()`. Header names are lowercase: `res.headers["etag"]`. Check `status` when your endpoint signals success with a particular code: Notes requires 200 before it marks a note as synced.

Each call also takes these options:

| Option | Does | Default |
| --- | --- | --- |
| `query:` | Added to the address, escaped: `query: ["q": "rice & beans"]`. To escape text you put in an address yourself, `q.urlEncoded()` | `[:]` |
| `headers:` | Sent with the request | `Accept: application/json` |
| `timeout:` | Seconds to wait for each try | 15 |
| `retries:` | How many more tries when no answer comes or the server is busy or down | 2 for GET, PUT and DELETE; 0 for POST and PATCH |
| `cache:` | GET only: keep the answer this many seconds, and answer from it at once; see [Cached answers](/docs/realtime#cached-answers) | 0, no cache |
| `queue:` | POST, PUT, PATCH and DELETE: `true` keeps a write that can't go and sends it when the phone is back online; see [Writes made offline](/docs/realtime#writes-made-offline) | `false` |

A `Response` also has `cached`, true when the answer came from the cache, and `queued`, true when a write is waiting for the connection.

## A client for one server

`http.client(base:)` keeps a server's address and the options every call to it shares. Ridge Bank has one, with the address from [`[env]`](/docs/environments):

<<< @/snippets/bank-api-client.twl

Calls through a client take a path after `base`, like `api.get("/rates")`; a full address is used as it is. `headers:`, `timeout:` and `retries:` given to the client apply to each call, and a call's own options win. A client also has `patch`, `upload` and `download`.

A client's `headers:` and `refresh:` are for its own server only: the scheme, host and port of `base`. A full address on another server, such as a `next` link from a reply or a picture on a CDN, goes without them, so a token never reaches another site. Pass `headers:` to that call when it needs some.

This whole program loads rates through a client, with `query:` and three retries, and reads a header from the reply. Offline, it says so:

<<< @/snippets/standalone/rates/rates.twl

### Refresh a token

`refresh:` is an `async` function that gives new headers. On a 401, it runs once, and other requests that get a 401 meanwhile wait for the same run. Its headers replace those of the same name, and the request goes again. If it fails, the request fails with the 401, so the app can sign the person out. From the [language reference](%GITHUB%/blob/main/docs/02-language.md):

```twl
let api = http.client(base: "https://api.ridge.bank", headers: ["Authorization": "Bearer {token}"], timeout: 10, refresh: renew)
```

## Decoding

Decoding checks every field against your type:

- A missing field takes its default, or `none` if it's optional. Any other missing field fails.
- A field of the wrong kind fails with where it is: "`.lines[0].qty` should be a whole number, but it's text".
- An enum case is its name, `"open"`, or `{"case": "shipped", "carrier": "DHL"}` when it carries data.
- A key that's a Twila keyword, such as `"type"`, is a field of that name: `type: String` reads and writes the key `"type"`, and code calls it `story.type` and `Story(type: "video")`. See [the News example](/examples/news#types-for-the-api).
- A `Date` is ISO 8601 text or seconds since 1970. A `Duration` is a number of seconds. `Money` is `{"amount": 12.5, "currency": "GHS"}` or `"GHS 12.50"`.

For JSON that doesn't come from a request, `use json`: `json.decode<T>(text)` can fail with `JsonError`, and `json.encode(value)` writes the same forms back, so encoding then decoding gives the value back.

## Show a loading state

Load in `on appear`, and show a [`Skeleton`](/docs/views#loading-states) until the reply comes in. The Bank example's Forex screen starts with `loading = true` and fetches today's rates. Rates seen in the last five minutes come from the cache at once (`cache: 300`). With none to show, or when the body doesn't decode, it falls back to the rates the app shipped with:

<<< @/snippets/bank-forex-retry.twl

Each way out sets `loading = false`, so the Skeleton never stays up. `return` ends the handler early after the fallback. `offline` is true then, or when the rates came from the cache with the phone offline, and shows a line saying these are earlier rates.

## Timeouts and retries

Each try waits 15 seconds for an answer unless the call or its client gives `timeout:`. A request is tried again when no answer comes or the server is busy or down (408, 429, 500, 502, 503 or 504). It waits 0.5 seconds, then 1, then 2, or as long as the server's `Retry-After` header says.

GET, PUT and DELETE try twice more unless the call says otherwise. POST and PATCH only retry when the call gives `retries:`, because sending a payment twice is worse than failing once. To retry a POST safely, make it idempotent: send a key the server can recognise, such as `headers: ["Idempotency-Key": key]`. Notes sends the oldest unsynced note with its own ID, waits three seconds after a failure and tries again; its demo server ignores an ID it has already seen. That is a queue in your app. For one Twila keeps for you, even across a restart, give the call [`queue: true`](/docs/realtime#writes-made-offline).

Retries, backoff and timeouts run on Twila's own clock, the same on every phone and in tests, so a mock can show a retry or a timeout exactly as a phone would see it.

## Uploads and downloads

`http.upload(url, files:, fields:)` sends a multipart form: `files` maps each field to a file in the app's folder, or one the camera gave, and `fields` are plain text. `http.download(url, to:)` saves the body to a file in the app's folder. Both take `progress:`, a function that hears how far it has got, from 0 to 1. From the language reference:

```twl
let up = try await http.upload("https://files.ridge.bank/receipts", files: ["receipt": photo], fields: ["note": "lunch"], progress: { p in uploaded = p })
let pdf = try await api.download("/statements/2026-11", to: "statements/nov.pdf", progress: { p in got = p })
```

Uploads wait 60 seconds per try and don't retry unless asked; downloads wait 60 seconds and retry like a GET.

## Sockets, events and offline

`http.socket` and `http.events` keep a connection open and connect again by themselves, and `device.online()` says whether the phone has a connection. See [Realtime and offline](/docs/realtime).

## Cancelled with the screen

A request still out when its screen goes away is stopped on the phone, not just ignored. There is no cancel handle yet: leaving the screen is how a request is cancelled.

## Work without a real server

A `.mocks.json` file beside the app answers requests in dev mode and tests, and so does every `.json` file in the `mocks/` folder of the [project folder](/docs/glossary#project-folder). Notes has one. The rates program above has this one:

<<< @/snippets/standalone/rates/rates.mocks.json

The first entry answers one request (`"times": 1`) with a 503 and a `Retry-After` header, so the screen's retry gets the 200. `"offline": true` gives no answer at all, and a `delay` longer than the call's `timeout` times out. In a test, `goOffline()` cuts the connection and `goOnline()` brings it back; `twila drive offline on` does the same. Mocks can also script a [socket or an event stream](/docs/realtime#mock-a-socket-or-an-event-stream). See [Tests](/docs/tests#mock-requests-and-native-calls).

To try real failures, run Notes against the local demo server. From the repository root, start the server in one terminal:

```sh
python3 bench/syncserver.py
```

and the app in another:

```sh
twila dev --android examples/notes.twl --api https://api.example.com=http://localhost:8788
```

`--api` sends requests for one origin to another, before mocks are matched. Stop the server, save a note, then start it again and watch the note sync. The demo server keeps data in memory, so a restart clears it. [Dev mode](/docs/dev-mode#use-a-local-api) covers `--api` on each platform.

The desktop HTTP transport used by headless runs speaks plain HTTP only; use local HTTP servers or mocks there. Android and iOS use their own network stacks, with HTTPS.

**Next:** keep a connection open, and work offline, with [Realtime and offline](/docs/realtime).
