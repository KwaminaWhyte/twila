---
title: "Native modules"
description: "Call your own Swift and Kotlin, and show native views."
lastUpdated: 1796688000000
prev: {"text":"Games","link":"/docs/games"}
next: {"text":"Device APIs","link":"/docs/device-apis"}
---

# Native modules

When you need a platform API Twila doesn't wrap, declare it in Twila and write it in Swift and Kotlin: an `extern module` for functions, an `extern component` for a native view.

<<< @/snippets/native-demo.twl

`Wallet` is a module of three functions; `pay` is `async`, so callers `await` it. `Stars` is a native view that takes a count and some marks, and calls `onPick` when the person picks one. From the Twila side they look like any other function and view, and the checker checks every call.

Check the [built-in device APIs](/docs/device-apis) and [views](/docs/built-in-views) first: sound, haptics, sharing, the camera, notifications, card payments, eSIMs, [charts](/docs/charts) and [articles from HTML](/docs/rich-text) need no native code of your own.

## How values cross

Arguments go to the native side as a JSON object keyed by parameter name, and the reply is decoded into the declared return type, with the same rules as [JSON decoding](/docs/http-json#decoding). A reply that doesn't fit is a runtime failure, not a silent conversion. A component's list and record arguments arrive as JSON too, and again whenever they change.

Each call is one JSON round trip, so keep native calls for platform work, not per-frame drawing; games use the canvas.

## Write the Swift and Kotlin

Put the implementations in the app's [project folder](/docs/glossary#project-folder), beside twila.toml. In a project `twila new` made, that's beside `app/`:

```text
app/
  app.twl
twila.toml
native/
  ios/
    Wallet.swift
    Stars.swift
  android/
    Wallet.kt
    Stars.kt
```

Files are read from those two folders only, not subfolders. A release build generates the contracts, `App/TwilaNatives.swift` on iOS and `TwilaNatives.kt` on Android, and compiles your files against them. The generated files are rewritten on every build; read them for the exact signatures.

For `extern module Wallet`, write a class `WalletNative` that implements the generated `WalletModule`, with an initializer that takes no arguments. Implement every function. An `async` function gets a `reply` callback: call it once, when the work is done.

| Twila | Swift | Kotlin |
| --- | --- | --- |
| `Int` | `Int` | `Long` |
| `Float`, `Duration` | `Double` (a duration in seconds) | `Double` |
| `String`, `Id`, `Bool` | Native strings and booleans | Native strings and booleans |
| Lists of those | See the generated contract | Typed lists |
| Records and other shapes | Parsed JSON | Parsed JSON |

If a build can't find `WalletNative` or `StarsNative`, it says so before compiling.

## Show a native view

An `extern component` needs `fn init(...)`; without one, using it is E0207. Plain parameters become the view's properties, and function parameters such as `onPick: fn(Int)` become events sent back to Twila. Size it with the usual `width`, `height` and `grow`.

- **iOS:** the build generates `StarsComponent` and `StarsProps`. Write `StarsNative` as a SwiftUI view with `init(props: StarsProps)`, observing the props for changes.
- **Android:** write `StarsNative` with `make(context, props)` returning a `View`; `props.watch` tells you when arguments change. For Jetpack Compose, return a `ComposeView` and set `[android] compose = true` in [twila.toml](/docs/app-configuration#jetpack-compose).

Generated event methods, such as `onPick`, send their arguments back to the Twila handler.

## Where your code runs

| Running in | Module calls | Native views |
| --- | --- | --- |
| Headless tests and the web preview | Logged, then answered from mocks or with the type's empty value | A placeholder; the web preview's is labelled with the component's name |
| The standard phone dev hosts | The same, unless you rebuild a host with your code | A placeholder |
| A release build with your `native/` files | Your implementation | Your view |

A dev host can't compile your Swift or Kotlin during a reload. Use a release build to try them.

## Mock native calls

Mocks go in the same `.mocks.json` list as HTTP mocks, or a file passed with `--mocks`:

```json
[
  {"native": "Wallet.balance", "result": 120},
  {"native": "Wallet.pay", "result": true, "delay": 1}
]
```

A matching mock wins over a real implementation. Without one, a call gets its type's empty value and a warning, once per function. A test that passes with an empty balance or a mocked payment doesn't prove the native code works.

## Before you write a native view

Check the built-in views first. Charts, rings and QR codes are built in and drawn natively, with nothing to compile: see [Charts, rings and QR codes](/docs/charts). Ridge Bank's spending chart was an `extern component` in Swift Charts and Compose until it moved to the built-in `Chart` (ADR-042); its [charts guide](/examples/ridge-bank/charts) shows the result. The `Stars` view above is the pattern to follow for a view Twila doesn't have.

**Next:** use the phone's built-in features with [Device APIs](/docs/device-apis).
