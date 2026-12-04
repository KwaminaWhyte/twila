---
title: "Built-in views"
description: "Arguments and uses of built-in layout, content and input views."
lastUpdated: 1796342400000
prev: {"text": "Views and layout", "link": "/docs/views"}
next: {"text": "Bindings", "link": "/docs/bindings"}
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

## Structure an app

`Screen` supplies a native navigation bar using `title` and an optional `subtitle`. `Tabs` groups top-level destinations in a native tab bar. `Sheet` and `Alert` use `isPresented: Binding<Bool>` to control whether they are shown. `Alert` also takes a title and message. `Menu` groups actions under a label.

A screen declaration and the `Screen(...)` view have different roles: the declaration owns navigation state and parameters; the view draws the page's native structure. See [navigation](/docs/navigation).

For repeated data use [`List`](/docs/lists), which uses `RecyclerView` on Android and `UICollectionView` on iOS. For ordinary composition, see the [layout containers](/docs/views#choose-a-container). `Canvas` belongs to the developing [games](/docs/games) pipeline.
