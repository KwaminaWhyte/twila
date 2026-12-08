---
title: "Error index"
description: "Every diagnostic code and what it means."
lastUpdated: 1796688000000
prev: {"text":"Glossary","link":"/docs/glossary"}
next: {"text":"Using Kente with an agent","link":"/docs/agents"}
---

# Error index

Every diagnostic Kente reports has a stable code. Find it here, or run `kente explain` with the code for the long explanation, with a wrong and a right example.

```sh
kente explain E0302
```

Each message says what happened, why, and how to fix it, often with a fix-it under `help:`. `kente check --json` gives the same diagnostics as JSON. The codes and titles below come from the compiler's `kente explain` entries at `22e2d84`; the warnings at `9a4ab84`; E0133 and E0213 at `a6b3af5`; E0214 to E0217 and E0220 at `605f8f5`; E0221 and E0231 to E0235 at `30ab6cc`; E0236 to E0238 at `1bf44b6`; E0107's `on change` cases at `c4ec475`; E0134 and the other frameworks' words below with ADR-049.

A word from SwiftUI, Compose, Flutter, React, Swift, Kotlin or TypeScript gets Kente's word, under the code the mistake already has: `VStack` (E0101) says `Column`, `print` and `null` (E0102) say `log` and `none`, `onClick:` and `spacing:` (E0202) say the `{ }` block and `gap:`, `items.length` and `push` (E0203) say `count` and `append`. When a rename is all it takes, `help:` has the fix.

## Names and syntax

