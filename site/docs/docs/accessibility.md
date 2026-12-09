---
title: "Accessibility"
description: "What a screen reader says for each view, says:, hint: and role:, checking it in a test, and the check warnings."
lastUpdated: 1796601600000
prev: {"text":"Animation","link":"/docs/animation"}
next: {"text":"Localization","link":"/docs/localization"}
---

# Accessibility

VoiceOver on iOS, TalkBack on Android and screen readers in the web preview read a Twila screen with nothing extra to write. They read the views in the order they're written. Three view arguments change what they say, a test can check it, and `twila check` warns about the two most common gaps.

## What each view says

Built-in views name themselves:

| View | A screen reader says |
| --- | --- |
| `Text` | Its words. With `style: .title` or `.headline` it's a heading |
| `Button` | Its label, then "button"; "dimmed" when `enabled: false` |
| `TextField` | Its placeholder, then its `error:` if it has one |
| `Image` | Its `description:` |
| `Icon` | Nothing |
| `Tab` | Its title, then "tab"; "selected" on the tab showing |
| `Banner` | Its message. An `.error` or `.warning` banner is read out as soon as it shows, so the person hears why a tap did nothing |

A component with `on tap` is one button. Its name is the words inside it, so a shortcut made of an icon and the text "Send" is read as "Send, button".

## Change what's said

Every view takes three more arguments, components included:

| Argument | Type | Does |
| --- | --- | --- |
| `says` | `String` | What a screen reader says in place of what the view shows. On a `Row` or `Column`, the group is read as one |
| `hint` | `String` | What happens when it's used, read after a pause: "Removes the card" |
| `role` | `Role` | What a screen reader calls it: `.header`, `.button`, `.link`, `.image`, or `.decoration`, which is skipped |

This app uses each of them:

<<< @/snippets/standalone/accessibility.twl

- The sparkles icon is only for looks, so `role: .decoration` skips it.
- The balance row says one thing, "Balance, GHS 40.00", instead of two stops.
- Each `Shortcut` has `on tap`, so it's one button named by its text.
- `Trash` shows only an icon, so the icon `says: "Delete"`.
- `Trash(hint: "Removes the card")` passes a view argument where the component is used. A component takes `says:`, `hint:`, `role:` and the other [shared arguments](/docs/built-in-views#arguments-every-view-takes) there, like any view: `Trash(says: "Delete card", padding: 4)`.
- `role: .header` makes "Offers" a heading without changing how it looks.

## Check it in a test

`spoken()` returns what a screen reader says on the screen showing, as a `List<String>`: one item per swipe, in order. Each item is the name, then what kind of thing it is, then the hint. Tabs come last:

```text
["Home, heading", "Send, button", "Home, tab, selected"]
```

The test above compares the whole list. Ridge Bank's [home screen](%GITHUB%/blob/main/examples/bank/app/screens/home.twl) checks that a few items are there with `contains`, and prints the list with `join` when one is missing.

From the terminal, `twila drive spoken` prints the same, one item per line. See [Driving an app](/docs/drive).

Tests and `twila drive` also find a view by its `says:`: `tap("Delete")` taps the `Trash` above, though it shows only an icon. Where several buttons show the same word, a `says:` for each tells them apart, for a screen reader and a test alike: Ridge Bank's accounts each have a **Copy** button that `says: "Copy the {a.name} account number"`, and its test taps `"Copy the Savings account number"`.

## Warnings from twila check

`twila check` also prints warnings. A warning doesn't fail the check, and doesn't stop a run or a build. The summary line counts them:

```text
✓ checked 1 file: no errors, 1 warning
```

| Code | Warns when | Fix-it |
| --- | --- | --- |
| W0701 | A component with `on tap` has no words inside, so it's read as "button" and nothing more | Adds `says:` to its view |
| W0702 | A theme text color is under 4.5:1 against what it sits on, in light or dark mode | Suggests a color that passes |

W0702 compares `text` and `muted` with `background` and `surface`, `onPrimary` with `primary` (a primary button), and `danger` with `background`. A color the theme doesn't set is the phone's own. The fix moves the text color toward black or white just far enough:

```text
warning[W0702]: `muted` text on `surface` is hard to read in light mode (2.0:1)

   ┌─ W0702_low_contrast.twl:3:9
   │
 3 │   color muted = #B0B0B0 / #8A8A8A
   │         ^^^^^ 2.0:1 against `surface`
   │
help: use #717171 / #8A8A8A
   │
 3 │   color muted = #717171 / #8A8A8A
   │
   = text needs at least 4.5:1 against what's behind it to be read in sunlight or with low vision (WCAG AA)
   = more: twila explain W0702
```

`twila explain W0701` and `twila explain W0702` give the long explanations. Both are in the [Error index](/docs/error-index#warnings).

**Next:** send and receive data in [HTTP and JSON](/docs/http-json).
