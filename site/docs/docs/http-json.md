---
title: "HTTP and JSON"
description: "Typed requests, responses and decoding."
lastUpdated: 1796601600000
prev: {"text":"Accessibility","link":"/docs/accessibility"}
next: {"text":"Storage and files","link":"/docs/storage-files"}
---

# HTTP and JSON

`use http` to send requests and decode the replies into your own types; every request can fail, and the type says so. Checkout sends a payment and expects a receipt:

<<< @/snippets/pay-function.kn

`json: request` sends the `PayRequest` as JSON. `await` waits for the reply and `try` passes a network failure up to the caller. `res.json<Receipt>()` builds a `Receipt` from the body, and fails if the body doesn't fit.

## Requests and responses

| Call | Sends |
| --- | --- |
| `http.get(url)` | A GET |
| `http.post(url, json: value)` | A POST with a JSON body |
| `http.put(url, json: value)` | A PUT with a JSON body |
| `http.delete(url)` | A DELETE |

All four are `async` and fail with `HttpError`, which has a `message` and a `status`. A `Response` has `status`, `text()` and `json<T>()`. Check `status` when your endpoint signals success with a particular code: Notes requires 200 before it marks a note as synced.

## Decoding

Decoding checks every field against your type:

- A missing field takes its default, or `none` if it's optional. Any other missing field fails.
- A field of the wrong kind fails with where it is: "`.lines[0].qty` should be a whole number, but it's text".
- An enum case is its name, `"open"`, or `{"case": "shipped", "carrier": "DHL"}` when it carries data.
- A `Date` is ISO 8601 text or seconds since 1970. A `Duration` is a number of seconds. `Money` is `{"amount": 12.5, "currency": "GHS"}` or `"GHS 12.50"`.

For JSON that doesn't come from a request, `use json`: `json.decode<T>(text)` can fail with `JsonError`, and `json.encode(value)` writes the same forms back, so encoding then decoding gives the value back.

## Show a loading state

Load in `on appear`, and show a [`Skeleton`](/docs/views#loading-states) until the reply comes in. The Bank example's Forex screen starts with `loading = true` and fetches today's rates. Offline, or when the body doesn't decode, it falls back to the rates the app shipped with:

<<< @/snippets/bank-forex-load.kn

Each way out sets `loading = false`, so the Skeleton never stays up. `return` ends the handler early after the fallback.

## Timeouts and retries

A request times out after 15 seconds. GET, PUT and DELETE retry up to twice on a network failure or a 502, 503 or 504, waiting 400 ms and then twice as long. POST never retries by itself, because sending it twice could pay twice.

To retry a POST safely, do it yourself and make it idempotent. Notes sends the oldest unsynced note with its own ID, waits three seconds after a failure and tries again; its demo server ignores an ID it has already seen. That is a queue in your app, not a sync service.

## Work without a real server

A `.mocks.json` file beside the app answers requests in dev mode and tests; Notes has one. See [Tests](/docs/tests#mock-requests-and-native-calls).

To try real failures, run Notes against the local demo server. From the repository root, start the server in one terminal:

```sh
python3 bench/syncserver.py
```

and the app in another:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

`--api` sends requests for one origin to another, before mocks are matched. Stop the server, save a note, then start it again and watch the note sync. The demo server keeps data in memory, so a restart clears it. [Dev mode](/docs/dev-mode#use-a-local-api) covers `--api` on each platform.

The desktop HTTP transport used by headless runs speaks plain HTTP only; use local HTTP servers or mocks there. Android and iOS use their own network stacks, with HTTPS.

**Next:** keep data on the device with [Storage and files](/docs/storage-files).
