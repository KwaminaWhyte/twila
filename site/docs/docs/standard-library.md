---
title: "Standard library"
description: "Built-in types, their fields and methods, and the library modules."
lastUpdated: 1796601600000
prev: {"text":"Built-in views","link":"/docs/built-in-views"}
next: {"text":"The kente CLI","link":"/docs/cli"}
---

# Standard library

The built-in types and the library modules, with every field and function, as the checker sees them in [`core.kn`](%GITHUB%/blob/main/crates/kente-types/std/core.kn). Views are in [Built-in views](/docs/built-in-views).

Built-in types need no import. Modules need `use`, such as `use http`. A static function such as `Int.parse` is called on the type's name.

## Numbers

### Int

| Member | Gives |
| --- | --- |
| `format()` | `String` |
| `toFloat()` | `Float` |
| `clamp(range)` | `Int`, kept inside `range`: `n.clamp(0..130)` |
| `abs()`, `min(other)`, `max(other)` | `Int` |
| `Int.parse(text)` | `Int`, or fails with `ParseError` |

### Float

| Member | Gives |
| --- | --- |
| `format(decimals: Int? = none)` | `String`: `x.format()` gives "1,175.5"; `x.format(decimals: 2)` keeps two places, "1,175.50" |
| `floor()`, `ceil()`, `round()` | `Int` |
| `clamp(range)`, `abs()`, `min(other)`, `max(other)` | `Float` |
| `Float.parse(text)` | `Float`, or fails with `ParseError` |

`random(range)` gives a random number in a range: `random(20..340)`.

## Text

### String

| Member | Gives |
| --- | --- |
| `count` | `Int`, the number of characters |
| `isEmpty` | `Bool` |
| `trim()`, `lowercase()`, `uppercase()` | `String` |
| `contains(text)`, `startsWith(text)` | `Bool` |
| `split(separator)` | `List<String>` |
| `replacing(text, with:)` | `String` |

## Collections

### List

`List<T>` holds items of one type, in order.

| Member | Gives |
| --- | --- |
| `count`, `isEmpty` | `Int`, `Bool` |
| `first`, `last` | `T?` |
| `get(index)` | `T?`; `list[i]` instead stops the program when `i` is out of range |
| `find { test }` | `T?`, the first item that passes |
| `contains(item)` | `Bool` |
| `join(separator: String = ", ")` | `String`: each item as text, with the separator between. `["MTN", "Telecel"].join()` is `"MTN, Telecel"` |
| `any { test }`, `all { test }` | `Bool` |
| `count { test }` | `Int`, how many pass |
| `map { transform }` | A new list |
| `filter { keep }` | A new list of the items that pass |
| `sorted { key }` | A new list, sorted by the key |
| `sum(.field)` | The total of a field: `cart.sum(.price)` |
| `append(item)`, `insert(item, at:)` | Adds in place |
| `remove(at:)` | Removes in place and gives the item |
| `removeWhere { test }`, `clear()` | Removes in place |

### Map

`Map<K, V>` looks values up by key: `["Ama": 31]`.

| Member | Gives |
| --- | --- |
| `count`, `isEmpty` | `Int`, `Bool` |
| `keys`, `values` | `List<K>`, `List<V>` |
| `get(key)`, `map[key]` | `V?` |
| `set(key, value:)`, `remove(key)` | Changes in place |

With `let ages = ["Ama": 31, "Kofi": 28]`, `ages.count` is 2 and `ages.keys` holds both names.

### Set

`Set<T>` holds each item at most once.

| Member | Gives |
| --- | --- |
| `count`, `isEmpty` | `Int`, `Bool` |
| `contains(item)` | `Bool` |
| `insert(item)`, `remove(item)` | Changes in place |

### Range

`1..10` includes 10; `1..<10` stops before 10. A `Range<T>` has `start` and `end`.

A range of whole numbers works as the list of them, so `(1..12).map { "Month {it}" }` gives twelve strings.

