---
title: "Theming and dark mode"
description: "Platform screens with built-in theming."
lastUpdated: 1796428800000
prev: {"text": "Tabs and icons", "link": "/docs/tabs-icons"}
next: {"text": "Reactivity", "link": "/docs/reactivity"}
---

# Theming and dark mode

A `theme` block defines named colors, typography and spacing. Views use those tokens so a shared visual choice can change in one place. Native controls retain their platform behavior.

## Define and use tokens

This complete program comes from the runtime's theme test:

<<< @/snippets/themed-app.kn

`brand` has a light color followed by a dark color, separated by `/`. `primary` supplies a single color for both appearances. The `title` text style combines size, weight and italic, while `gutter` names a spacing value.

`padding: .gutter`, `style: .title` and `color: .brand` select tokens in their expected contexts. `Button` uses `.primary` as its semantic style.

## Pick the token kind

| Kind | Definition | Used for |
| --- | --- | --- |
| `color` | One color or a light/dark pair | Text, backgrounds and semantic control colors |
| `text` | Size, optional weight and optional `italic` | Text styles such as a title or body |
| `radius` | A numeric size | Rounded corners |
| `space` | A numeric size | Padding, gaps and other numeric positions |

Text weights are `regular`, `medium`, `semibold` and `bold`. A radius or space token works where a number is expected, including arithmetic such as `.gutter * 2`.

## Use semantic names

Colors named `primary`, `danger`, `success`, `warning`, `muted`, `text`, `background`, `surface` and `line` also restyle the corresponding built-in controls. A custom color such as `brand` is available when explicitly selected.

Unset tokens fall back to platform defaults. Start with the semantic tokens needed by the app, then add specific tokens when several views need the same choice.

## Name a semantic token

A theme token may use a keyword's name. Ridge Bank defines `color background = #F6F5F1 / #0E1420` and uses the normal `.background` token form. This also applies to names such as `text` and `surface`; a semantic name does not require a separate alias.

Use the same token consistently, then verify its light and dark pair with the native controls that sit over it.

## Test both appearances

Light and dark appearance follow the device and can switch while the app runs without discarding its state. Check foreground and background colors together, including muted labels and disabled controls. A good light-mode color may need a separate dark-mode value.

The theme controls the Kente app, not the documentation website. Use native Android and iOS previews to assess platform controls alongside your shared colors and text styles.
