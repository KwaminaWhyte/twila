---
title: "Error index"
description: "Every diagnostic code and what it means."
lastUpdated: 1796688000000
prev: {"text":"Glossary","link":"/docs/glossary"}
next: {"text":"Using Twila with an agent","link":"/docs/agents"}
---

# Error index

Every diagnostic Twila reports has a stable code. Find it here, or run `twila explain` with the code for the long explanation, with a wrong and a right example.

```sh
twila explain E0302
```

A code with no explanation names the likely one: `twila explain E0299` asks whether you meant E0209, and `twila explain 204` finds E0204.

Each message says what happened, why, and how to fix it, often with a fix-it under `help:`. `twila check --json` gives the same diagnostics as JSON. The codes and titles below come from the compiler's `twila explain` entries at `22e2d84`; the warnings at `9a4ab84`; E0133 and E0213 at `a6b3af5`; E0214 to E0217 and E0220 at `605f8f5`; E0221 and E0231 to E0235 at `30ab6cc`; E0236 to E0238 at `1bf44b6`; E0107's `on change` cases at `c4ec475`; E0134 and the other frameworks' words below with ADR-051, and E0134's list as `twila explain E0134` gives it at `f005e5cc`, with E0303's title and the list words above (ADR-054 and ADR-055).

## Habits from other languages

A word from SwiftUI, Compose, Flutter, React, Swift, Kotlin or TypeScript gets Twila's word, under the code the mistake already has: `VStack` (E0101) says `Column`, `print` and `null` (E0102) say `log` and `none`, `onClick:` and `spacing:` (E0202) say the `{ }` block and `gap:`, `items.length` and `push` (E0203) say `count` and `append`, and `fold`, `maxBy`, `flatten`, `firstIndex` and `distinct` (E0203) say `reduce`, `max`, `flatMap`, `indexOf` and `unique`. `enumerated` says to loop with two names, `for i, item in items`. More get a fix the same way: `console.log` and `str(n)` (E0102) become `log` and `"{n}"`; `Array`, `Double`, `number`, `Void` and `Any` (E0103) name Twila's type, such as `Float`; `name || "Guest"` (E0204) becomes `name ?? "Guest"`; `Text("Hi").font(.title)` (E0203) moves into `Text("Hi", style: .title)`; and a method called on an optional (E0206) gets `?.`. When a rename is all it takes, `help:` has the fix.

Syntax from Swift, JavaScript, Kotlin or Python is E0134, "Twila says this another way". The error names Twila's form, most have a fix that `twila fix` applies, and the checker reads on as if you'd written Twila's form, so one habit gives one error. `twila explain E0134` lists them all, side by side with Twila's way:

