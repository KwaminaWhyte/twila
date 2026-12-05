---
title: "Native modules"
description: "Implement app-specific Swift and Kotlin modules and native views."
lastUpdated: 1796428800000
prev: {"text": "Games", "link": "/docs/games"}
next: {"text": "Device APIs", "link": "/docs/device-apis"}
---

# Native modules

Native modules connect Kente declarations to app-specific Swift and Kotlin code. Native components embed a SwiftUI view or an Android view, including a ComposeView, in the normal UI. Both are implemented in development, with generated bindings during release builds.

For common phone capabilities, start with the built-in [device APIs](/docs/device-apis). Custom modules are useful when the app needs a platform API or an existing native library that Kente does not wrap.

## Declare the boundary

This declaration comes from the runtime's native-code fixture:

<<< @/snippets/native-declarations.kn

`Wallet.balance` returns an `Int` immediately. `Wallet.pay` is `async`, so Kente callers await its reply. Parameters and return types describe the data crossing the boundary. They are checked at the Kente call site and used to generate the native protocol or interface.

Calls encode arguments as a JSON object keyed by parameter name. The reply is decoded into the declared return type using the same fitting rules as typed JSON. A malformed or incorrectly shaped native reply is a runtime failure; the bridge does not silently turn it into the expected type.

Keep this boundary for platform work. It incurs a JSON call per operation and is not the drawing path for per-frame game updates; games use the canvas renderer.

## Implement the generated contract

Place files beside your app using this structure:

```text
app.kn
kente.toml
native/
  ios/
    Wallet.swift
    Stars.swift
  android/
    Wallet.kt
    Stars.kt
```

`kente build ios app.kn` generates `App/KenteNatives.swift`; `kente build android app.kn` generates `KenteNatives.kt` in the generated app's Java source tree. The build includes the app's `.swift` or `.kt` files from the corresponding directory. Files are scanned directly in that directory, so keep implementation sources there rather than in nested folders.

For `extern module Wallet`, provide `WalletNative` implementing the generated `WalletModule`. The generated registration creates it with a no-argument initializer or constructor. Implement every declared function. Async native methods receive a `reply` callback; call it once when the operation completes. Generated adapters return that result to the suspended Kente task.

Swift maps Kente `Int` to `Int`, while Kotlin uses `Long`. `Float` and `Duration` use `Double`, with durations expressed in seconds. Strings, IDs and booleans also receive native types. Lists of supported primitive values also receive typed Kotlin lists. Other shapes, including records and unsupported collections, use parsed JSON values. Read the generated contract for the exact signature rather than assuming every model becomes a generated native class.

Generated files are rewritten on each build. Keep implementations in `native/` and use the generated contract as the reference. A build reports a missing `WalletNative` or `StarsNative` before proceeding when it cannot find an implementation name; native compilation then checks the contract.

## Declare a native view

An `extern component` needs `fn init(...)`. Omitting that initializer is E0207. Plain initializer parameters become view properties; function parameters such as `onPick: fn(Int)` become events sent back to Kente. The full fixture mounts the component with an explicit height and sends selected values back to state:

<<< @/snippets/native-demo.kn

For `Stars`, iOS generates `StarsComponent` and `StarsProps`. Implement `StarsNative` as a SwiftUI view with `init(props: StarsProps)` and observe the props for changes. Android generates the same contract names; `StarsNative` implements `make(context, props)` and returns a `View`. `props.watch` lets it respond when arguments change. Generated event methods, such as `onPick`, send event arguments back to the Kente handler.

Use normal `width`, `height` and `grow` layout arguments to size the native view. To use Jetpack Compose in the Android implementation, enable `[android] compose = true` in [app configuration](/docs/app-configuration#enable-jetpack-compose).

## Know which host runs your code

| Environment | Custom module calls | Custom components |
| --- | --- | --- |
| Headless tests and browser preview | Logged, then mocked or answered with an empty value | Placeholder |
| Standard Android/iOS dev host | Same fallback unless rebuilt with the app's custom code | Placeholder without a registered implementation |
| Release app with native sources | Generated bridge calls the implementation | Registered native view |

Built-in device modules are already implemented in the phone hosts. A standard dev host cannot dynamically compile your app's Swift or Kotlin during a `.kn` hot reload; rebuild a custom host or use a release app to exercise that code.

## Follow the Bank chart implementation

The [Ridge Bank example](/examples#ridge-bank) includes a complete `SpendingChart` integration. Its declaration passes a list of values, labels and an event callback:

<<< @/snippets/bank-chart.kn

The Home component supplies computed lists and stores the selected bar index:

<<< @/snippets/bank-chart-use.kn

The SwiftUI implementation observes `SpendingChartProps` and draws with Swift Charts. The Android implementation watches props, updates Compose state and returns a ComposeView. Both send the picked index through `onPick`, which updates the Kente label. Changing Week to Month sends new values and labels to the native view.

Read the [Swift implementation](%GITHUB%/blob/main/examples/bank/native/ios/SpendingChart.swift) and [Kotlin implementation](%GITHUB%/blob/main/examples/bank/native/android/SpendingChart.kt) alongside the generated contracts. The example's `kente.toml` enables Compose; the generated Android activity provides the lifecycle needed by ComposeView.

The [roadmap record](%GITHUB%/blob/main/docs/07-roadmap.md) marks the SwiftUI/Compose release integration criterion complete on both phones. That is an existing project record, not a new device run from this documentation update. The low-end Dodge performance criterion remains open.

## Mock custom calls

Use a companion `.mocks.json` or the `--mocks` option. Native mocks use a function name and result:

```json
[
  {"native": "Wallet.balance", "result": 120},
  {"native": "Wallet.pay", "result": true, "delay": 1}
]
```

These are the native mock records used by the runtime tests. Mock matching takes precedence over a host implementation. Without a match or implementation, the runtime returns the type's empty value and warns once per custom function. A passing preview with an empty balance or a mocked payment is not evidence that its real native integration works.

See [Tests](/docs/tests) for repeatable app behavior and [ADR-017](%GITHUB%/blob/main/docs/08-decisions.md#adr-017-native-modules-and-components-cross-one-json-bridge) for the bridge design.
