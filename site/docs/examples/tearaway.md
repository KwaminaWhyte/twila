---
title: "Example: Tearaway, a calendar you decorate"
description: A tear-off calendar in Twila. Pull a page off, move, size and turn stickers on it, cut new ones from what the camera sees, draw with a finger, and see the day's plans and weather, with two home screen widgets and 8 tests.
---

# Tearaway

A tear-off calendar whose pages are yours. Pull today's page up and it tears off. Decorate one with stickers, tape, words and a pen. Make stickers from what the camera sees. Your plans sit under the page, with the phone's own beside them if you like, and today's page goes on the home screen.

<div class="example-shots">
<figure class="example-shot"><img src="/examples/tearaway-day.webp" alt="Today, a paper page pinned to a pad: Saturday, a large 12, December 2026, sunrise 06:01 and sunset 17:49, with a cat sticker, pink tape, a red line and the words market day. Under it are the plans, and a bar with Month, Week and Day." width="390" height="848" loading="lazy"><figcaption>Day, on the iOS simulator. Pull the page to tear it off.</figcaption></figure>
<figure class="example-shot"><img src="/examples/tearaway-decorate.webp" alt="The editor: Close, the date, then Undo, Redo and Save; the decorated page; Words, Stickers, Tape and Draw; and a grid of stickers that starts with a dashed box to make one." width="390" height="848" loading="lazy"><figcaption>The editor. The dashed box makes a sticker from the camera.</figcaption></figure>
<figure class="example-shot"><img src="/examples/tearaway-month.webp" alt="December 2026 as a grid of small pages, each with its drawing, a red dot under days with plans, and the decorated page on the 12th." width="390" height="848" loading="lazy"><figcaption>Month. The 12th shows the decorated page itself.</figcaption></figure>
</div>

**Level:** complete app. **Files:** [`examples/tearaway/`](%GITHUB%/tree/main/examples/tearaway)

There's no `extern` in it and no server of its own. It was written to find what Twila couldn't do yet, so it uses features newer than 0.1.0-alpha.3: build `twila` from the repository to run it.

## What you'll learn

- A page that follows the finger and tears off by distance or speed, with `on drag`, `on dragEnd` and `animate`.
- A sticker that drags, sizes and turns at once, with `on pinch` and `on rotate`.
- Drawing with a finger, kept as a list of points and shown with `Path`.
- Undo and redo as lists of what the page was.
- A camera inside your own screen (`CameraView`), and pictures cut from it (`Picture.crop`, `Picture.cutout`).
- A view drawn once into a picture (`Picture.of`), then shown small in a month and in a widget.
- `List(at:)` to open at today, and `Calendar.events` to read the phone's plans.

## Run it

```sh
twila check examples/tearaway
twila test examples/tearaway
twila dev --ios --simulator examples/tearaway
```

```text
examples/tearaway/app/app.test.twl
  app.test.twl
    ✓ a second search goes out while the first is on its way (2 ms)
    ✓ a page tears off, and comes back (34 ms)
    ✓ a sticker goes on the page, turns, and is kept (63 ms)
    ✓ leaving a changed page asks first (60 ms)
    ✓ the phone's own plans show under the page (32 ms)
    ✓ a plan is added, changed, removed and brought back (50 ms)
  dates.twl
    ✓ days count by the calendar, and back (0 ms)
    ✓ the sun rises at about the right time (0 ms)
✓ 8 passed
```

