---
title: "Built-in views"
description: "Arguments and uses of built-in layout, content and input views."
lastUpdated: 1796428800000
prev: {"text": "Views and layout", "link": "/docs/views"}
next: {"text": "Platform interactions", "link": "/docs/platform-interactions"}
---

# Built-in views

Built-in views provide layout, content, input and screen structure. Their arguments are checked by the compiler, including binding types. Native hosts map them to platform controls; the browser preview provides a development representation.

## Display content

| View | Main input | Typical use |
| --- | --- | --- |
| `Text` | Text value | Labels, messages and formatted data |
| `Image` | Source string | Image content |
| `Icon` | Icon name and optional size | A compact visual cue |
| `Spinner` | Optional label | Work whose completion time is unknown |
| `Progress` | Numeric value | Progress that can be measured |
| `Banner` | Message and kind | Inline feedback, optionally with action buttons |
| `Divider` | Layout and style arguments | Separate related sections |

Use a spinner for the checkout's waiting state and a banner for its recoverable failure. Keep a textual explanation alongside visual feedback so the user knows what is happening.

## Icons across platforms

`Icon` takes an SF Symbol name and optional size, with common arguments such as `color`. Android and the browser preview render a mapped Material glyph from a bundled path table. Only the mapped subset is supported there; an unknown name draws nothing. Tab icons use the same names and mapping.

See the [icon reference](/docs/tabs-icons#choose-icon-names) for examples and the full table's source.

## Accept input

| View | State connection | Notes |
| --- | --- | --- |
| `Button` | Trailing action block | `enabled` controls availability; `style` selects presentation |
| `TextField` | `text: Binding<String>` | Single-line text and a placeholder |
| `TextArea` | `text: Binding<String>` | Multi-line editing |
| `Toggle` | `on: Binding<Bool>` | Labelled on/off setting |
| `Checkbox` | `checked: Binding<Bool>` | Completion or selection |
| `Slider` | `value: Binding<Float>` | Numeric choice within a range |
| `Picker` | `selection: Binding<T>`, `options: List<T>` | Select one of a typed set of values |
| `DatePicker` | `date: Binding<Date>` | Edit a date |

Write `$stateName` to supply a [binding](/docs/bindings). Passing a plain string or boolean supplies only a value and cannot give an editing control a place to write changes.

## Platform behavior arguments

| View | Options | Effect |
| --- | --- | --- |
| `Screen` | `search: Binding<String>` | A native search field; the app decides how to filter |
| `List` | `refresh`, `swipeActions`, `swipeToDelete` | Async refresh and per-row actions |
| `Picker` | `style: .menu` or `.segmented` | A menu or a row of segments |
| `Scroll` | `axis: .vertical` or `.horizontal`, `paging` | Direction and page settling |
| `TextField` | `keyboard`, `secure` | Keyboard choice and hidden text presentation |

These options also work in the web preview. Read [Platform interactions](/docs/platform-interactions) for complete examples, binding behavior and platform differences. A keyboard choice leaves the bound text as a string, and a search field does not filter data automatically.

## Structure an app

`Screen` supplies a native navigation bar using `title` and an optional `subtitle`. `Tabs` groups top-level destinations in a native tab bar. Each `Tab` supplies a title, optional icon and content; see [Tabs and icons](/docs/tabs-icons). `Sheet` and `Alert` use `isPresented: Binding<Bool>` to control whether they are shown. `Alert` also takes a title and message. `Menu` groups actions under a label.

A screen declaration and the `Screen(...)` view have different roles: the declaration owns navigation state and parameters; the view draws the page's native structure. See [navigation](/docs/navigation).

For repeated data use [`List`](/docs/lists), which uses `RecyclerView` on Android and `UICollectionView` on iOS. For ordinary composition, see the [layout containers](/docs/views#choose-a-container). `Canvas` embeds a [game](/docs/games) using the native GPU renderer.
