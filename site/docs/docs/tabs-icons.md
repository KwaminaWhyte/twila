---
title: "Tabs and icons"
description: "Label native tabs, choose icons and understand platform layout."
lastUpdated: 1796428800000
prev: { text: Navigation and screens, link: /docs/navigation }
next: { text: Theming and dark mode, link: /docs/theming }
---

# Tabs and icons

Use `Tabs` for top-level destinations and one `Tab` for each item in the bar. A tab gives its content a stable label and an optional icon. Ordinary `go`, `replace` and `back` navigation still handle flows opened from those destinations.

## Name each destination

Ridge Bank declares four tabs, each containing a reusable component:

<<< @/snippets/bank-tabs.kn

`Tab("Home", icon: "house")` names the bar item and selects an icon. `HomeTab()` supplies its content. The component can contain a `Screen`, state and controls just as it does elsewhere. The tab label is independent of that screen's title.

The `title` argument is required; `icon` is optional. Existing `Tabs` content without a `Tab` wrapper still takes its label from its first descendant `Screen`. Prefer explicit wrappers when labels and icons are part of the app's navigation design.

## Understand native layout

| Host | Tab presentation and content |
| --- | --- |
| iOS | UIKit's system tab bar controller; on iOS 26 its Liquid Glass bar floats above the home indicator |
| Android | A Material-style navigation bar with an icon and text for each destination |
| Browser preview | A row of tab buttons using the same labels and mapped icons |

On iOS, tab content reaches the screen's lower edge and scrolls under the floating bar. The host manages the safe-area and scroll-indicator insets so the final content remains reachable. The screen toolbar also shades content as it scrolls beneath the title area. Avoid adding a fixed blank spacer to imitate an older bottom bar: that fights the host's layout.

Android reserves space for its bar. Long `Screen` content scrolls within the available area, including when that screen is nested in a component inside a tab. Use the platform host to judge these differences; the HTML preview does not reproduce UIKit's glass treatment.

## Choose icon names

`Icon` and `Tab(icon:)` use SF Symbol names in Kente source. iOS asks the system for that symbol. Android and the web preview use the closest glyph from Kente's bundled Material icon mapping.

| Source name | Android/web glyph |
| --- | --- |
| `house` | Home |
| `person` | Person |
| `arrow.left.arrow.right` | Horizontal swap arrows |
| `creditcard` | Credit card |
| `gearshape` | Settings |
| `magnifyingglass` | Search |
| `bell` | Notification outline |
| `chart.bar` | Bar chart |
| `doc` | Document |
| `checkmark.circle` | Check circle |

The mapping is a supported subset, not the full SF Symbols catalogue. Some outline and filled names share a Material glyph. An unmapped name draws no icon on Android or web, even if iOS knows that name. Keep a text label and check every target you support.

For the complete mapping, read [the generator's MAP table](%GITHUB%/blob/main/tools/icons/gen.py). Contributors add a mapping there and regenerate both platform tables; editing a generated table alone will be overwritten. The bundled Material paths and their licence are recorded in the [Android notice](%GITHUB%/blob/main/hosts/android/kente/NOTICE). Rendering these glyphs does not require a remote icon font.

## Drive and test tabs

The driver taps a visible tab label, such as `kente drive tap "Cards"`. Test blocks likewise use `tap("Cards")`. After a switch, views in inactive tabs are excluded from control matching, so a hidden button with the same title does not steal the action.

The [Bank example](/examples#ridge-bank) exercises tab switching, card controls and shared app state. Its native chart needs a release build with the included SwiftUI or Compose implementation; the standard preview uses a placeholder for that custom component.