Use `--android` for an Android phone or emulator. The iOS simulator has no camera, so make a sticker from a photo there. The weather comes from [Open-Meteo](https://open-meteo.com), which needs no key.

## Walk through the code

### What's on a page

<<< @/snippets/examples/tearaway/layer.twl

A sticker, tape, words and a pen line are all a `Layer`. Places and sizes are shares of the page rather than points, so the same page draws right on any phone, and as small as a stamp.

<<< @/snippets/examples/tearaway/page.twl

A decorated page is a [stored entity](/docs/entities). A day is a number, not a moment, so a page stays on its day when the clocks change or the person travels.

### Tear a page off

<<< @/snippets/examples/tearaway/drag.twl

`on drag` moves the page with the finger and tilts it a little. When the finger lifts, how far and how fast decide: up or left tears, right or down brings yesterday back, and anything less springs home. `velocity` is what lets a short flick count.

<<< @/snippets/examples/tearaway/tear.twl

The page flies off inside `animate`, then the day changes and the page goes back to its place with no animation. Tomorrow's page was already under it, so nothing jumps. See [Animation](/docs/animation#gestures).

### Move, size and turn at once

<<< @/snippets/examples/tearaway/touch.twl

One component hears all three gestures together. Each counts from when the fingers went down, so `LiveLayer` adds it to where the sticker was. When the fingers lift, `done` keeps the result:

<<< @/snippets/examples/tearaway/done.twl

A sticker dropped off the page is thrown away. See [Draw, turn and size](/docs/animation#draw-turn-and-size).

### Draw, and lay tape

<<< @/snippets/examples/tearaway/pen.twl

Each `d.location` is where the finger is. The first one adds where the drag began. While it's drawn, the line is a `Path`; once the finger lifts, it becomes a layer, its points as shares of the page.

<<< @/snippets/examples/tearaway/tape.twl

Tape runs from where the finger went down to where it is. `Point.distance` gives its length and `Point.angle` its turn, in the degrees `rotation:` takes.

### Undo

<<< @/snippets/examples/tearaway/undo.twl

Before each change, `mark` keeps the page as it was. Undo puts the last one back and moves this one to `redone`. Lists in Twila are values, so keeping one is enough: later changes don't touch it.

### Make a sticker

<<< @/snippets/examples/tearaway/sticker.twl

The finder screen shows a `CameraView`; its shutter calls `Camera.capture()`, which gives the photo as the screen showed it. `trim` crops it to the square between the corners.

<<< @/snippets/examples/tearaway/cut.twl

`Picture.cutout` takes the background away and adds a white edge. It's `none` when nothing stood out, and the screen says so and offers to keep the whole photo. An iPhone finds its subject against any background; Android needs a plain one. See [Pictures your app makes](/docs/device-apis#pictures-your-app-makes).

### Draw a page once

<<< @/snippets/examples/tearaway/redraw.twl

A month shows about thirty pages. Drawing every layer of each, again on every scroll, would be slow, and a widget can't draw them at all. So a page is drawn into a picture when it's saved, and everything else shows the picture. The old file goes with `files.delete`.

<<< @/snippets/examples/tearaway/widget.twl

### Open at this month

<<< @/snippets/examples/tearaway/month.twl

`at: $first` opens the list at the row for this month, a year down. As the person scrolls, `first` is the month showing, so the title above follows. See [Open at an item](/docs/lists#open-at-an-item-or-go-to-one).

### The phone's own plans

<<< @/snippets/examples/tearaway/phone.twl

`Calendar.events` reads a stretch of the phone's calendars in one go. An event over several days goes under each of them. It runs only once the person switches it on in Settings, so the phone asks when they can see why:

<<< @/snippets/examples/tearaway/permissions.toml

See [Read the calendar](/docs/purchases#read-the-calendar).

### The tests

<<< @/snippets/examples/tearaway/test-tear.twl

`drag` runs `on drag`, then `on dragEnd`, and `wait` lets the page finish flying.

<<< @/snippets/examples/tearaway/test-sticker.twl

<<< @/snippets/examples/tearaway/test-phone.twl

`addEvent` puts an event in the calendar the test stands in for. See [Tests](/docs/tests).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `on drag`, `on dragEnd`, `animate` | The page that tears | [Animation](/docs/animation#gestures) |
| `on pinch`, `on rotate` and their ends | Stickers, tape and words | [Animation](/docs/animation#draw-turn-and-size) |
| `Path` | The pen, and the camera's corners | [Views](/docs/views#draw-a-line) |
| `CameraView`, `Camera.capture` | The sticker and tape makers | [Device APIs](/docs/device-apis#a-camera-in-your-own-screen) |
| `Picture.of`, `crop`, `cutout` | Stickers, tape, pages as pictures | [Device APIs](/docs/device-apis#pictures-your-app-makes) |
| `List(at:)`, `bleed:` | Week and Month | [Lists](/docs/lists#open-at-an-item-or-go-to-one) |
| `addingDays`, `addingMonths`, `week` | Every date on it | [Time and money](/docs/time-money#dates) |
| `Calendar.events`, `Location.name` | The phone's plans, the town's name | [Calendar](/docs/purchases#read-the-calendar), [Location](/docs/location-media#where-the-phone-is) |
| `confirm`, `confirmLeave:` | Leaving a changed page | [Views](/docs/views#ask-yes-or-no) |
| `widget`, `Widgets.update(at:)` | Today's page and the next plans | [Widgets](/docs/widgets) |
| Fonts in the theme | Four kinds of lettering | [Theming](/docs/theming) |

## Things to try

1. **A heavier page.** In `TearPage`, change `t.y < -80` to `t.y < -240` and run the tests. The first page test fails: a pull of 200 points no longer tears.
2. **Keep what's dropped.** Delete the `if` in `done` that calls `bin()`, so a sticker dropped off the page stays. `Undo` still brings it back.
3. **Another pen.** Add `0.05` to the thicknesses in `PenTray`, and "Marker" to their labels.

## Full source

The pictures and fonts are in [`assets/`](%GITHUB%/tree/main/examples/tearaway/assets).

::: details twila.toml
<<< @/snippets/examples/full/tearaway/twila.toml
:::

::: details app/app.twl
<<< @/snippets/examples/full/tearaway/app/app.twl
:::

::: details app/model.twl
<<< @/snippets/examples/full/tearaway/app/model.twl
:::

::: details app/dates.twl
<<< @/snippets/examples/full/tearaway/app/dates.twl
:::

::: details app/style.twl
<<< @/snippets/examples/full/tearaway/app/style.twl
:::

::: details app/weather.twl
<<< @/snippets/examples/full/tearaway/app/weather.twl
:::

::: details app/widgets.twl
<<< @/snippets/examples/full/tearaway/app/widgets.twl
:::

::: details app/components/page.twl
<<< @/snippets/examples/full/tearaway/app/components/page.twl
:::

::: details app/components/controls.twl
<<< @/snippets/examples/full/tearaway/app/components/controls.twl
:::

::: details app/screens/main.twl
<<< @/snippets/examples/full/tearaway/app/screens/main.twl
:::

::: details app/screens/decorate.twl
<<< @/snippets/examples/full/tearaway/app/screens/decorate.twl
:::

::: details app/screens/makers.twl
<<< @/snippets/examples/full/tearaway/app/screens/makers.twl
:::

::: details app/screens/customize.twl
<<< @/snippets/examples/full/tearaway/app/screens/customize.twl
:::

::: details app/screens/plan.twl
<<< @/snippets/examples/full/tearaway/app/screens/plan.twl
:::

::: details app/screens/settings.twl
<<< @/snippets/examples/full/tearaway/app/screens/settings.twl
:::

::: details app/app.test.twl
<<< @/snippets/examples/full/tearaway/app/app.test.twl
:::

::: details mocks/towns.json
<<< @/snippets/examples/full/tearaway/mocks/towns.json
:::
