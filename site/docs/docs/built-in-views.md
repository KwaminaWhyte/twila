---
title: "Built-in views"
description: "Every built-in view, its arguments and their defaults."
lastUpdated: 1796688000000
prev: {"text":"Travel eSIMs","link":"/docs/esim"}
next: {"text":"Standard library","link":"/docs/standard-library"}
---

# Built-in views

Every built-in view, with its own arguments and their defaults, as the checker sees them in [`core.twl`](%GITHUB%/blob/main/crates/twila-types/std/core.twl). Every view also takes the [shared arguments](#arguments-every-view-takes).

How to read the tables: the first argument may be written without its name, as in `Text("Hi")`. The last argument, when it's a block (`content`, `row`, `action`), is written after the parentheses: `Button("Save") { save() }`. `T` stands for the item type of a list.

## Layout

| View | Arguments | Use for |
| --- | --- | --- |
| `Column` | `content` | Children top to bottom |
| `Row` | `wrap: Bool = false`, `content` | Children side by side; `wrap: true` moves what doesn't fit to the next line |
| `Stack` | `content` | Children on top of each other, later ones in front; `place:` puts each one |
| `Grid` | `columns: Int = 2`, `content` | A few views written out in a grid, filled row by row. For many items, use [`List(items, columns: 3)`](/docs/lists#grids) |
| `Scroll` | `axis: Axis = .vertical`, `paging: Bool = false`, `content` | Scrolling content; `Scroll(.horizontal, paging: true)` for pages |
| `List` | `items: List<T>`, `swipeToDelete: Bool = false`, `swipeActions: (fn(T) -> View)? = none`, `refresh: (fn() async)? = none`, `more: (fn() async)? = none`, `anchor: ListAnchor = .top`, `sections: (fn(T) -> String)? = none`, `columns: Int = 1`, `at: Binding<Int>? = none`, `row` | Long data as native recycled rows; `sections:` titles each run of rows and pins it while they scroll. See [Lists](/docs/lists#sections). `columns:` lays rows side by side as a lazy grid. See [Grids](/docs/lists#grids). `more:` loads the next page near the end. See [Load more](/docs/lists#load-more-at-the-end). As tall as the room it's given: in a plain `Column` it needs `grow: 1` on the column. See [Give a list room](/docs/lists#give-a-list-room) |
| `Spacer` | none | The free space in a row or column |
| `Divider` | none | A thin line between sections |

## Content

| View | Arguments | Use for |
| --- | --- | --- |
| `Text` | `value: String`, `strike: Bool = false`, `lines: Int? = none`, `markdown: Bool = false`, `tracking: Float = 0`, `at: Point? = none` | Text; `lines:` shows at most that many, the last cut short with "…"; `markdown: true` shows `**bold**`, `*italic*`, `~~struck~~`, `` `code` `` and `[links](url)` (see [Markdown text](/docs/theming#markdown-text)); `at:` places it in a game canvas |
| `Image` | `source: String`, `description: String? = none`, `fit: Fit = .cover` | A picture from a web address or the app's `assets` folder; kept on the phone once loaded. `description:` is what a screen reader says. `fit:` is `.cover`, `.contain` or `.fill`. In dark mode an asset's `~dark` twin shows when there is one (`logo~dark.png`). The theme's surface color shows behind it only while it loads or when it fails; once loaded, a see-through picture shows what's behind it, on iOS, Android and the web preview. A `background:` stays. See [Images](/docs/views#images) |
| `Path` | `points: List<Point>`, `thickness: Float = 2`, `smooth: Bool = true`, `closed: Bool = false`, `fill: Color? = none` | A line through the points, in `color:`: a drawing, a signature, a route. See [Draw a line](/docs/views#draw-a-line) |
| `CameraView` | `front: Bool = false` | What the camera sees, live; `Camera.capture()` takes it. It takes the space left unless it has a `height:`. See [A camera in your own screen](/docs/device-apis#a-camera-in-your-own-screen) |
| `Video` | `source: String`, `autoplay: Bool = false`, `loops: Bool = false` | A video from a web address or the app's assets, with the phone's own player and controls. 16:9 unless given a `height:`. See [Video](/docs/views#video) |
| `WebView` | `url: String`, `headers: Map<String, String> = [:]` | A web page inside the screen, taking the space left like a `List`, unless it has a `height:` or `aspectRatio:`, which it keeps. Only `http` and `https` addresses load. `headers:` go with every page it opens on the site of `url`, on iOS and Android, such as a `Referer` for a YouTube embed; never to another site. See [Web pages](/docs/views#web-pages) |
| `Lottie` | `source: String`, `loops: Bool = false`, `playing: Bool = true` | A Lottie animation from the app's `assets` or the web, with Airbnb's player. Plays once when it shows; square unless given a `height:`; the last frame with reduced motion; skipped by a screen reader unless it has `says:`. See [Play a Lottie animation](/docs/animation#play-a-lottie-animation) |
| `Map` | `center: Binding<Location>`, `zoom: Float = 14`, `pins: List<Pin> = []`, `pick: (fn(Pin) async)? = none`, `route: List<Location> = []` | The phone's own map around `center`, with a `Pin` at each place and a line along `route:`. `$center` follows panning, and setting it moves the map. Tapping a pin runs `pick:` with it. Takes the space left unless given a `height:`. See [Maps](/docs/views#maps) |
| `Icon` | `name: String`, `size: Float = 24` | An SF Symbol name; see [icon names](/docs/tabs-icons#choose-icon-names). A screen reader says nothing for it unless you give it `says:` |
| `Spinner` | `label: String? = none` | Work of unknown length |
| `Skeleton` | `lines: Int = 1` | Grey lines that pulse where text will be while it loads; screen readers say "Loading". See [Loading states](/docs/views#loading-states) |
| `Progress` | `value: Float`, `style: ProgressStyle = .bar`, `label: String? = none` | Work you can measure, from 0 to 1. `style: .ring` is a ring with `label:` in the middle, 120 points square. See [Rings](/docs/charts#rings) |
| `Chart` | `values: List<Float>`, `labels: List<String> = []`, `style: ChartStyle = .bar`, `selection: Binding<Int?>? = none` | Values as bars, a line or an area, scaled from 0; 180 points tall. `selection:` picks a bar or point on tap. See [Charts](/docs/charts#charts) |
| `QRCode` | `value: String` | A QR code of the text, 200 points square, black on white. See [QR codes](/docs/charts#qr-codes) |
| `RichText` | `html: String`, `base: String? = none`, `open: (fn(Link) async)? = none` | An article's HTML as the app's own views, in the theme's fonts. `open:` gets each tapped link. See [Articles from HTML](/docs/rich-text) |
| `Banner` | `message: String`, `kind: BannerKind = .info`, `actions: (fn() -> View)? = none` | A message in the page, with optional buttons in its block. For news that needs no answer, use [`toast`](/docs/views#toasts) |
| `Badge` | `value: String` | A small pill for a count or a word like "New", in the theme's `primary` color; `background:` and `color:` change it. See [Badges and links](/docs/views#badges-and-links) |
| `Link` | `value: String`, `to: String` | Underlined text in the theme's `primary` color; a tap opens a web address, `mailto:` or `tel:` link in the phone's own app |

## Input

| View | Arguments | Use for |
| --- | --- | --- |
| `Button` | `label: String`, `style: ButtonStyle = .standard`, `enabled: Bool = true`, `action` | A tap; the block may `await` |
| `TextField` | `placeholder: String`, `text: Binding<String>`, `keyboard: Keyboard = .text`, `secure: Bool = false`, `error: String? = none`, `autofill: AutoFill? = none`, `mask: String? = none`, `submit: (fn() async)? = none` | One line of text; see [Forms](/docs/platform-interactions#forms) |
| `TextArea` | `placeholder: String`, `text: Binding<String>` | Several lines of text |
| `Toggle` | `label: String`, `on: Binding<Bool>` | An on/off setting with a label |
| `Checkbox` | `checked: Binding<Bool>` | Done or not done |
| `Slider` | `value: Binding<Float>`, `range: Range<Float> = 0..1` | A number anywhere in `range:`, on every platform |
| `Stepper` | `label: String`, `value: Binding<Int>`, `range: Range<Int> = 0..100`, `step: Int = 1` | A whole number, changed with − and + buttons; see [Steppers and sliders](/docs/views#steppers-and-sliders) |
| `Picker` | `label: String`, `selection: Binding<T>`, `options: List<T>`, `style: PickerStyle = .menu` | One of a set of values |
| `DatePicker` | `label: String`, `date: Binding<Date>`, `shows: DateParts = .date` | A date, a time of day (`.time`) or both (`.dateAndTime`); see [Dates and times](/docs/views#dates-and-times) |

`ButtonStyle` is a theme token: `.standard`, `.primary`, `.plain` and `.destructive` are used in the examples, and colors named in the [theme](/docs/theming) restyle them.

## Structure

| View | Arguments | Use for |
| --- | --- | --- |
| `Screen` | `title: String`, `subtitle: String? = none`, `search: Binding<String>? = none`, `presentation: Presentation = .push`, `transition: Transition = .platform`, `confirmLeave: String? = none`, `expands: Bool = false`, `bar: ScreenBar = .standard`, `leading: (fn() -> View)? = none`, `trailing: (fn() -> View)? = none`, `content` | A page with a native title bar; see [Navigation](/docs/navigation) |
| `Tabs` | `selection: Binding<Int>? = none`, `stacks: Bool = false`, `content` | The native tab bar. A screen opened with `go` covers the bar; `stacks: true` gives each tab its own navigation stack under the bar instead. See [Tabs](/docs/tabs-icons) and [a stack per tab](/docs/tabs-icons#a-stack-per-tab) |
| `Tab` | `title: String`, `icon: String? = none`, `badge: String? = none`, `content` | One tab |
| `Sheet` | `isPresented: Binding<Bool>`, `content` | A sheet that's part of the current screen |
| `Alert` | `title: String`, `message: String = ""`, `isPresented: Binding<Bool>` | A native alert |
| `Menu` | `label: String`, `content` | Actions under one button |
| `Widget` | `title: String = ""`, `description: String = ""`, `sizes: List<WidgetSize> = [.small, .medium]`, `link: String? = none`, `content` | The root of a `widget`: its name and description in the widget gallery, its sizes, and the link a tap opens. See [Widgets and Live Activities](/docs/widgets) |

## Games

| View | Arguments | Use for |
| --- | --- | --- |
| `Canvas` | `game` | A [game](/docs/games) inside any view: `Canvas(Play())` |
| `Background` | `image: String` | A game's background image |

## Arguments every view takes

| Argument | Type | Does |
| --- | --- | --- |
| `gap` | `Float` | Space between children |
| `padding` | `Float` | Space inside the edges |
| `align` | `Align` | Line children up across the main direction |
| `justify` | `Justify` | Spread children along the main direction |
| `width`, `height` | `Float` | A fixed size in points |
| `minWidth`, `maxWidth` | `Float` | At least or at most so wide |
| `minHeight`, `maxHeight` | `Float` | At least or at most so tall |
| `aspectRatio` | `Float` | Width over height: `16 / 9` |
| `place` | `Place` | Where it sits in its parent: both ways in a `Stack`, only across a `Column` or `Row`; see [Size and place a view](/docs/views#size-and-place-a-view) |
| `grow` | `Float` | A share of the free space |
| `color`, `background`, `border` | `Color` | Colors, usually theme tokens; `background: gradient(.primary, to: .gold)` or `background: .material` (see [Gradients and material](/docs/theming#gradients-and-material)) |
| `dashed` | `Bool` | Draws the `border` in dashes |
| `radius` | `Float` | Rounded corners |
| `shadow` | `Float` | A shadow: how far it stands off what's behind it, in points |
| `bleed` | `Bool` | Runs a `List`, `Scroll`, `Image`, `CameraView`, `Map` or `Video` on under the status bar and home indicator; see [To the screen's edge](/docs/views#to-the-screen-s-edge) |
| `style` | `TextStyle` | A text style token, such as `.title` |
| `transition` | `Transition` | How it comes and goes when an `if` or `for` shows or hides it; see [Animation](/docs/animation#show-and-hide-a-view) |
| `shared` | `String` | A name it shares with a view on the next screen: as the screen goes on, this view flies into that one; see [Fly a view between screens](/docs/animation#fly-a-view-between-screens) |
| `opacity` | `Float` | See-through, from 0 (invisible) to 1; see [Move a view after layout](/docs/animation#move-a-view-after-layout) |
| `scale` | `Float` | Bigger or smaller around its centre; 1 is as laid out |
| `rotation` | `Float` | Turned clockwise, in degrees |
| `offset` | `Point` | Moved by `(x, y)` points, without moving what's around it |
| `menu` | `fn() -> View` | Buttons the platform's own menu shows when the person presses and holds the view; see [Context menus](/docs/platform-interactions#context-menus) |
| `says` | `String` | What a screen reader says in place of what it shows. On a `Row` or `Column`, the group is read as one; see [Accessibility](/docs/accessibility) |
| `hint` | `String` | What happens when it's used, read after a pause |
| `role` | `Role` | What a screen reader calls it; `.decoration` is skipped |

A component takes these arguments too, where it's used: `Trash(says: "Delete", padding: 4)`.

`opacity`, `scale`, `rotation` and `offset` apply after layout, and inside `animate { }` they animate. Gestures such as `on drag` are handlers on a component rather than view arguments; see [Gestures](/docs/animation#gestures).

## Enums the views take

| Enum | Cases |
| --- | --- |
| `Align` | `.start`, `.center`, `.end`, `.stretch` |
| `Place` | `.topLeading`, `.top`, `.topTrailing`, `.leading`, `.center`, `.trailing`, `.bottomLeading`, `.bottom`, `.bottomTrailing` |
| `Justify` | `.start`, `.center`, `.end`, `.spaceBetween` |
| `Axis` | `.vertical`, `.horizontal` |
| `ListAnchor` | `.top`, `.bottom` |
| `PickerStyle` | `.menu`, `.segmented` |
| `DateParts` | `.date`, `.time`, `.dateAndTime` |
| `Keyboard` | `.text`, `.number`, `.decimal`, `.phone`, `.email` |
| `AutoFill` | `.name`, `.email`, `.phone`, `.username`, `.password`, `.newPassword`, `.oneTimeCode`, `.address`, `.postalCode` |
| `BannerKind` | `.info`, `.success`, `.warning`, `.error` |
| `Role` | `.header`, `.button`, `.link`, `.image`, `.decoration` |
| `Presentation` | `.push`, `.modal`, `.fullScreen`, `.sheet` |
| `Transition` | `.platform`, `.slide`, `.fade`, `.slideUp`, `.scale`, `.instant` |
| `ScreenBar` | `.standard`, `.large`, `.hidden`, `.transparent` |
| `Animation` | `.smooth`, `.spring`, `.bouncy`, `.quick` |
| `Fit` | `.contain`, `.cover`, `.fill`; for `Image(fit:)` and a game's canvas |
| `ProgressStyle` | `.bar`, `.ring` |
| `ChartStyle` | `.bar`, `.line`, `.area` |
| `WidgetSize` | `.small`, `.medium`, `.large` (the home screen), `.lockScreen`, `.expanded`, `.compactLeading`, `.compactTrailing`, `.minimal` (a Live Activity) |

`Screen(transition: .scale)` checks, but screens only animate with the other five; use `.scale` on views.

## How they map

| View | Android | iOS |
| --- | --- | --- |
| `Text` | `TextView` | `UILabel` |
| `Button` | Material button | `UIButton` |
| `List` | `RecyclerView` | `UICollectionView` |
| `Tabs` | Material 3 navigation bar | Tab bar controller |
| `Map` | MapLibre Native with OpenFreeMap's tiles | MapKit (`MKMapView`) |
| `Lottie` | lottie-android | lottie-ios |

The web preview draws HTML stand-ins for every view, in the app's theme colors, and a labelled placeholder for an [`extern component`](/docs/native-modules#show-a-native-view).

**Next:** the types and modules views work with: [Standard library](/docs/standard-library).
