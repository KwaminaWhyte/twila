---
title: "Views and layout"
description: "Build a screen from rows, columns and native controls, size and place each view, show badges, links, toasts and maps, and fit tablets and turned phones."
lastUpdated: 1796688000000
prev: {"text":"Packages","link":"/docs/packages"}
next: {"text":"State and stored state","link":"/docs/state"}
---

# Views and layout

A [view](/docs/glossary#view) describes what is on screen for the current state; you build a screen by nesting views inside each other.

<<< @/snippets/standalone/layout.twl

A `Screen` holds a column. The first row puts an icon beside a name and a city, and pushes the Edit button to the end with a `Spacer`. Below a divider, a two-column grid shows numbers.

## Arrange views

| Container | Arranges its children |
| --- | --- |
| `Column` | Top to bottom |
| `Row` | Side by side |
| `Stack` | On top of each other in one spot, later ones in front |
| `Grid(columns: 2)` | In a grid, filling each row in turn. For many items, use [`List(columns:)`](/docs/lists#grids) |
| `Scroll` | In a column that scrolls; `Scroll(.horizontal)` scrolls sideways |
| `List` | As native, recycled rows for long data; see [Lists](/docs/lists) |
| `Screen` | Under a native title bar; see [Navigation](/docs/navigation) |

`Spacer()` takes up the free space in a row or column. `Divider()` draws a thin line.

## Arguments every view takes

| Argument | Does |
| --- | --- |
| `gap` | Space between children |
| `padding` | Space inside the edges |
| `align` | Line children up across the main direction: `.start`, `.center`, `.end` or `.stretch` |
| `justify` | Spread children along the main direction: `.start`, `.center`, `.end` or `.spaceBetween` |
| `width`, `height` | A fixed size, in points |
| `minWidth`, `maxWidth`, `minHeight`, `maxHeight` | At least or at most that size; see [Size and place a view](#size-and-place-a-view) |
| `aspectRatio` | Width over height, such as `16 / 9` |
| `place` | Where it sits in its parent, such as `.topTrailing` |
| `grow` | Take a share of the free space: `TextField(..., grow: 1)` fills the rest of a row |
| `color`, `background`, `border` | Colors, usually [theme tokens](/docs/theming) such as `.primary`; `background:` also takes a [gradient or `.material`](/docs/theming#gradients-and-material) |
| `dashed` | `true` draws the `border:` in dashes: a place to add something |
| `radius`, `shadow` | Rounded corners and a shadow, as how far it stands off what's behind, in points. An `Image` with no `background:` casts its own shape |
| `bleed` | Runs on under the status bar and home indicator; see [To the screen's edge](#to-the-screen-s-edge) |
| `style` | A text style from the theme, such as `.title` or `.muted` |
| `transition` | How it comes and goes when an `if` or `for` shows or hides it; see [Animation](/docs/animation) |
| `opacity`, `scale`, `rotation`, `offset` | Fade, resize, turn or shift it after layout, without moving its neighbours; see [Move a view after layout](/docs/animation#move-a-view-after-layout) |
| `menu` | The platform's press-and-hold menu of buttons; see [Context menus](/docs/platform-interactions#context-menus) |

The [built-in views reference](/docs/built-in-views) lists each view's own arguments.

## Size and place a view

A card with a count in its corner, tags that wrap, and a banner that keeps its shape:

<<< @/snippets/standalone/placing.twl

- A `Stack` puts its children on top of each other, later ones in front. `place: .topTrailing` pins the count to the card's top right corner, like a badge.
- `Row(wrap: true)` moves the tags that don't fit onto the next line.
- `Text(..., lines: 2)` shows at most two lines and ends the second with "…".
- `maxWidth: 480` keeps the column readable on a tablet; `minHeight:`, `maxHeight:` and `minWidth:` work the same way.
- `aspectRatio: 16 / 9` keeps the banner's shape as its width changes. Where a `Float` is wanted, a sum of plain numbers like `16 / 9` is worked out as a `Float`, so it's 1.78, not 1.
- In a `Column`, only the side part of `place:` counts: `place: .trailing` moves the button to the column's trailing edge. In a `Row`, only the top or bottom part counts.

`place:` takes a `Place`: `.topLeading`, `.top`, `.topTrailing`, `.leading`, `.center`, `.trailing`, `.bottomLeading`, `.bottom` or `.bottomTrailing`.

### To the screen's edge

An app's views keep clear of the status bar and home indicator. `bleed: true` runs a `List`, `Scroll`, `Image`, `CameraView`, `Map` or `Video` that reaches the edge on under them. What scrolls in it still starts and ends clear of them, and nothing else on the screen moves. Over a dark picture or the camera, the status bar's icons go light.

## Badges and links

`Badge` is a small pill for a count or a word. `Link` is text that opens a web page, an email or a phone call.

<<< @/snippets/standalone/badges.twl

- `Badge("3")` uses the theme's `primary` color. `background:` and `color:` change it.
- In a `Column`, a badge is only as wide as its words. In a `Stack` over an icon, `place: .topTrailing` puts it on the corner.
- `Link(..., to:)` takes a web address, a `mailto:` link or a `tel:` link. A tap opens it in the phone's own app: the browser, mail or the dialer. The web preview only follows `http`, `https`, `mailto` and `tel` links. From a handler, `Link.open(url)` does the same; see [Permissions and hand-offs](/docs/permissions#hand-off-to-the-phone).

In the Bank example, each card face shows its status as a badge:

<<< @/snippets/bank-card-badge.twl

The Profile tab's help rows call the bank with `Phone.call` and open WhatsApp with `Link.open`, from their handlers, and a `Link` goes to the fees page:

<<< @/snippets/bank-help-links.twl

## Toasts

`toast("Saved")` shows a short message near the bottom of the screen. Call it from any handler:

<<< @/snippets/standalone/toasts.twl

- It sits above a tab bar, and goes away by itself after 2 seconds, plus a little more for each word (6 seconds at most).
- A newer toast replaces the one showing.
- Screen readers read it out.
- Use it for news that needs no answer: "Saved", "Copied", "3 new payments". For something the person must act on, use a `Banner`.

In the Bank example, pulling Activity to refresh says how many payments came in:

<<< @/snippets/bank-refresh-toast.twl

## Ask yes or no

`await confirm(...)` asks in the phone's own dialog and gives the answer, `true` for `yes`:

```twl
if await confirm("Delete this plan?", yes: "Delete", destructive: true) {
  plans.removeWhere { it == plan }
}
```

`no:` is "Cancel" unless you say. `destructive: true` draws `yes` in the platform's warning color. In a test, `tap("Delete")` answers it. To ask before the person leaves a half-filled screen, use [`confirmLeave:`](/docs/navigation#ask-before-leaving).

## Loading states

`Skeleton(lines: 3)` stands where text will be while it loads. Show it behind an `if` until the data comes in:

<<< @/snippets/standalone/loading.twl

- Each line is grey and pulses. With several lines, the last one is shorter.
- When the phone asks for less motion, the lines stay still.
- Screen readers say "Loading".
- It works on iOS, Android and the web preview.
- Use a `Spinner` for work with no text to stand in for, such as a payment going through.

In the Bank example, the Forex screen shows two Skeletons while today's rates come in:

<<< @/snippets/bank-forex-skeleton.twl

[HTTP and JSON](/docs/http-json#show-a-loading-state) shows how it loads them.

## Images

`Image` shows a picture from a web address or an asset's name. An asset is a file in the app's `assets` folder.

<<< @/snippets/standalone/images.twl

- Once loaded, the picture is kept on the phone. Next time it shows at once, even offline.
- It's decoded at the size it shows, so a big photo in a small frame stays light.
- While it loads, its frame pulses softly. When the phone asks for less motion, it stays still.
- If it can't load, a picture glyph shows instead. When it does load, it fades in.
- Its frame shows the theme's `surface` color only while the picture loads, or when it can't load. Once the picture is in, only the picture shows, so a logo's see-through parts show what's behind it. A `background:` you give it stays. This is the same on iOS, Android and the web preview.
- `description:` is what a screen reader says, and what a test finds it by: `profile.waitFor(text: "Ama's photo")`. Leave it out for decoration.
- `fit:` takes the same `Fit` as a game's canvas. `.cover` (the default) fills the frame and crops. `.contain` shows the whole picture. `.fill` stretches it to the frame.
- Size it with `width:` and `height:`. `radius:` rounds the corners; half the size makes a circle.
- In dark mode an asset's dark twin shows instead, when there is one: `assets/logo~dark.png` for `Image("logo.png")`. See [A picture for dark mode](/docs/theming#a-picture-for-dark-mode).
- It works the same on iOS, Android and the web preview.

## Draw a line

`Path(points)` draws a line through a `List<Point>`, as a pen would: what a person drew, a signature, a route.

```twl
Path([(4, 12), (20, 4), (36, 14), (52, 6)], thickness: 4, color: .primary)
```

- Points are from the view's top left. It's as big as its points reach, unless you size it. One point is a dot.
- The line is smooth; `smooth: false` keeps the corners.
- `closed: true` joins the end to the start, and `fill:` colors the inside.

To draw with a finger, see [Draw, turn and size](/docs/animation#draw-turn-and-size).

## Video

`Video` plays a video from a web address or the app's assets, with the phone's own player and controls:

<<< @/snippets/standalone/video.twl

- It's 16:9 unless you give it a `height:`.
- `autoplay: true` starts it muted. A tap turns the sound on.
- `loops: true` plays it again from the start when it ends.
- It pauses when it leaves the screen.
- It works on iOS, Android and the web preview.

## Web pages

`WebView` shows a web page inside the screen. Use it for help, terms or a receipt:

<<< @/snippets/standalone/webview.twl

- It takes the space left in the screen, like a `List`, unless you give it a `height:` or an `aspectRatio:`. Then it keeps that size on iOS, Android and the web preview, and views after it get the rest. A video embed above a story that scrolls:

```twl
Screen(title: "Video") {
  WebView("https://www.youtube.com/embed/abc123", headers: ["Referer": "https://news.example.com"], aspectRatio: 1.78)
  Scroll {
    Text("Court rules on the election petition")
    Text("The judges gave their reasons on Monday.")
  }
}
```

- Links stay inside it. `tel:` and `mailto:` links open the phone and mail apps.
- Only `http` and `https` addresses load.
- It works on iOS, Android and the web preview.
- In the web preview it's an iframe. Some sites refuse to be shown in a frame in a browser, so they stay blank there but work on a phone.
- `headers:` go with each page it opens on the site of `url` (the same scheme, host and port), on iOS and Android. A YouTube embed refuses to play without a `Referer` (YouTube's error 153), so the [News example](/examples/news#a-video-in-the-app) sends the newsroom's:

<<< @/snippets/examples/news/watch.twl

Links followed inside it on the same site carry `headers:` too; a link to another site doesn't, so a token can't leak out. They go with pages, not with a page's own pictures and scripts, and not with a form it posts. On Android, a page that moves itself on by script, with no tap, goes without them: Android doesn't ask the app about it. The web preview's iframe can't set headers, so it ignores them and sends the preview's own address as the referrer, which YouTube takes.

## Maps

`Map` shows the phone's own map around a `Location`, with a `Pin` at each place you list:

<<< @/snippets/standalone/map.twl

- `Location(latitude:, longitude:)` is a place in degrees; north and east are positive.
- `center:` is a binding. It follows the person as they pan, and setting it moves the map there.
- `zoom:` is how close: 3 a continent, 10 a city, 14 (the default) a neighbourhood, 18 a street.
- `Pin(title, location:, subtitle:, color:)` marks a place, in the theme's `primary` color unless you say. Tapping a pin shows its title and runs `pick:` with it.
- `route: places` draws a line through a `List<Location>`, in order, under the pins. The lines are straight: it isn't directions.
- It takes the space left, like a `List`, unless you give it a `height:`.
- A pin's title is what a screen reader says and what a test finds: `sees("Osu shop")`, and `tap("Osu shop")` taps the pin. `spoken()` reads "Map", then each pin.
- iOS draws Apple's maps with MapKit. Android draws MapLibre with OpenFreeMap's tiles, which need no account or key. Both go dark with the app.
- The web preview draws MapLibre from a CDN. Offline, it shows the pins as a list that still answers taps.
- To use another MapLibre style, such as a paid provider or your own tiles, set [`[maps] style`](/docs/app-configuration#maps) in `twila.toml`.

Ridge Bank's [Branches screen](%GITHUB%/blob/main/examples/bank/app/screens/branches.twl) puts four Accra branches on a map and shows the hours of the one you tap. Once the person allows location, it also finds the nearest branch and follows them as they walk; see [Where the phone is](/docs/location-media#where-the-phone-is).

## Steppers and sliders

A `Stepper` shows a label with − and + buttons that change a whole number. A `Slider` picks any number in a range.

<<< @/snippets/standalone/controls.twl

- `Stepper` binds an `Int`. Each tap adds or takes away `step:` (1 unless you give one) and stays inside `range:` (0..100 unless you give one).
- At either end of the range, that button dims.
- On iOS it's the native stepper. On Android and in the web preview it's two buttons.
- `Slider` binds a `Float` and slides across its `range:`, 0 to 1 unless you give one. This works on iOS, Android and the web preview.
- A `..<` range of whole numbers stops one before its end: `range: 1..<10` goes up to 9.
- In a test, `enter("5", into: "Guests")` sets the stepper whose label starts with "Guests".

In the Bank example, a card's daily limit goes up and down in steps of GHS 100:

<<< @/snippets/bank-card-limit.twl

## Dates and times

`DatePicker` picks a `Date` with the system's own picker. `shows:` says what it picks.

<<< @/snippets/standalone/dates.twl

| `shows:` | Picks | iOS | Android |
| --- | --- | --- | --- |
| `.date` (the default) | A day | A calendar sheet | The date dialog |
| `.time` | A time of day; the date stays | Wheels with Done | The clock dialog |
| `.dateAndTime` | Both | An inline calendar plus a time | The date dialog, then the clock dialog |

- The binding is always a `Date`. `Date.now()` is a good start value for a `state`.
- The label shows the pick the phone's way: "7 Dec 2026", "10:30 PM".
- In the web preview it's the browser's own date, time or date-and-time field.

## Fit the screen: tablets and turned phones

`use device`, then `device.window()` tells a view how much room the app has. Two panes on a tablet and one on a phone is a single `if`:

<<< @/snippets/standalone/window.twl

| `device.window()` field | Is |
| --- | --- |
| `width`, `height` | The window's size, in points |
| `wide` | `true` from 600 points across: a tablet, or a phone on its side |
| `landscape` | `true` when the window is wider than tall |

A view that reads `device.window()` shows again when the window changes: the phone turns, or the app shares an iPad's screen. You don't listen for anything. This works on iOS, Android and the [web preview](/docs/dev-mode#turn-the-phone).

Use `wide` for layout choices, not a model name. A small change can be one argument: Ridge Bank's Accounts screen writes `Grid(columns: if device.window().wide { 2 } else { 1 }, gap: 12, padding: 16)`, so its account cards sit two to a row with room for them.

An app turns with the phone unless [`orientation`](/docs/app-configuration#turning-and-tablets) in twila.toml keeps it one way. To test the wide layout, [`resize`](/docs/tests#a-wider-window) the window in a test.

## Show views conditionally

`if`, `for` and [`match`](/docs/match) work inside a view:

<<< @/snippets/tutorial/step-2.twl{11-16}

`if` shows a view only while its condition holds. `for` repeats a view for each item; for long or editable data, use `List`. When `items` changes, Twila updates only what depends on it.

## Handlers

The block after a `Button` is a [handler](/docs/glossary#handler): it runs when the person taps, not while the view is drawn. Change state in handlers, never in the view itself; a view that changes state is E0411. Expressions in arguments, such as `enabled: !draft.trim().isEmpty`, are read each time the view updates.

An `app` or screen can also handle its own events: `on appear` and `on disappear` as it shows and goes, and `on resume` and `on background` when the app comes back to the front or goes behind. Those two run on the `app` and the screen showing, on iOS and Android, so an app can check a permission again after the person visits Settings; see [Permissions and hand-offs](/docs/permissions#check-again-when-the-person-comes-back). `on change(query)` runs when a value it watches changes; see [React to a change](/docs/state#react-to-a-change).

## Your own views: components

A `component` is a reusable view with typed parameters:

<<< @/snippets/todo-row.twl

Use it like a built-in view: `TodoRow($todo)`. A component can have its own `state` and functions. It can also handle touches with `on tap`, `on doubleTap`, `on longPress`, `on swipe(dir)`, `on drag(d)`, `on dragEnd(d)`, `on pinch(p)`, `on pinchEnd(p)`, `on rotate(r)` and `on rotateEnd(r)`; see [Gestures](/docs/animation#gestures). `bind` parameters let it edit its caller's data; see [Bindings](/docs/bindings). Use a `screen` instead when the piece is a page you navigate to.

## Native on every platform

Built-in views are the platform's own controls: `Button` is a `UIButton` on iOS and a Material button on Android. The browser preview draws HTML stand-ins for fast iteration, so check spacing and feel on a phone before you ship.

**Next:** give a screen data to show with [State and stored state](/docs/state).
