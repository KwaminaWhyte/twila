---
title: "HTTP and JSON"
description: "Network requests with typed failures and data."
lastUpdated: 1796342400000
prev: {"text": "State and stored state", "link": "/docs/state"}
next: {"text": "Storage and files", "link": "/docs/storage-files"}
---

# HTTP and JSON

Import `http` to make requests and decode responses into declared types. Network access, response status and JSON decoding are separate things that an app must consider.

## Send a request and decode a model

The checkout defines a request model and expects a `Receipt` response:

<<< @/snippets/pay-function.kn

`cart.map(.id)` selects product IDs and `cart.sum(.price)` computes the amount. Passing `json: request` encodes the typed request as JSON. `await` waits for the response; `try` propagates a transport failure. `res.json<Receipt>()` validates and builds the expected response type and may also fail.

The module exposes asynchronous `get`, `post`, `put` and `delete` calls. A response exposes `status`, `text()` and typed `json<T>()`. Check the status required by your endpoint when success depends on a particular status code; Notes explicitly requires 200 before marking an upload synced.

## Decode predictably

Required fields must have the expected types. Missing fields use a declared default or `none` for an optional; other missing required fields fail. A decoding error includes the location of the mismatch, such as a field inside a list item.

For JSON text outside HTTP, import `json` and use `json.decode<T>` with `try` or `catch`. `json.encode` produces text from a typed value. Enum cases without payloads use their name; payload cases use an object with a `case` field and their payload fields. [Time and money](/docs/time-money) covers those built-in representations.

## Retry an upload deliberately

The current HTTP policy uses a 15-second timeout and up to two retries for GET, PUT and DELETE on network failure or gateway statuses 502 to 504, with an initial 400 ms backoff that doubles. POST is not automatically repeated: retrying a non-idempotent request could create a duplicate operation.

Notes implements POST retries at the application level. It chooses the oldest unsynced note, sends its existing ID and waits three seconds after a failure. The demo server deduplicates by ID. Retain that ID across attempts and define the server's duplicate behavior before applying this pattern to other operations.

This is an explicit local queue and retry loop, not a built-in cloud sync service. The checkout exposes failures to the user through its status enum instead.

## Test without a public service

Companion `.mocks.json` files supply predictable responses in development and tests. Notes includes one; see [tests](/docs/tests). For a real local endpoint, start `python3 bench/syncserver.py` from the repository root, then run:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

Stop the server, save a note and restart the server to observe retry behavior. This demo server stores data in memory, so restarting it clears previous server data.

The redirect is applied before mock matching; the localhost URL does not match the companion mock's original example URL. Android sets up `adb reverse` for localhost destinations. On an iPhone, localhost API destinations are rewritten to the Mac's network address. See [dev mode](/docs/dev-mode) for platform setup.

The current desktop HTTP transport supports plain HTTP. Use local HTTP endpoints or mocks there; Android and iOS use their native network transports for HTTPS. Verify requests and platform policy on the native target before shipping.
