---
title: "Tabs and icons"
description: "Top-level tabs, badges and icon names on every platform."
lastUpdated: 1796601600000
prev: {"text":"Navigation and screens","link":"/docs/navigation"}
next: {"text":"Search, refresh and input","link":"/docs/platform-interactions"}
---

# Tabs and icons

`Tabs` puts the app's top-level destinations in the platform's tab bar, with one `Tab` for each. Ridge Bank has four:

<<< @/snippets/bank-main-tabs.kn

`Tab("Home", icon: "house")` names the bar item and picks its icon, and its block is the content: here a component, which can hold a `Screen`, state and controls like anywhere else. The tab's label and the screen's title are separate.

`title` is required; `icon` and `badge` are optional. Content without a `Tab` around it takes its label from its first `Screen`'s title. Screens opened from a tab with `go` cover the tab bar.

## Switch tabs from code

`Tabs(selection:)` takes a binding to an `Int`: the tab showing, where 0 is the first. It works both ways: when the person picks a tab, Kente sets it, and when your code sets it, the bar switches. Ridge Bank keeps it in app state:

<<< @/snippets/bank-app-tab.kn

A banner on Home sends the person to the Cards tab, the third:

<<< @/snippets/bank-manage-cards.kn

Without `selection:`, the bar remembers the last tab picked by itself.

## Show a badge

`Tab(badge:)` takes a `String?` and shows it as a small count on the tab; `none` hides it. `frozenBadge()` above counts frozen cards and gives `none` when there are none, so the badge comes and goes with the data. iOS uses the system tab bar badge; Android and the web preview draw a red pill.

Tapping the tab already showing scrolls its content back to the top, on every platform, with nothing to write.

## How it looks on each platform

| Platform | The tab bar |
| --- | --- |
| iOS | UIKit's tab bar controller. On iOS 26 the Liquid Glass bar floats above the home indicator, and content scrolls under it to the screen's edge |
| Android | A Material 3 navigation bar, with space reserved for it |
| Web preview | A row of tab buttons with the same labels and icons |

Don't add a blank spacer to make room for the bar; each host handles the insets so the last item stays reachable. The web preview doesn't copy UIKit's glass, so judge the look on a phone.

## Choose icon names

`Icon` and `Tab(icon:)` take SF Symbol names. iOS draws that symbol. Android and the web preview draw the closest glyph from Kente's bundled Material table:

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

The table is a subset of SF Symbols. A variant missing from it draws as its base name: `doc.text` draws as `doc`. A name with no base in the table draws nothing on Android and the web, even when iOS knows it, so keep a text label beside icons and look at every platform you support. The full table is the `MAP` in [`tools/icons/gen.py`](%GITHUB%/blob/main/tools/icons/gen.py); to add a name, add it there and regenerate both platform tables. The glyphs ship inside the app, with no icon font to download; their licence is in the [Android notice](%GITHUB%/blob/main/hosts/android/kente/NOTICE).

## Test tabs

Tests and `kente drive` switch tabs by tapping the label: `tap("Cards")`. Controls in hidden tabs are ignored, so a button with the same label on another tab can't take the tap. A bound `selection` sees these taps too:

<<< @/snippets/bank-badge-test.kn

**Next:** add search, pull to refresh and swipe actions in [Search, refresh and input](/docs/platform-interactions).
