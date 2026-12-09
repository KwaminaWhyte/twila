---
title: "Errors"
description: "Failures in the type, handled with try and catch."
lastUpdated: 1796601600000
prev: {"text":"Functions","link":"/docs/functions"}
next: {"text":"Async and threads","link":"/docs/async"}
---

# Errors

A function that can fail says so in its type, and Twila won't let a caller ignore it. There are no exceptions.

<<< @/snippets/standalone/errors.twl

`parseAge` gives an `Int` or fails with a `ParseError`. `check()` handles the failure by showing a message.

## Read the type

`-> Int ! ParseError` means "gives an `Int`, or fails with a `ParseError`". A function with no result can still fail: `fn save(todo: Todo) async ! StorageError`. With both, the order is always `async -> T ! E`.

## Pass it on with `try`

`try Int.parse(text)` hands a failure up to whoever called `parseAge`. That only works inside a function that can fail with the same error type; otherwise the checker reports E0303 or E0305.

## Handle it with `catch`

`catch` handles the failure where it happens:

- `catch e { ... }` names the error. Most error types have a `message`. An `HttpError`'s message is written for people, so a `Banner` can show it as it is; see [HTTP and JSON](/docs/http-json#requests-and-responses).
- The block can leave with `return`, as `check()` does. That matters: the code after the call should only run on success.
- The block can give a fallback value instead: `let n = Int.parse(text) catch { 0 }`. Leave out the name when you don't use it.

Calling something that can fail without `try` or `catch` is error [E0302](/docs/error-index#failure-and-waiting).

## At the edge of the UI

Handle failures where the person can see them. Checkout's handler sets a status before paying, and records the failure in it:

<<< @/snippets/pay-submit.twl

`await` waits for the payment and `catch` handles its failure; they do different jobs. A call that can fail but doesn't wait needs only `try` or `catch`, and a call that waits but can't fail needs only `await`.

## Failures versus bugs

Use error types for things that go wrong in normal use: no network, bad input, a missing file. Use `fail("reason")` for a bug or an impossible state. In a release build, a crash boundary around each screen shows a recovery screen instead of closing the app; it doesn't replace handling expected failures.

## Outcomes of your own

A function fails only by passing on a failure it got, with `try`. Twila has no `throw`, so it can't make a failure of its own, such as "that city doesn't exist". Writing `throw` or `raise` is error [E0134](/docs/error-index#names-and-syntax), which points here. Give back an [enum](/docs/enums) instead, with a case for each outcome, and handle the failures you got inside the function:

```twl
enum Load {
  loading
  loaded(forecast: Forecast)
  failed(message: String)
}

fn fetch(city: String) async -> Load {
  let res = await api.get("/forecast", query: ["city": city]) catch e {
    if e.status == 404 {
      return .failed(message: "No city called {city}.")
    }
    return .failed(message: "Something went wrong ({e.status}).")
  }
  let forecast = res.json<Forecast>() catch {
    return .failed(message: "The forecast didn't make sense.")
  }
  .loaded(forecast: forecast)
}
```

The screen sets `load = await fetch(city)` and shows each case with a [`match`](/docs/match). When the only question is whether there's a value, give back an [optional](/docs/optionals).

**Next:** wait for work without blocking in [Async and threads](/docs/async).
