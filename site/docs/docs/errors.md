---
title: "Errors"
description: "Make failures visible in the type."
lastUpdated: 1796342400000
prev: {"text": "Functions", "link": "/docs/functions"}
next: {"text": "Async and threads", "link": "/docs/async"}
---

# Errors

Expected failures belong in function signatures. `T ! E` means an operation returns a `T` or fails with an `E`. Callers must handle or propagate the failure; leaving it unhandled is compiler error E0302.

## Propagate from a helper

<<< @/snippets/pay-function.kn

`pay` returns a `Receipt` and declares `HttpError`. Both the request and receipt decoding can fail. `try` passes either failure to the caller. The last expression returns the decoded receipt on success.

`await` and `try` do different jobs: `await` waits for an asynchronous operation, while `try` propagates its failure. A synchronous decode can need `try` without `await`.

## Handle a failure at the UI boundary

<<< @/snippets/pay-submit.kn

The screen sets its status to paying before starting. If `pay` fails, `catch e` receives the error, records its message and returns early. That return matters: success-only code below the call must not run after a failure. If payment succeeds, `receipt` is available and the screen becomes paid.

A catch block can instead produce a fallback result. The language reference uses `Int.parse(text) catch { 0 }` when zero is an acceptable fallback. The error name is optional when unused. Do not silently substitute a value when the user needs to know that work failed.

## Failures versus bugs

Use typed errors for recoverable situations such as unavailable networks, invalid input or a missing file. `fail("reason")` is for a programming bug or impossible state. Release screen crash boundaries offer recovery UI for bugs; they do not replace handling expected failures.

Compiler diagnostics are separate from runtime failures. Use `kente explain E0302` for an explanation of unhandled fallible calls, or the [error index](/docs/error-index) to find a guide. See [HTTP and JSON](/docs/http-json) for decoding errors and retry behavior.