| Member | Gives |
| --- | --- |
| `start`, `end` | `T` |
| `contains(item)` | `Bool`, on any range: `(0.0..1.0).contains(x)` |
| `toList()` | `List<T>`, each whole number in the range |
| `map { transform }` | A new list |
| `filter { keep }` | A list of the numbers that pass |
| `find { test }` | `T?`, the first number that passes |
| `sum { value }` | The total: `(1..10).sum { it }` is 55 |
| `count { test }` | `Int`, how many pass |
| `any { test }`, `all { test }` | `Bool` |

Only `start`, `end` and `contains` work on a range that isn't whole numbers. Asking `0.5..1.5` for its numbers, with `toList()` or `map`, stops the program with a message that it needs whole numbers.

<<< @/snippets/standalone/ranges.kn

## Other values

| Type | Members |
| --- | --- |
| `Id` | `Id.new()` makes a fresh one; `Id("kente-01")` wraps text |
| `Date` | `year`, `month`, `day`, `hour`, `minute`, `weekday`, `iso`, `format()`, `adding(duration)`; `Date.now()`, `Date.parse(text)` (fails with `ParseError`) |
| `Duration` | `seconds`, `minutes`, `hours` (each a `Float`), `format()` |
| `Money` | `amount: Float`, `currency: String`, `format()` |
| `Color` | `Color.rgb(red:, green:, blue:)`, or `#RRGGBB` in a theme |
| `Point` | `x`, `y`, `offset(by:)`; written `(180, 560)` |
| `Location` | `latitude`, `longitude` (each a `Float`, in degrees; north and east are positive); `Location(latitude: 5.6037, longitude: -0.187)` is Accra |
| `Pin` | `title`, `location: Location`, `subtitle: String?`; `Pin("Osu", location: osu, subtitle: "Oxford Street")` marks a place on a [`Map`](/docs/views#maps) |
| `ParseError` | `message` |

## Modules

| Module | Functions | Errors and types |
| --- | --- | --- |
| `http` | `get(url)`, `post(url, json:)`, `put(url, json:)`, `patch(url, json:)`, `delete(url)`, each taking `query:`, `headers:`, `timeout:` and `retries:`; `upload(url, files:, fields:, progress:)`, `download(url, to:, progress:)`; all `async`. `client(base:, headers:, timeout:, retries:, refresh:)` | `HttpError` (`message`, `status`, 0 when no answer came); `Response` (`status`, `headers` with lowercase names, `text()`, `json<T>()`); `HttpClient` (`base`, `headers`, and the same calls with paths after `base`) |
| `json` | `encode(value) -> String`, `decode<T>(text) -> T` | `JsonError` (`message`) |
| `files` | `read(path) async -> String`, `write(path, text:) async` | `FileError` (`message`) |
| `storage` | `clear() async` | `StorageError` (`message`) |
| `time` | `sleep(seconds) async`, `seconds(n)`, `minutes(n)`, `hours(n)`, `days(n)` | Durations |
| `money` | `GHS`, `NGN`, `KES`, `ZAR`, `XOF`, `USD`, `EUR`, `GBP`, each `(amount) -> Money` | |
| `device` | `info()`, `window()` | `DeviceInfo` (`model`, `os`); `Window` (`width`, `height`, `wide`, `landscape`); see [Fit the screen](/docs/views#fit-the-screen-tablets-and-turned-phones) |
| `crypto` | `sha256(text)` | `Hash` (`hex`) |

Guides: [HTTP and JSON](/docs/http-json), [Storage and files](/docs/storage-files), [Time and money](/docs/time-money).

`use crypto`, then `crypto.sha256("abc").hex` is the hash as lowercase hex: `ba7816bf...`.

## Links

`Link` is what the app's `on open(link)` receives: `url` (the whole link), `path` (such as `card/9967`) and `query` (a `Map<String, String>`). See [Links](/docs/links).

## Layout

`Place` is where a view sits in its parent, given with `place:`: `.topLeading`, `.top`, `.topTrailing`, `.leading`, `.center`, `.trailing`, `.bottomLeading`, `.bottom` or `.bottomTrailing`. In a `Stack` both parts count, so `Text("3", place: .topTrailing)` is a badge in a corner; in a `Column` or `Row`, only the part across it. See [Size and place a view](/docs/views#size-and-place-a-view). The other enums views take are in [Built-in views](/docs/built-in-views#enums-the-views-take).

`Role` is what a screen reader calls a view, given with `role:`: `.header`, `.button`, `.link`, `.image` or `.decoration`, which a screen reader skips. See [Accessibility](/docs/accessibility).

## Gestures

What a component's gesture handlers receive; see [Gestures](/docs/animation#gestures).

| Type | Members |
| --- | --- |
| `Drag` | `translation` (how far the finger has moved since the drag began), `location` (where the finger is, from the component's top left), `velocity` (points per second); each a `Point`. `on drag(d)` and `on dragEnd(d)` receive one |
| `Pinch` | `scale: Float` (1 at the start; above 1 the fingers spread, below they close), `velocity: Float` (scale per second). `on pinch(p)` receives one |
| `Direction` | `.left`, `.right`, `.up`, `.down`. `on swipe(dir)` receives one, and a test's `swipe(to:)` takes one |

## Device and games

`Sound`, `Haptics`, `Share`, `Camera` and `Notifications` are listed in [Device APIs](/docs/device-apis). `Sprite`, `Shape`, `Particles`, `Timer` and `input` are in [Games](/docs/games).

## Global functions

| Function | Does |
| --- | --- |
| `animate(style: Animation = .smooth, duration: Float = 0) { change }` | Animates the update the block makes; see [Animation](/docs/animation) |
| `random(range)` | A random value in the range |
| `gradient(from: Color, to: Color, toward: Place = .bottom) -> Color` | A color that runs from one color to another: `background: gradient(.primary, to: .gold)`; see [Gradients and material](/docs/theming#gradients-and-material) |
| `toast(message: String)` | A short message near the bottom of the screen that goes away by itself; a newer one replaces it. See [Toasts](/docs/views#toasts) |
| `launch(screen)` | Starts an app in a test and gives a `TestApp`; only inside `test` |
| `fail("reason")` | Stops the program: for bugs and impossible states |

## TestApp

What `launch` gives a test; see [Tests](/docs/tests#what-a-test-can-do).

| Member | Does |
| --- | --- |
| `tap(label)` | Taps what shows the text |
| `enter(text, into:)` | Types into the field with that placeholder, or sets the stepper whose label starts with that text |
| `submit(field)` | Presses return on the field with that placeholder (its `submit:`) |
| `waitFor(text:, timeout: Float = 5)` | Waits for the text |
| `sees(text) -> Bool` | Whether the text shows now |
| `spoken() -> List<String>` | What a screen reader says on the screen showing, one item per swipe |
| `snapshot(name: String)` | Compares the screen with the one saved as `name` beside the test file in `snapshots/`; the first run saves it, `kente test --update` saves it again. See [Snapshots](/docs/tests#snapshots) |
| `refresh()` | Pulls the list showing down |
| `swipe(row, action:)` | Taps a row's swipe action |
| `swipe(label, to: Direction)` | Swipes what shows the text that way (its `on swipe`) |
| `doubleTap(label)` | Taps what shows the text twice (its `on doubleTap`) |
| `longPress(label)` | Presses and holds what shows the text (its `on longPress`) |
| `drag(label, by: Point)` | Drags what shows the text by that many points and lets go (its `on drag` and `on dragEnd`) |
| `pinch(label, scale: Float)` | Pinches what shows the text to that scale (its `on pinch`) |
| `menu(label, action:)` | Opens the `menu:` of what shows the text and taps its button `action` |
| `goBack()`, `dismiss()` | Leaves the screen as the person would |
| `open(url)` | Opens the app with a link |
| `resize(width: Float, height: Float)` | Makes the window that size; skipped on a phone |
| `goOffline()`, `goOnline()` | Cuts the app's connection, so requests fail with status 0, then brings it back. See [Offline](/docs/tests#offline) |


**Next:** every command in [The kente CLI](/docs/cli).
