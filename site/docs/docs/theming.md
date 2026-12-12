---
title: "Theming and dark mode"
description: "Colors, text styles and spacing in one theme; your own fonts, gradients, material, markdown text and text size."
lastUpdated: 1796601600000
prev: {"text":"Links","link":"/docs/links"}
next: {"text":"Animation","link":"/docs/animation"}
---

# Theming and dark mode

A `theme` block names your app's colors, text styles and spacing once, so views refer to them by name and a change happens in one place. This whole app comes from the runtime's theme test:

<<< @/snippets/themed-app.twl

`brand` has a light color and a dark color, separated by `/`. `primary` has one color for both. `title` is 30 points, semibold and italic. `gutter` is a spacing value. Views pick them with a leading dot: `padding: .gutter`, `style: .title`, `color: .brand`.

## Token kinds

| Kind | Written as | Used for |
| --- | --- | --- |
| `color` | `#RRGGBB`, or `light / dark` | `color:`, `background:`, `border:` |
| `text` | A size, then optionally `regular`, `medium`, `semibold` or `bold`, `italic`, and a [font of your own](#your-own-fonts) | `style:` on text |
| `radius` | A number | `radius:` |
| `space` | A number | `padding:`, `gap:`, and anywhere a number goes: `.gutter * 2` |

A `text` token's size, weight and `italic` show on iOS, Android and the web preview alike.

## Restyle the built-in controls

Colors with these names also restyle Twila's built-in controls: `primary`, `onPrimary`, `danger`, `success`, `warning`, `muted`, `text`, `background`, `surface` and `line`. Set `primary` and every primary button follows; set `onPrimary` and the words on those buttons follow too.

`.onPrimary` (the color of words on a primary button), `.surface`, `.background`, `.line` and `.text` work on iOS, Android and the web preview even when your theme doesn't set them, so `Text("Paid", color: .onPrimary)` on a `.primary` card reads well out of the box.

A token can use a keyword's name, so Ridge Bank writes `color background = #F6F5F1 / #0E1420` and uses `.background` as usual. Any other name, such as `brand`, is yours to use where you choose.

A token you don't set falls back to the platform's default. Start with the few you need.

## Your own fonts

A `text` token can use a font file that ships with your app. Put the file in the `assets` folder of your app's [project folder](/docs/glossary#project-folder), then name it after the size, without the `.ttf` or `.otf`:

<<< @/snippets/standalone/fonts/fonts.twl

This app is a lone file, so its project folder is the file's folder:

```text
wallet/
  fonts.twl
  assets/
    Fraunces.ttf
    FrauncesBold.ttf
```

- `text brand = 30 Fraunces` draws in `assets/Fraunces.ttf`, or `assets/Fraunces.otf` if that's what you have. The name matches the file name exactly, capitals included.
- A weight and `italic` still work: `text quote = 18 italic Fraunces`. A font file holds one face, so when you ask for `bold` or `italic` and the file isn't, the phone makes it bold or slanted for you.
- For a real bold face, add its own file and name that, like `FrauncesBold` above. It usually looks better than a made-up bold.
- In a project `twila new` made, `assets/` sits beside `app/`, not in it.
- Fonts work on iOS, Android and the web preview, in release builds and in `twila dev` alike: a phone's dev session is told which files `assets/` holds, so it finds the font as `twila check` does, whichever file the theme is in. Layout measures text in your font, so rows fit it.

Misspell a font or a weight and `twila check` tells you, with a fix: see [E0132](/docs/e0132). Only use font files you have the right to ship with your app.

## Gradients and material

A card that fades from one color to another, with a frosted chip for the balance and a line of formatted text under it:

<<< @/snippets/standalone/colors/colors.twl

- `background: gradient(.primary, to: .gold)` runs from the first color to the second. It runs downward unless you say otherwise: `toward: .trailing` runs it across, and any [`Place`](/docs/built-in-views#enums-the-views-take) works, like `.topTrailing`. Theme colors work in it, light and dark values included, and so do plain `#RRGGBB` colors.
- `background: .material` lets what's behind show through, blurred, like the glass on a phone's own menus. iOS and the web preview blur; Android can't blur what's behind a view, so it shows a see-through surface instead.
- `aspectRatio: 16 / 9` keeps the card the shape of a bank card as the screen gets wider.

## Markdown text

`Text(value, markdown: true)` reads a few marks in the text:

| Write | Shows |
| --- | --- |
| `**GHS 20**` | **GHS 20**, bold |
| `*Ama*` | *Ama*, italic |
| `~~lunch~~` | ~~lunch~~, struck through |
| `` `airtime` `` | `airtime`, as code |
| `[Details](https://twila.dev)` | A link called Details |

Tapping the text opens its first link. Tests see the words as shown, without the marks: `waitFor(text: "Pay GHS 20 to Ama")` finds the line above, and so does `sees`. Without `markdown: true`, the marks show as typed.

## Text size

Text follows the phone's text size setting on iOS and Android. Change it in Settings while the app runs and the text grows or shrinks at once, and layout makes room for it: rows get taller and lines wrap. There's nothing to turn on. Give long labels room to wrap, and try your screens at the largest size.

## Light and dark

Light or dark follows the device, and switches while the app runs without losing state. In the web preview it follows the browser, and the **Dark** button above the phone frame flips it. A color that reads well in light mode often needs its own dark value. Check text against its background in both, including muted labels and disabled controls, on the phones themselves.

### Let people pick

An app people open every day is worth letting them make their own. `Appearance` changes the theme while the app runs (ADR-060):

```twl
component Looks {
  view {
    Row(gap: 8) {
      Button("Terracotta") { Appearance.setColor(.primary, light: Color.rgb(180, green: 60, blue: 30), dark: Color.rgb(240, green: 140, blue: 110)) }
      Button("Dark") { Appearance.setMode(.dark) }
      Button("As the phone is") { Appearance.setMode(.system) }
      Button("Start over") { Appearance.reset() }
    }
  }
}
```

- `setColor` takes any of the theme's color names. Everything in that color follows: your views, tabs, switches and the cursor in a field.
- `dark:` is the same as `light:` unless you say. Check both against their backgrounds.
- The choice is kept on the phone and is there from the first frame of the next launch.
- `Appearance.mode()` and `Appearance.isDark()` say what shows now, for your settings screen.
- Text sizes, spaces and corners stay as the theme has them, and widgets keep the colors they were built with.

### A picture for dark mode

A logo drawn for a light background can vanish on a dark one. Put its dark twin beside it, with `~dark` before the extension:

```text
assets/
  logo.png
  logo~dark.png
```

`Image("logo.png")` doesn't change: in dark mode it shows `logo~dark.png`, and it switches the moment the phone does. Without a twin, the file itself shows in both. The runtime picks the name, so iOS, Android and the web preview all do this. With the preview in dark mode, `twila drive tree` shows which file it sent:

```text
App #5
  Home #6 depth=1
    Screen #7 title="Brand"
      Image #8 description="Logo" height=40 source="logo~dark.png" width=120
```

Only `Image` follows; `Video`, `Lottie` and a game's pictures take the name as written, and pictures from the web have no twin. Release builds and updates carry the twin like any other asset. See [ADR-047](%GITHUB%/blob/main/docs/08-decisions.md).

The theme styles the app you build. Every file of a multi-file app sees the app's theme.

**Next:** animate changes with [Animation](/docs/animation).