| Habit | Twila |
| --- | --- |
| `func`, `function`, `fun`, `def` | `fn` |
| `const`, `val` | `let` |
| `let mut` | `var` |
| `class`, `struct` | `type` |
| `import http` | `use http` |
| `c ? a : b` | `if c { a } else { b }` |
| `count++` | `count += 1` |
| `a and b`, `a or b`, `not a` | `a && b`, `a \|\| b`, `!a` |
| `a === b`, `a !== b` | `a == b`, `a != b` |
| `elif` | `else if` |
| `switch`, `when` | `match value { 0 => a ... _ => b }` |
| `case .idle:`, `.idle ->` | `.idle =>` |
| `default:`, `else ->` | `_ =>` |
| `enum S { case a; b, c }` | one case per line: `a`, `b`, `c` |
| `guard let x = y else { ... }` | `if let x = y { ... }` |
| `value!` | `if let x = value { ... }`, or `value ?? fallback` |
| `for (i, x) in items` | `for i, x in items` |
| `for (var i = 0; i < n; i++)` | `for i in 0..<n` |
| `new User(...)` | `User(...)` |
| `f"Hi {name}"` | `"Hi {name}"` |
| `(x) => x * 2`, `{ x -> x * 2 }` | `{ x in x * 2 }` |
| `{ $0 > 1 }` | `{ it > 1 }` |
| `fn f(): Int`, `throws` | `fn f() -> Int ! SomeError` |
| `try { ... } catch (e) { ... }` | `call() catch e { ... }` |
| `[Int]`, `string[]`, `[K: V]` | `List<Int>`, `List<String>`, `Map<K, V>` |
| `let [a, b] = pair` | `let a = pair[0]`, each on its own line |
| `color: #FF0000` | `color brand = #FF0000` in `theme { }`, then `.brand` |
| `raise MyError()` | `throw MyError()`, in a function marked `! MyError`; see [Fail with your own error](/docs/errors#fail-with-your-own-error) |


## Names and syntax

| Code | Means | More |
| --- | --- | --- |
| E0101 | There's no view with that name | `twila explain E0101` |
| E0102 | There's nothing with that name here | `twila explain E0102` |
| E0103 | That isn't a type | `twila explain E0103` |
| E0104 | A name is declared twice | `twila explain E0104` |
| E0105 | `it` or `self` used where it has no value | `twila explain E0105` |
| E0106 | That isn't a screen | `twila explain E0106` |
| E0107 | An event this declaration doesn't have, or an `on change` that watches a binding (`$query`), names a value (`value: query`) or watches nothing | [React to a change](/docs/state#react-to-a-change) |
| E0108 | A declaration in the wrong place | `twila explain E0108` |
| E0109 | A misspelled keyword | `twila explain E0109` |
| E0120 | Text never ends | `twila explain E0120` |
| E0121 | A `{` in text is never closed | `twila explain E0121` |
| E0122 | A backslash or brace in text that Twila can't read | `twila explain E0122` |
| E0123 | A character Twila doesn't use | `twila explain E0123` |
| E0124 | A bracket is never closed | `twila explain E0124` |
| E0125 | A closing bracket with nothing to close | `twila explain E0125` |
| E0126 | Twila expected something else here, such as a keyword used as a name; the explanation lists the keywords | `twila explain E0126` |
| E0127 | Two statements on one line | `twila explain E0127` |
| E0128 | Twila has no tuples | `twila explain E0128` |
| E0129 | A number needs a digit before the dot | `twila explain E0129` |
| E0130 | Nested too deeply | `twila explain E0130` |
| E0131 | A text pattern's `{ }` needs a name | [Page](/docs/e0131) |
| E0132 | A theme text token names a font the app doesn't have | [Page](/docs/e0132) |
| E0133 | `secure` state must also be `stored` | [Secure storage](/docs/secure-storage#mistakes-the-checker-catches) |
| E0134 | Twila says this another way: syntax from another language, such as `func`, `class`, `a ? b : c`, `x++`, `switch`, `try { } catch`, `raise`; see [Habits from other languages](#habits-from-other-languages) | `twila explain E0134` |
| E0135 | A whole number is too big for an `Int` | `twila explain E0135` |

## Types

| Code | Means | More |
| --- | --- | --- |
| E0201 | This value has the wrong type | `twila explain E0201` |
| E0202 | The arguments don't match | `twila explain E0202` |
| E0203 | That value has no such field or method | `twila explain E0203` |
| E0204 | This operator doesn't work on these types | [Page](/docs/e0204) |
| E0205 | Twila can't work out the type | `twila explain E0205` |
| E0206 | This might be `none` | `twila explain E0206` |
| E0207 | This can't be called or indexed, including an `extern component` without `fn init` | [Native views](/docs/native-modules#show-a-native-view) |
| E0208 | This can't be changed | `twila explain E0208` |
| E0209 | This `match` doesn't handle every case | `twila explain E0209` |
| E0210 | That case doesn't exist | `twila explain E0210` |
| E0211 | This type doesn't have what the interface needs | `twila explain E0211` |
| E0212 | This should give a value but doesn't | `twila explain E0212` |
| E0213 | `secure stored state` keeps plain data, not an entity or a function | [Secure storage](/docs/secure-storage#mistakes-the-checker-catches) |
| E0214 | A `stored entity` needs an `id: Id` that never changes | [Local database](/docs/local-database#declare-a-stored-entity) |
| E0215 | A stored record keeps plain data | [Local database](/docs/local-database#declare-a-stored-entity) |
| E0216 | `indexed` is for a simple field of a `stored entity` | [Local database](/docs/local-database#fast-queries-with-indexed) |
| E0217 | Records kept on phones can't follow this change | [Local database](/docs/local-database#change-the-fields) |
| E0220 | twila.toml has no such key in `[env]` | [Environments](/docs/environments#mistakes-the-checker-catches) |
| E0221 | twila.toml has no such sign-in provider | [Sign-in](/docs/sign-in#mistakes-the-checker-catches) |

## Failure and waiting

| Code | Means | More |
| --- | --- | --- |
| E0301 | This takes time, so it needs `await` | `twila explain E0301` |
| E0302 | This can fail, and nothing handles it | `twila explain E0302` |
| E0303 | `try` and `throw` need a function that can fail | `twila explain E0303` |
| E0304 | `await` outside an `async` function | `twila explain E0304` |
| E0305 | The failure types don't match | `twila explain E0305` |
| E0306 | `try`, `await` or `catch` isn't needed | [Page](/docs/e0306) |
| E0307 | `back with` in a screen that returns nothing | [Page](/docs/e0307) |

## Views and bindings

| Code | Means | More |
| --- | --- | --- |
| E0401 | This needs a binding | `twila explain E0401` |
| E0402 | This can't be bound | `twila explain E0402` |
| E0411 | Views can't change state while drawing | `twila explain E0411` |
| E0236 | A widget can't show this view | [Widgets](/docs/widgets#mistakes-the-checker-catches) |
| E0237 | A widget's parameter needs a default | [Widgets](/docs/widgets#mistakes-the-checker-catches) |
| E0238 | This takes a widget | [Widgets](/docs/widgets#mistakes-the-checker-catches) |

## Background work

| Code | Means | More |
| --- | --- | --- |
| E0501 | Screen state can't be used on a background thread | `twila explain E0501` |
| E0502 | `background` must give back a value | `twila explain E0502` |
| E0503 | This can't be sent to a background thread | `twila explain E0503` |

## Modules

| Code | Means | More |
| --- | --- | --- |
| E0601 | There's no module with that name | `twila explain E0601` |
| E0602 | An imported file doesn't exist | `twila explain E0602` |
| E0603 | An imported name isn't there, or isn't `pub` | `twila explain E0603` |

## Packages and updates

| Code | Means | More |
| --- | --- | --- |
| E0231 | A package is imported in quotes, naming what you use | [Packages](/docs/packages#mistakes-the-checker-catches) |
| E0232 | A package isn't installed | [Packages](/docs/packages#mistakes-the-checker-catches) |
| E0233 | No version of a package fits everything that uses it | [Packages](/docs/packages#mistakes-the-checker-catches) |
| E0234 | An over-the-air update can't change native code | [Over-the-air updates](/docs/updates#store-rules) |
| E0235 | The update signing key is missing or wrong | [Over-the-air updates](/docs/updates#mistakes-the-tools-catch) |

## Tools and setup

| Code | Means | More |
| --- | --- | --- |
| E0701 | Rust isn't installed | `twila explain E0701` |
| E0702 | Rust can't build for a phone yet | `twila explain E0702` |
| E0703 | Cargo-ndk isn't installed | `twila explain E0703` |
| E0704 | No suitable Java JDK | `twila explain E0704` |
| E0705 | The Android SDK is missing or incomplete | `twila explain E0705` |
| E0706 | The Android NDK is missing | `twila explain E0706` |
| E0707 | Xcode isn't ready | `twila explain E0707` |
| E0708 | No certificate to sign iPhone builds | [Page](/docs/e0708) |

## Warnings

A code starting with W is a warning. `twila check` prints it with a fix-it, but it doesn't fail the check, and the app still runs and builds. See [Accessibility](/docs/accessibility#warnings-from-twila-check).

| Code | Means | More |
| --- | --- | --- |
| W0701 | A screen reader can't say what a tappable component does | `twila explain W0701` |
| W0702 | Theme colors too close for text to be read | `twila explain W0702` |

**Next:** read how the compiler explains a mistake in [E0204](/docs/e0204).
