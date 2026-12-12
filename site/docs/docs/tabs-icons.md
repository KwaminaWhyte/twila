---
title: "Tabs and icons"
description: "Top-level tabs, a stack per tab, badges and icon names on every platform."
lastUpdated: 1796688000000
prev: {"text":"Navigation and screens","link":"/docs/navigation"}
next: {"text":"Search, refresh and input","link":"/docs/platform-interactions"}
---

# Tabs and icons

`Tabs` puts the app's top-level destinations in the platform's tab bar, with one `Tab` for each. Ridge Bank has four:

<<< @/snippets/bank-main-tabs.twl

`Tab("Home", icon: "house")` names the bar item and picks its icon, and its block is the content: here a component, which can hold a `Screen`, state and controls like anywhere else. The tab's label and the screen's title are separate.

`title` is required; `icon` and `badge` are optional. Content without a `Tab` around it takes its label from its first `Screen`'s title. A screen opened from a tab with `go` covers the tab bar, and going back brings the bar back. That is the usual structure, and Ridge Bank's: the tabs hold the top-level screens, and everything past them, such as a receipt, a card or the steps of a transfer, opens over the bar. To keep the bar under those screens instead, give each tab [its own stack](#a-stack-per-tab).

## Switch tabs from code

`Tabs(selection:)` takes a binding to an `Int`: the tab showing, where 0 is the first. It works both ways: when the person picks a tab, Twila sets it, and when your code sets it, the bar switches. Ridge Bank keeps it in app state:

<<< @/snippets/bank-app-tab.twl

A banner on Home sends the person to the Cards tab, the third:

<<< @/snippets/bank-manage-cards.twl

Without `selection:`, the bar remembers the last tab picked by itself.

## Show a badge

`Tab(badge:)` takes a `String?` and shows it as a small count on the tab; `none` hides it. `frozenBadge()` above counts frozen cards and gives `none` when there are none, so the badge comes and goes with the data. iOS uses the system tab bar badge; Android and the web preview draw a red pill.

Tapping the tab already showing scrolls its content back to the top, on every platform, with nothing to write. With [a stack per tab](#a-stack-per-tab), it first goes back to the tab's first screen.

## A stack per tab

By default a screen opened with `go` covers the tab bar, whichever tab it came from. With `Tabs(stacks: true)` in the app's first screen, each tab keeps its own navigation stack instead, and the tab bar stays under it:

- A `go` that pushes while a tab shows opens the screen inside that tab, with the bar still under it.
- Switching tabs shows the other tab's stack as it was left. Switching back finds this one as it was, state and scroll position included.
- Tapping the tab already showing goes back to its first screen. If a screen on top has [`confirmLeave:`](/docs/navigation#ask-before-leaving), it asks first. At the first screen, the tap scrolls it to the top.
- A screen shown as `.modal`, `.fullScreen` or `.sheet` still covers everything, tab bar included, and so does anything opened over it.
- `back`, `back with`, `await go`, `back to`, `replace`, the platform's back and hot reload all work on the stack of the tab showing.
- Setting `selection:` in code brings that tab's stack along: set the tab, then `go`, and the screen opens on that tab.

This small app has two tabs, each with its own stack. The `Last order` button on Account sets the tab in code and opens an order on Orders:

<<< @/snippets/standalone/tabstack.twl

| Platform | Screens inside a tab |
| --- | --- |
| iOS | Live in the tab's page of the tab bar controller, with UIKit's push and edge swipe; the iOS 26 floating bar stays over them |
| Android | Laid out above the Material navigation bar; the system back closes the tab's top screen |
| Web preview | Laid out above the row of tab buttons |

Leave `stacks:` off, as Ridge Bank does, when screens past the tabs should take the whole screen. The default is off.

## How it looks on each platform

| Platform | The tab bar |
| --- | --- |
| iOS | UIKit's tab bar controller. On iOS 26 the Liquid Glass bar floats above the home indicator, and content scrolls under it to the screen's edge |
| Android | A Material 3 navigation bar, with space reserved for it |
| Web preview | A row of tab buttons with the same labels and icons |

Don't add a blank spacer to make room for the bar; each host handles the insets so the last item stays reachable. An app can start straight on its `Tabs`, with no screen before them, on both phones. (On iOS, apps and dev hosts built before `252b718` could crash with "bad op tag" when an app started on `Tabs`; [rebuild the dev host](/docs/dev-mode#keep-the-phone-dev-hosts-current) if yours does.) The web preview doesn't copy UIKit's glass, so judge the look on a phone.

## Choose icon names

`Icon` and `Tab(icon:)` take SF Symbol names. iOS draws that symbol. Android and the web preview draw the closest glyph from Twila's bundled Material table:

| Name | Android and web glyph |
| --- | --- |
| `house` | Home |
| `person` | Person |
| `arrow.left.arrow.right` | Swap arrows |
| `creditcard` | Credit card |
| `gearshape` | Settings |
| `magnifyingglass` | Search |
| `bell` | Notifications |
| `chart.bar` | Bar chart |
| `doc` | Document |
| `checkmark.circle` | Check circle |
| `bookmark`, `bookmark.fill` | Bookmark, outlined and filled |
| `newspaper`, `newspaper.fill` | Newspaper |
| `doc.text` | Article |
| `play.fill`, `pause.fill`, `stop.fill` | Play, pause and stop |
| `play.circle`, `play.circle.fill`, `pause.circle`, `pause.circle.fill` | Play and pause in a circle, outlined and filled |
| `play.rectangle`, `play.rectangle.fill` | A video player's play button |
| `video`, `video.fill` | Video camera |
| `sun.max`, `cloud.sun`, `cloud`, `cloud.rain`, `cloud.drizzle`, `cloud.snow`, `cloud.bolt`, `cloud.fog` | The weather |
| `sunrise`, `sunset`, `umbrella`, `snowflake` | The same |
| `arrow.uturn.backward`, `arrow.uturn.forward` | Undo and redo |
| `repeat`, `arrow.counterclockwise` | Repeat and replay |
| `paintbrush`, `scribble`, `textformat`, `face.smiling`, `sparkles` | Brush, scribble, text, smile and sparkles |
| `circle`, `checkmark.circle.fill` | An empty circle and a filled check |
| `fork.knife`, `cup.and.saucer`, `car`, `bus`, `fuelpump`, `figure.walk` | Food, coffee, and ways to get about |
| `cross.case`, `book`, `graduationcap`, `film`, `gamecontroller`, `tshirt`, `pawprint` | Health, reading, school, fun, clothes and pets |
| `leaf`, `bolt`, `drop`, `lightbulb`, `target`, `paintpalette`, `hand.raised`, `iphone` | The same; `target` is a goal |
| `chart.line.uptrend.xyaxis`, `backward.fill`, `forward.fill`, `line.3.horizontal` | A rising line, rewind, fast forward and a drag handle |

The table is a subset of SF Symbols. A variant missing from it draws as its base name: `folder.fill` draws as `folder`. Where Material has no filled twin, both names draw the same glyph on Android and the web: `newspaper` and `newspaper.fill`, `play.rectangle` and `play.rectangle.fill`, `video` and `video.fill`. A name with no base in the table draws nothing on Android and the web, even when iOS knows it, so keep a text label beside icons and look at every platform you support. The full table is the `MAP` in [`tools/icons/gen.py`](%GITHUB%/blob/main/tools/icons/gen.py); to add a name, add it there and regenerate both platform tables. The glyphs ship inside the app, with no icon font to download; their licence is in the [Android notice](%GITHUB%/blob/main/hosts/android/twila/NOTICE).

## Test tabs

Tests and `twila drive` switch tabs by tapping the label: `tap("Cards")`. Controls in hidden tabs are ignored, so a button with the same label on another tab can't take the tap. A bound `selection` sees these taps too:

<<< @/snippets/bank-badge-test.twl

The tab bar's items are in `spoken()`, so a test can check whether the bar is under a screen. Ridge Bank checks that a receipt covers it, and that going back brings it back:

<<< @/snippets/bank-tab-cover-test.twl

With a stack per tab, tap a tab's label to switch stacks, and tap it again to go back to its first screen. The tests in the two-tab sample above check both.

**Next:** add search, pull to refresh and swipe actions in [Search, refresh and input](/docs/platform-interactions).