| Code | Means | More |
| --- | --- | --- |
| E0101 | There's no view with that name | `kente explain E0101` |
| E0102 | There's nothing with that name here | `kente explain E0102` |
| E0103 | That isn't a type | `kente explain E0103` |
| E0104 | A name is declared twice | `kente explain E0104` |
| E0105 | `it` or `self` used where it has no value | `kente explain E0105` |
| E0106 | That isn't a screen | `kente explain E0106` |
| E0107 | An event this declaration doesn't have, or an `on change` that watches a binding (`$query`), names a value (`value: query`) or watches nothing | [React to a change](/docs/state#react-to-a-change) |
| E0108 | A declaration in the wrong place | `kente explain E0108` |
| E0109 | A misspelled keyword | `kente explain E0109` |
| E0120 | Text never ends | `kente explain E0120` |
| E0121 | A `{` in text is never closed | `kente explain E0121` |
| E0122 | A backslash or brace in text that Kente can't read | `kente explain E0122` |
| E0123 | A character Kente doesn't use | `kente explain E0123` |
| E0124 | A bracket is never closed | `kente explain E0124` |
| E0125 | A closing bracket with nothing to close | `kente explain E0125` |
| E0126 | Kente expected something else here | `kente explain E0126` |
| E0127 | Two statements on one line | `kente explain E0127` |
| E0128 | Kente has no tuples | `kente explain E0128` |
| E0129 | A number needs a digit before the dot | `kente explain E0129` |
| E0130 | Nested too deeply | `kente explain E0130` |
| E0131 | A text pattern's `{ }` needs a name | [Page](/docs/e0131) |
| E0132 | A theme text token names a font the app doesn't have | [Page](/docs/e0132) |
| E0133 | `secure` state must also be `stored` | [Secure storage](/docs/secure-storage#mistakes-the-checker-catches) |
| E0134 | Syntax from another language: `func`, `const`, `a ? b : c`, `x++`, `switch`, `guard`, `value!`, `for (i, x) in`, a `#hex` color in code | `kente explain E0134` |

## Types

| Code | Means | More |
| --- | --- | --- |
| E0201 | This value has the wrong type | `kente explain E0201` |
| E0202 | The arguments don't match | `kente explain E0202` |
| E0203 | That value has no such field or method | `kente explain E0203` |
| E0204 | This operator doesn't work on these types | [Page](/docs/e0204) |
| E0205 | Kente can't work out the type | `kente explain E0205` |
| E0206 | This might be `none` | `kente explain E0206` |
| E0207 | This can't be called or indexed, including an `extern component` without `fn init` | [Native views](/docs/native-modules#show-a-native-view) |
| E0208 | This can't be changed | `kente explain E0208` |
| E0209 | This `match` doesn't handle every case | `kente explain E0209` |
| E0210 | That case doesn't exist | `kente explain E0210` |
| E0211 | This type doesn't have what the interface needs | `kente explain E0211` |
| E0212 | This should give a value but doesn't | `kente explain E0212` |
| E0213 | `secure stored state` keeps plain data, not an entity or a function | [Secure storage](/docs/secure-storage#mistakes-the-checker-catches) |
| E0214 | A `stored entity` needs an `id: Id` that never changes | [Local database](/docs/local-database#declare-a-stored-entity) |
| E0215 | A stored record keeps plain data | [Local database](/docs/local-database#declare-a-stored-entity) |
| E0216 | `indexed` is for a simple field of a `stored entity` | [Local database](/docs/local-database#fast-queries-with-indexed) |
| E0217 | Records kept on phones can't follow this change | [Local database](/docs/local-database#change-the-fields) |
| E0220 | kente.toml has no such key in `[env]` | [Environments](/docs/environments#mistakes-the-checker-catches) |
| E0221 | kente.toml has no such sign-in provider | [Sign-in](/docs/sign-in#mistakes-the-checker-catches) |

## Failure and waiting

| Code | Means | More |
| --- | --- | --- |
| E0301 | This takes time, so it needs `await` | `kente explain E0301` |
| E0302 | This can fail, and nothing handles it | `kente explain E0302` |
| E0303 | `try` needs a function that can fail | `kente explain E0303` |
| E0304 | `await` outside an `async` function | `kente explain E0304` |
| E0305 | The failure types don't match | `kente explain E0305` |
| E0306 | `try`, `await` or `catch` isn't needed | [Page](/docs/e0306) |
| E0307 | `back with` in a screen that returns nothing | [Page](/docs/e0307) |

## Views and bindings

| Code | Means | More |
| --- | --- | --- |
| E0401 | This needs a binding | `kente explain E0401` |
| E0402 | This can't be bound | `kente explain E0402` |
| E0411 | Views can't change state while drawing | `kente explain E0411` |
| E0236 | A widget can't show this view | [Widgets](/docs/widgets#mistakes-the-checker-catches) |
| E0237 | A widget's parameter needs a default | [Widgets](/docs/widgets#mistakes-the-checker-catches) |
| E0238 | This takes a widget | [Widgets](/docs/widgets#mistakes-the-checker-catches) |

## Background work

| Code | Means | More |
| --- | --- | --- |
| E0501 | Screen state can't be used on a background thread | `kente explain E0501` |
| E0502 | `background` must give back a value | `kente explain E0502` |
| E0503 | This can't be sent to a background thread | `kente explain E0503` |

## Modules

| Code | Means | More |
| --- | --- | --- |
| E0601 | There's no module with that name | `kente explain E0601` |
| E0602 | An imported file doesn't exist | `kente explain E0602` |
| E0603 | An imported name isn't there, or isn't `pub` | `kente explain E0603` |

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
| E0701 | Rust isn't installed | `kente explain E0701` |
| E0702 | Rust can't build for a phone yet | `kente explain E0702` |
| E0703 | Cargo-ndk isn't installed | `kente explain E0703` |
| E0704 | No suitable Java JDK | `kente explain E0704` |
| E0705 | The Android SDK is missing or incomplete | `kente explain E0705` |
| E0706 | The Android NDK is missing | `kente explain E0706` |
| E0707 | Xcode isn't ready | `kente explain E0707` |
| E0708 | No certificate to sign iPhone builds | [Page](/docs/e0708) |

## Warnings

A code starting with W is a warning. `kente check` prints it with a fix-it, but it doesn't fail the check, and the app still runs and builds. See [Accessibility](/docs/accessibility#warnings-from-kente-check).

| Code | Means | More |
| --- | --- | --- |
| W0701 | A screen reader can't say what a tappable component does | `kente explain W0701` |
| W0702 | Theme colors too close for text to be read | `kente explain W0702` |

**Next:** read how the compiler explains a mistake in [E0204](/docs/e0204).
