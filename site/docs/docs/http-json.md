---
title: "HTTP and JSON"
description: "Network requests with typed failures and data."
lastUpdated: 1796342400000
prev: {"text": "State and stored state", "link": "/docs/state"}
next: {"text": "Storage and files", "link": "/docs/storage-files"}
---

# HTTP and JSON

`http` includes timeouts, retries and offline detection. `json` supports typed decoding. The checkout example posts a request and decodes a Receipt.

## In the supplied example

<<< @/snippets/checkout.kn

## Test with a local endpoint

`--api origin=url` redirects requests without editing the app source. From the repository root:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

Run `python3 bench/syncserver.py` in another terminal to answer requests. Stop the server before saving a note to exercise the offline path, then start it again to observe a retry.

On Android cold starts, redirects are installed before the first screen launches. URL rewriting happens before mock matching, so the localhost URL does not match the Notes companion mock's original example URL. Without `--api`, that companion mock supplies a successful response.

## Retrying an upload

The [Notes example](/examples#offline-first-notes) sends the oldest unsynced note and waits three seconds after a failed send. It retains the same ID on retries. The test server deduplicates by ID and stores notes in memory; restarting it clears its data. This demonstrates app code handling retries with an ID-aware endpoint, rather than a built-in sync service.

## Reference details

<!-- TODO: fill from docs/02-language.md §7 -->
