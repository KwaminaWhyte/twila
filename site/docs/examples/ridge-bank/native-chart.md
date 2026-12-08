---
title: "Ridge Bank: native chart"
description: Ridge Bank's spending chart, an extern component drawn with Swift Charts on iOS and a Compose Canvas on Android. The Kente declaration, how Home uses it, and both native files.
---

# Native chart

Home's spending chart is the one part of Ridge Bank not written in Kente. It's declared in Kente as an `extern component` and drawn by the platform: Swift Charts on iOS, a Jetpack Compose `Canvas` on Android. Kente sends it the values and labels, and it sends back which bar was tapped.

**Files:** [`chart.kn`](%GITHUB%/blob/main/examples/bank/chart.kn), [`native/ios/SpendingChart.swift`](%GITHUB%/blob/main/examples/bank/native/ios/SpendingChart.swift), [`native/android/SpendingChart.kt`](%GITHUB%/blob/main/examples/bank/native/android/SpendingChart.kt), the chart in [`screens/home.kn`](%GITHUB%/blob/main/examples/bank/screens/home.kn)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-home.webp" alt="Home in the browser preview. Under Spending, Week and Month, a dashed box reads SpendingChart, native view, shown on a phone." width="390" height="744" loading="lazy"><figcaption>In the preview and the dev hosts, a labelled placeholder stands in for the chart.</figcaption></figure>
</div>

## Where it runs

| Running in | What shows |
| --- | --- |
| `kente test` and `kente dev --web` | A placeholder labelled `SpendingChart` |
| The standard phone dev hosts | A placeholder |
| A release build (`kente build`) | The Swift or Kotlin chart |

A dev host can't compile Swift or Kotlin while you work, so you see the real chart in a release build. The [Native modules guide](/docs/native-modules#where-your-code-runs) explains why, and [Building for Android](/docs/android) and [Building for iOS](/docs/ios) show the build commands and signing. Note that release builds don't include `bank.mocks.json`, so a release build of Ridge Bank has no server to talk to.

## The declaration

<<< @/snippets/examples/bank-chart/chart.kn

`extern component` says "this view is written natively". `fn init(...)` lists what it takes:

- `values` and `labels` become the view's properties. They cross to the native side as JSON, and again whenever they change.
- `onPick: fn(Int)` is a function parameter, so it becomes an event: the native side calls it, and the Kente block runs.

`pub` lets `home.kn` import it. See [Show a native view](/docs/native-modules#show-a-native-view).

## Using it on Home

<<< @/snippets/examples/bank-chart/use.kn

It's used like any other view. `values` and `labels` come from functions that read `period`, so switching Week to Month sends new lists to the chart. `onPick` stores the tapped bar in `picked`, and `spentLabel()` then shows that bar's amount. `height:`, `says:` and `hint:` work as on every view, so a screen reader hears "Spending chart" and a hint.

## iOS: Swift Charts

<<< @/snippets/examples/full/bank/native/ios/SpendingChart.swift

A release build generates `SpendingChartComponent` and `SpendingChartProps` from the declaration. This file writes `SpendingChartNative`, a SwiftUI view:

- `@ObservedObject var props` redraws when Kente sends new values.
- One `BarMark` per value, using the index as the x value because labels repeat ("T", "S").
- A tap finds the bar under the finger, colours it gold and calls `props.onPick(i)`.
- `.onChange(of: values)` clears the pick when the period changes.

## Android: Compose

<<< @/snippets/examples/full/bank/native/android/SpendingChart.kt

`SpendingChartNative.make(context, props)` returns a `View`. It holds the values in Compose state, updates them in `props.watch { ... }`, and returns a `ComposeView` that draws rounded bars on a `Canvas`. A tap works out the bar from its x position and calls `props.onPick(i.toLong())`: a Kente `Int` is a Kotlin `Long`.

Compose needs one line in `kente.toml`:

<<< @/snippets/examples/bank-chart/compose.toml

## Kente features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `extern component`, `fn init` | `chart.kn` | [Native modules](/docs/native-modules#show-a-native-view) |
| Events with `fn(Int)` | `onPick` | [Native modules](/docs/native-modules#show-a-native-view) |
| `native/ios`, `native/android` | The two files | [Native modules](/docs/native-modules#write-the-swift-and-kotlin) |
| `[android] compose = true` | `kente.toml` | [App configuration](/docs/app-configuration#jetpack-compose) |
| `says:`, `hint:` | The chart | [Accessibility](/docs/accessibility) |

## Things to try

1. **Change the data.** Edit `spending()` in `home.kn`. In the preview the placeholder doesn't change, but `spentLabel()`'s total does.
2. **Change the colours.** Both files hard-code the theme's ink and gold. Change the gold in both and build again.
3. **Read the full guide.** [Native modules](/docs/native-modules) covers `extern module` for native functions, mocking native calls and the type table.

## Full source

<<< @/snippets/examples/bank-chart/chart.kn
