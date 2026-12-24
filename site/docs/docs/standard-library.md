---
title: "Standard library"
description: "Built-in types, their fields and methods, and the library modules."
lastUpdated: 1796688000000
prev: {"text":"Built-in views","link":"/docs/built-in-views"}
next: {"text":"The twila CLI","link":"/docs/cli"}
---

# Standard library

The built-in types and the library modules, with every field and function, as the checker sees them in [`core.twl`](%GITHUB%/blob/main/crates/twila-types/std/core.twl). Views are in [Built-in views](/docs/built-in-views).

Built-in types need no import, and every type the built-ins give can be named in your own code: `state alerts: PermissionStatus = .notAsked`, `fn size() -> TextStyle`. Modules need `use`, such as `use http`, and so do the types only a module gives, such as `HttpError`. A static function such as `Int.parse` is called on the type's name.

## Numbers

### Int

| Member | Gives |
| --- | --- |
| `format()` | `String`, as the app's language writes it: "1,175", or "1 175" in French |
| `toFloat()` | `Float` |
| `clamp(range)` | `Int`, kept inside `range`: `n.clamp(0..130)` |
| `abs()`, `min(other)`, `max(other)` | `Int` |
| `Int.parse(text)` | `Int`, or fails with `ParseError` |

### Float

| Member | Gives |
| --- | --- |
| `format(decimals: Int? = none)` | `String`: `x.format()` gives "1,175.5"; `x.format(decimals: 2)` keeps two places, "1,175.50" ("1 175,50" in French) |
| `floor()`, `ceil()`, `round()` | `Int` |
| `clamp(range)`, `abs()`, `min(other)`, `max(other)` | `Float` |
| `sqrt()`, `pow(exponent)` | `Float`; the square root of a number below 0 is 0 |
| `sin()`, `cos()` | `Float`, of an angle in degrees, as `rotation:` takes them: `90.0.sin()` is 1 |
| `Float.parse(text)` | `Float`, or fails with `ParseError` |

`random(range)` gives a random number in a range: `random(20..340)`.

`format()` follows the app's language; `"{x}"` writes a number the same way everywhere, for code to read. See [Localization](/docs/localization#numbers-money-and-dates).

## Text

### String

| Member | Gives |
| --- | --- |
| `count` | `Int`, the number of characters |
| `isEmpty` | `Bool` |
| `trim()`, `lowercase()`, `uppercase()` | `String` |
| `contains(text)`, `startsWith(text)`, `endsWith(text)` | `Bool` |
| `split(separator)` | `List<String>` |
| `replacing(text, with:)` | `String` |
| `urlEncoded()` | `String`, escaped for a web address: `"a&b c".urlEncoded()` is `"a%26b%20c"`. Letters, digits and `-._~` stay as they are |
| `take(n)` | `String`, the first `n` characters: `"Ama".take(1)` is `"A"` |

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
| `reversed()` | A new list, last item first |
| `take(n)` | A new list of the first `n` items, or all of them when there are fewer: `news.take(5)` |
| `drop(n)` | A new list of what's left after the first `n` |
| `sum(.field)` | The total of a field: `cart.sum(.price)` |
| `min(by:)`, `max(by:)` | `T?`, the smallest or largest, `none` for an empty list; of equals, the first. `orders.max(by: .total)` is the biggest order. Without `by:`, `[3, 1, 2].max()` is 3, for numbers, text, dates, durations and money; on records it's E0204, with a fix that compares by a field |
| `indexOf(item)` | `Int?`, where `item` first is: `["a", "b"].indexOf("b")` is 1 |
| `reduce(initial) { acc, x in ... }` | One value, built from `initial` and each item in turn: `orders.reduce(0) { sum, o in sum + o.total }` |
| `flatMap { transform }` | A new list of each item's list, one after another: `orders.flatMap { it.items }` |
| `unique()` | A new list with each item once, where it first shows up: `[2, 1, 2].unique()` is `[2, 1]` |
| `toSet()` | A `Set<T>` of the items |
| `append(item)`, `insert(item, at:)` | Adds in place |
| `remove(at:)` | Removes in place and gives the item |
| `removeWhere { test }`, `clear()` | Removes in place |
| `a + b` | A new list, `a`'s items then `b`'s: `[1, 2] + [3]` is `[1, 2, 3]`. `items += page.items` adds in place |

`for i, item in list` gives each place, from 0, with its item; see [Collections and loops](/docs/basics#collections-and-loops). This app asks a list of orders for its biggest and smallest, a total and each thing bought once:

<<< @/snippets/standalone/collections.twl

### Map

`Map<K, V>` looks values up by key: `["Ama": 31]`.

| Member | Gives |
| --- | --- |
| `count`, `isEmpty` | `Int`, `Bool` |
| `keys`, `values` | `List<K>`, `List<V>` |
| `get(key)`, `map[key]` | `V?` |
| `set(key, value:)`, `remove(key)` | Changes in place |

With `let ages = ["Ama": 31, "Kofi": 28]`, `ages.count` is 2 and `ages.keys` holds both names.

`for name, age in ages` gives each key with its value.

### Set

`Set<T>` holds each item at most once.

| Member | Gives |
| --- | --- |
| `count`, `isEmpty` | `Int`, `Bool` |
| `contains(item)` | `Bool` |
| `insert(item)`, `remove(item)` | Changes in place |
| `toList()` | `List<T>`, in the order the items went in, the order `for x in set` gives them |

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

<<< @/snippets/standalone/ranges.twl

## Other values

| Type | Members |
| --- | --- |
| `Id` | `Id.new()` makes a fresh one; `Id("twila-01")` wraps text |
| `Date` | `year`, `month`, `day`, `hour`, `minute`, `weekday` (1 is Monday), `week` (of the year), `iso`, `format(style: DateStyle = .date)` ("8 Dec 2026", "8 déc. 2026" in French), `adding(duration)`, `addingDays(count)`, `addingMonths(count)`, `startOfDay()`; `Date(2026, month: 8, day: 14, hour: 0, minute: 0)` makes one; `date + d` and `date - d` are dates, `later - earlier` a `Duration`; `Date.now()`, `Date.parse(text)` (fails with `ParseError`). See [Write a date for people](/docs/time-money#write-a-date-for-people) |
| `DateStyle` | `.date` ("8 Dec 2026"), `.long` ("Tuesday, 8 December 2026"), `.weekday` ("Tuesday"), `.month` ("December"), `.time` ("2:30 PM", "14:30" in French), `.dateAndTime` ("8 Dec 2026, 2:30 PM"), `.relative` ("5 min ago", "yesterday", "in 3 days"; the date when a week or more away) |
| `Duration` | `seconds`, `minutes`, `hours`, `days` (each a `Float`), `format()` ("1 h 5 min", "2 jours" in French); `+`, `-`, `* n`, `/ n`, compared with `<` |
| `Money` | `amount: Float`, `currency: String`, `format()` ("GHS 1,295.50", "1 295,50 GHS" in French); `+`, `-`, `* n`, `/ n`, compared with `<`, in one currency. See [Money](/docs/time-money#money) |
| `Color` | `Color.rgb(red:, green:, blue:)`, `Color.hex("#E4572E") -> Color?` for one from a server, or `#RRGGBB` in a theme |
| `Point` | `x`, `y`, `offset(by:)`, `distance(to:) -> Float`, `angle(to:) -> Float` (degrees clockwise from straight right); written `(180, 560)` |
| `Location` | `latitude`, `longitude` (each a `Float`, in degrees; north and east are positive), `accuracy` (how far off a reading from the phone may be, in metres; 0 for a place the app made), `distance(to: Location) -> Float` (metres over the Earth's surface); `Location(latitude: 5.6037, longitude: -0.187)` is Accra. `Location.current(precise: Bool = true, timeout: Float = 15) async -> Location?` asks the phone; see [Where the phone is](/docs/location-media#where-the-phone-is) |
| `Credential` | `provider`, `user`, `email: String?`, `name: String?`, `idToken: String?`, `accessToken`, `refreshToken: String?`, `expires: Date?`, `code: String?`; what `Auth.signIn` gives. See [Sign-in](/docs/sign-in#what-comes-back) |
| `AuthError` | `message`; why a sign-in or refresh failed |
| `Pin` | `title`, `location: Location`, `subtitle: String?`, `color: Color?`; `Pin("Osu", location: osu, subtitle: "Oxford Street")` marks a place on a [`Map`](/docs/views#maps) |
| `Region` | `id`, `center: Location`, `radius: Float` (metres, 150 unless you say); `Region("osu", center: osu, radius: 200)` is a circle the phone can watch with `Location.watch(region)`, `Location.stopWatching(id)` and `Location.watching() -> List<Region>`. The app's `on region(crossing)` hears a `RegionCrossing` (`id`, `entered: Bool`, `region`). See [Watching places](/docs/geofencing) |
| `Visit` | `city: String?`, `country`, `countryCode` (`"PT"`), `location: Location`, `at: Date`: where the phone arrived, for the app's `on visit(place)`. `Location.watchVisits()`, `stopWatchingVisits()` and `watchingVisits() -> Bool` turn it on and off. See [Follow trips](/docs/geofencing#follow-trips-visits) |
| `Stop` | `id`, `location: Location`, `arrived: Date`, `left: Date?`, `stayed: Duration`: where the phone stayed, for the app's `on stop(stop)`. `Location.watchStops(after:)`, `stopWatchingStops()` and `watchingStops() -> Bool` turn it on and off. See [Notice a stop](/docs/geofencing#notice-a-stop) |
| `Appearance` | `setColor(token, light: Color, dark: Color? = none)`, `setMode(.system \| .light \| .dark)`, `mode()`, `isDark() -> Bool`, `reset()`: the person's own colors over the theme's. See [Let people pick](/docs/theming#let-people-pick) |
| `ParseError` | `message` |

## Modules

| Module | Functions | Errors and types |
| --- | --- | --- |
| `http` | `get(url)`, `post(url, json:)`, `put(url, json:)`, `patch(url, json:)`, `delete(url)`, each taking `query:`, `headers:`, `timeout:` and `retries:`, with `cache:` on `get` and `queue:` on the writes; `upload(url, files:, fields:, progress:)`, `download(url, to:, progress:)`; all `async`. `client(base:, headers:, timeout:, retries:, refresh:)`. `socket(url, headers:, receive:) -> Socket`, `events(url, headers:, receive:) -> EventStream`, `queued() -> Int` | `HttpError` (`message`, `status`, 0 when no answer came); `Response` (`status`, `headers` with lowercase names, `cached`, `queued`, `text()`, `json<T>()`); `HttpClient` (`base`, `headers`, the same calls with paths after `base`, and `events(path)`); `Socket`, `EventStream`, `Message` and `Connection`, below |
| `json` | `encode(value) -> String`, `decode<T>(text) -> T` | `JsonError` (`message`) |
| `files` | `read(path) async -> String`, `write(path, text:) async`, `delete(path) async`, `pick(types: List<FileKind> = [.any], limit: Int = 1) async -> List<String>` (the phone's document picker; see [Photos, files and the camera](/docs/location-media#photos-files-and-the-camera)) | `FileError` (`message`); `FileKind` (`.any`, `.pdf`, `.image`, `.video`, `.audio`, `.text`) |
| `storage` | `clear() async` | `StorageError` (`message`) |
| `time` | `sleep(seconds) async`, `seconds(n)`, `minutes(n)`, `hours(n)`, `days(n)` | Durations |
| `money` | `GHS`, `NGN`, `KES`, `ZAR`, `XOF`, `USD`, `EUR`, `GBP`, each `(amount) -> Money` | |
| `device` | `info()`, `window()`, `locale()`, `online() -> Bool` (views that ask draw again when it changes) | `DeviceInfo` (`model`, `os`); `Window` (`width`, `height`, `wide`, `landscape`), see [Fit the screen](/docs/views#fit-the-screen-tablets-and-turned-phones); `Locale` (`code` such as "fr-FR", `language` such as "fr", `rightToLeft`), see [Localization](/docs/localization#language-and-region) |
| `crypto` | `sha256(text)` | `Hash` (`hex`) |
| `env` | No functions: `env.name` reads a key from twila.toml's `[env]` tables, typed from its value; see [Environments and secrets](/docs/environments) | |
| `flags` | `enabled(name) -> Bool`, `set(values: Map<String, Bool>)`; see [Analytics and flags](/docs/analytics-flags#feature-flags) | |

Guides: [HTTP and JSON](/docs/http-json), [Realtime and offline](/docs/realtime), [Storage and files](/docs/storage-files), [Local database](/docs/local-database), [Environments and secrets](/docs/environments), [Secure storage](/docs/secure-storage), [Time and money](/docs/time-money).

`use crypto`, then `crypto.sha256("abc").hex` is the hash as lowercase hex: `ba7816bf...`.

## Sockets and event streams

What `http.socket` and `http.events` give; see [Realtime and offline](/docs/realtime).

| Type | Members |
| --- | --- |
| `Socket` | `url`, `status: Connection`, `send(text)` (now, or once it's open again), `close()` |
| `EventStream` | `url`, `status: Connection`, `close()` |
| `Message` | `event` (an event stream's event name, else "message"), `text()`, `json<T>()` (fails with `JsonError`) |
| `Connection` | `.connecting` (also while waiting to connect again), `.open`, `.closed` |

Views that read `status` draw again when it changes.

## Tables

`Table<T>` is the records of a `stored entity`, reached by the entity's name: `Payee.all`. See [Local database](/docs/local-database).

| Member | Gives |
| --- | --- |
| `all` | `List<T>` |
| `count`, `isEmpty` | `Int`, `Bool` |
| `get(id)` | `T?` |
| `filter { keep }` | `List<T>` |
| `find { test }` | `T?` |
| `count { test }` | `Int` |
| `contains(record)` | `Bool` |
| `insert(record)` | Adds it, or replaces the record with its id |
| `remove(record)`, `removeWhere { test }`, `clear()` | Takes records away |

## App events

What the app's `on crash(report)`, `on track(event)`, `on push(message)` and `on purchase(t)` receive; `on visit(place)` gets a [`Visit`](#other-values). `on purchase(t)` gets a [`Transaction`](#permissions-hand-offs-biometrics-sign-in-and-purchases) that completed outside `Store.buy`; see [In-app purchases](/docs/purchases#purchases-that-complete-later). `on pushToken(token)` gets a `String`, and `on backgroundRefresh` gets nothing.

| Type | Members |
| --- | --- |
| `CrashReport` | `message`, `screen`, `trace: List<String>` (innermost first, with `.twl` file and line), `logs: List<String>`, `at: Date`, `text`; see [Crash reports and logs](/docs/crashes#send-a-report) |
| `Tracked` | `name`, `props: Map<String, String>`; see [Analytics and flags](/docs/analytics-flags#track-events) |
| `PushMessage` | `title`, `body`, `data: Map<String, String>` (what the server put in the message's data), `link: Link?` (`data["link"]`, which a tap opens through `on open(link)`); see [Push and background refresh](/docs/push#a-message-while-the-app-is-open) |

## Links

`Link` is what the app's `on open(link)` receives: `url` (the whole link), `path` (such as `card/9967`) and `query` (a `Map<String, String>`). See [Links](/docs/links). `Link.parse(text)` gives the same parts for any link, such as a scanned code: `ridge://pay?to=0244123456` has `path` `"pay"` and `query["to"]`. See [Scan a code](/docs/location-media#scan-a-code).

## Layout

`Place` is where a view sits in its parent, given with `place:`: `.topLeading`, `.top`, `.topTrailing`, `.leading`, `.center`, `.trailing`, `.bottomLeading`, `.bottom` or `.bottomTrailing`. In a `Stack` both parts count, so `Text("3", place: .topTrailing)` is a badge in a corner; in a `Column` or `Row`, only the part across it. See [Size and place a view](/docs/views#size-and-place-a-view). The other enums views take are in [Built-in views](/docs/built-in-views#enums-the-views-take).

`Role` is what a screen reader calls a view, given with `role:`: `.header`, `.button`, `.link`, `.image` or `.decoration`, which a screen reader skips. See [Accessibility](/docs/accessibility).

## Gestures

What a component's gesture handlers receive; see [Gestures](/docs/animation#gestures).

| Type | Members |
| --- | --- |
| `Drag` | `translation` (how far the finger has moved since the drag began), `location` (where the finger is, from the component's top left), `velocity` (points per second); each a `Point`. `on drag(d)` and `on dragEnd(d)` receive one |
| `Pinch` | `scale: Float` (1 at the start; above 1 the fingers spread, below they close), `velocity: Float` (scale per second). `on pinch(p)` and `on pinchEnd(p)` receive one |
| `Rotate` | `angle: Float` (degrees turned since the fingers went down, clockwise), `velocity: Float` (degrees per second). `on rotate(r)` and `on rotateEnd(r)` receive one |
| `Direction` | `.left`, `.right`, `.up`, `.down`. `on swipe(dir)` receives one, and a test's `swipe(to:)` takes one |

## Device and games

`Sound`, `Haptics`, `Share`, `Camera` and `Notifications` are listed in [Device APIs](/docs/device-apis). `Sprite`, `Shape`, `Particles`, `Timer` and `input` are in [Games](/docs/games).

## Location, pickers, scanning and audio

Built in, with no import (`files.pick` needs `use files`). The phone answers each call; tests stand in for it. See [Location, photos, scanning and audio](/docs/location-media).

| Module | Functions |
| --- | --- |
| `Location` | `current(precise: Bool = true, timeout: Float = 15) async -> Location?`, `name(of: Location) async -> PlaceName?` (`area`, `city`, `region`, `country`, `countryCode`); and `on location(here)` on the `app` or a screen |
| `Photos` | `pick(kind: Media = .images, limit: Int = 1) async -> List<String>` |
| `Camera` | `takePhoto() async -> String?`, `recordVideo() async -> String?`, `capture() async -> String?` (what the [`CameraView`](/docs/device-apis#a-camera-in-your-own-screen) shows), `available() -> Bool` |
| `Picture` | `of(content: fn() -> View) async -> String?`, `crop(path: String, x: Float = 0, y: Float = 0, width: Float = 1, height: Float = 1, radius: Float = 0) async -> String?`, `cutout(path: String, border: Float = 0) async -> String?`. See [Pictures your app makes](/docs/device-apis#pictures-your-app-makes) |
| `Scanner` | `scan(kinds: List<CodeKind> = [.qr]) async -> String?` |
| `Audio` | `play(source: String)`, `pause()`, `resume()`, `stop()`, `seek(to: Float)`, `position() -> Float`, `duration() -> Float`, `record() async -> Bool`, `stopRecording() async -> String?` |

| Enum | Cases |
| --- | --- |
| `Media` | `.images`, `.videos`, `.any` |
| `FileKind` | `.any`, `.pdf`, `.image`, `.video`, `.audio`, `.text` (plain text, CSV and JSON) |
| `CodeKind` | `.qr`, `.ean13`, `.ean8`, `.upcE`, `.code128`, `.code39`, `.pdf417`, `.aztec`, `.dataMatrix` |

## Permissions, hand-offs, biometrics, sign-in and purchases

Built in, with no import. The phone answers each call; tests stand in for it. See [Permissions and hand-offs](/docs/permissions), [Secure storage and biometrics](/docs/secure-storage), [Sign-in](/docs/sign-in), [In-app purchases, contacts and calendar](/docs/purchases), [Card payments](/docs/payments), [Travel eSIMs](/docs/esim) and [Widgets and Live Activities](/docs/widgets).

| Module | Functions |
| --- | --- |
| `Permissions` | `status(kind: Permission) async -> PermissionStatus`, `ask(kind: Permission) async -> Bool`, `openSettings()` |
| `Clipboard` | `copy(text: String)`, `text() async -> String?` |
| `Link` | `open(url: String)`, `parse(url: String) -> Link` |
| `Phone` | `call(number: String)`, `text(to: String, body: String = "")`, `hideKeyboard()` |
| `Store` | `askForReview()`, `products(ids: List<String>) async -> List<Product>`, `buy(product: Product) async -> Purchase`, `entitlements() async -> List<Transaction>`, `restore() async -> List<Transaction>` |
| `Contacts` | `pick() async -> Contact?` (`none` when the person closed the picker) |
| `Calendar` | `add(title: String, starts: Date, ends: Date? = none, allDay: Bool = false, notes: String? = none) async -> Bool` (`true` when saved; on Android, once the editor opened), `events(from: Date, to: Date) async -> List<CalendarEvent>`. See [Read the calendar](/docs/purchases#read-the-calendar) |
| `Biometrics` | `kind() -> Biometry?`, `check(reason: String) async -> Bool` |
| `Auth` | `signIn(provider: String) async -> Credential? ! AuthError` (`none` when the person closed the page), `refresh(credential: Credential) async -> Credential ! AuthError`, `available(provider: String) -> Bool`. A provider is an `[auth.<name>]` in twila.toml |
| `Browser` | `open(url: String) async`, `checkout(url: String, returnsTo: String) async -> Link?` (`none` when the person closed it). See [Card payments and the in-app browser](/docs/payments) |
| `Pay` | `available() async -> Bool`, `request(amount: Money, label: String) async -> WalletPayment? ! PayError` (`none` when the person closed the sheet) |
| `ESim` | `available() -> Bool`, `install(code: String) async -> ESimInstall`, `openSettings()`. See [Travel eSIMs](/docs/esim) |
| `Widgets` | `update(widget: View, at: Date? = none)`, `clear()`. See [Widgets and Live Activities](/docs/widgets) |
| `LiveActivity` | `start(widget: View) async -> LiveActivity?` (`none` when the phone won't show one), `all() -> List<LiveActivity>`; on one: `id`, `update(widget: View) async`, `end(widget: View? = none) async` |
| `Share` | `text(text: String, url: String? = none) async -> Bool`, `file(path: String, text: String = "") async -> Bool`, `image(text: String = "", content: fn() -> View) async -> Bool` (`Share.image(text: "...") { view }`). See [Share](/docs/device-apis#share) |

| Enum | Cases |
| --- | --- |
| `Permission` | `.camera`, `.photos`, `.notifications`, `.microphone`, `.location`, `.locationAlways`, `.contacts`, `.bluetooth`, `.calendar` |
| `PermissionStatus` | `.granted`, `.denied`, `.notAsked`, `.restricted` |
| `Biometry` | `.face`, `.fingerprint` |
| `BiometricOutcome` | `.pass`, `.reject`, `.unavailable`; for a test's `biometrics(...)` |
| `SignInOutcome` | `.pass`, `.cancel`, `.reject`, `.unavailable`; for a test's `willSignIn(...)` |
| `PurchaseStatus` | `.purchased`, `.pending`, `.cancelled`, `.failed`; a `Purchase`'s status, and a test's `willBuy(...)` |
| `PayOutcome` | `.pass`, `.cancel`, `.decline`, `.unavailable`; for a test's `willPay(...)` |
| `ESimInstall` | `.installed`, `.handedOff`, `.cancelled`, `.failed`, `.unsupported`; what `ESim.install` gives, and a test's `willInstallESim(...)` |

| Type | Members |
| --- | --- |
| `Product` | `id`, `title`, `description`, `price` (as the store shows it, `"GH₵25.00"`), `period: String?` (`"week"`, `"month"` or `"year"`; `none` for a product bought once) |
| `Purchase` | `status: PurchaseStatus`, `transaction: Transaction?`, `error: String?` |
| `Transaction` | `id`, `product`, `at: Date`, `expires: Date?` (always `none` on Android), `receipt` (a JWS from Apple, a purchase token from Google), `store` (`"appStore"`, `"googlePlay"` or `"test"`) |
| `Contact` | `name`, `phone` (the number picked) |
| `WalletPayment` | `token` (for your server to charge), `wallet` (`"applePay"`, `"googlePay"` or `"test"`), `card` (`"Visa 4242"`), `network` |
| `PayError` | `message` |

## Global functions

| Function | Does |
| --- | --- |
| `animate(style: Animation = .smooth, duration: Float = 0) { change }` | Animates the update the block makes; see [Animation](/docs/animation) |
| `random(range)` | A random value in the range |
| `gradient(from: Color, to: Color, toward: Place = .bottom) -> Color` | A color that runs from one color to another: `background: gradient(.primary, to: .gold)`; see [Gradients and material](/docs/theming#gradients-and-material) |
| `plural(count: Int, one: String, other: String, zero: String? = none) -> String` | Words for a count, in the forms the app's language has: `plural(n, one: "{n} account", other: "{n} accounts")`. See [Plurals](/docs/localization#plurals) |
| `confirm(title: String, yes: String, no: String = "Cancel", destructive: Bool = false) async -> Bool` | Asks in the phone's own dialog; `true` for `yes`. See [Ask yes or no](/docs/views#ask-yes-or-no) |
| `toast(message: String)` | A short message near the bottom of the screen that goes away by itself; a newer one replaces it. See [Toasts](/docs/views#toasts) |
| `log(message: String)` | A line for the app's log: `twila dev` shows it, every build keeps the last 100, and a crash report carries them. See [Crash reports and logs](/docs/crashes) |
| `track(event: String, props: Map<String, String> = [:])` | Hands an event to the app's `on track(event)`. See [Analytics and flags](/docs/analytics-flags) |
| `launch(screen, locale: String? = none)` | Starts an app in a test and gives a `TestApp`; only inside `test`. `locale: "fr"` starts it in that language, else English |
| `fail("reason")` | Stops the program: for bugs and impossible states |
| `expect(condition)` | Fails the test unless the condition holds, saying what each side of a comparison was; only inside `test`. See [Tests](/docs/tests#what-a-test-can-do) |
| `forAll<T>(runs: Int = 100) { x in ... }` | Runs the block on many values of `T`, and says the simplest that fails; only inside `test`. See [Try many values](/docs/tests#try-many-values) |

## TestApp

What `launch` gives a test; see [Tests](/docs/tests#what-a-test-can-do).

| Member | Does |
| --- | --- |
| `tap(label)` | Taps what shows the text |
| `enter(text, into:)` | Types into the field with that placeholder, or sets the stepper whose label starts with that text |
| `submit(field)` | Presses return on the field with that placeholder (its `submit:`) |
| `waitFor(text:, timeout: Float = 5)` | Waits for the text |
| `sees(text) -> Bool` | Whether the text shows now |
| `rightToLeft() -> Bool` | Whether the screen runs from the right, as in Arabic or Hebrew |
| `spoken() -> List<String>` | What a screen reader says on the screen showing, one item per swipe |
| `snapshot(name: String)` | Compares the screen with the one saved as `name` beside the test file in `snapshots/`; the first run saves it, `twila test --update` saves it again. See [Snapshots](/docs/tests#snapshots) |
| `refresh()` | Pulls the list showing down |
| `swipe(row, action:)` | Taps a row's swipe action |
| `swipe(label, to: Direction)` | Swipes what shows the text that way (its `on swipe`) |
| `doubleTap(label)` | Taps what shows the text twice (its `on doubleTap`) |
| `longPress(label)` | Presses and holds what shows the text (its `on longPress`) |
| `drag(label, by: Point)` | Drags what shows the text by that many points and lets go (its `on drag` and `on dragEnd`) |
| `pinch(label, scale: Float)` | Pinches what shows the text to that scale (its `on pinch`, then `on pinchEnd`) |
| `rotate(label, by: Float)` | Turns what shows the text that many degrees clockwise (its `on rotate`, then `on rotateEnd`) |
| `menu(label, action:)` | Opens the `menu:` of what shows the text and taps its button `action` |
| `goBack()`, `dismiss()` | Leaves the screen as the person would |
| `open(url)` | Opens the app with a link |
| `resize(width: Float, height: Float)` | Makes the window that size; skipped on a phone |
| `goOffline()`, `goOnline()` | Cuts the app's connection, so requests fail with status 0, then brings it back. See [Offline](/docs/tests#offline) |
| `wait(seconds: Float)` | Lets that much time pass at once: sleeps end, retries and reconnects go, cached answers age |
| `receive(text: String, from: String, event: String = "message")` | The server sends `text` on the open socket or event stream whose address starts with `from` |
| `tracked() -> List<String>` | The names the app gave `track(...)` since launch, oldest first |
| `flags(values: Map<String, Bool>)` | Sets feature flags as the app's `flags.set(...)` would |
| `biometrics(outcome: BiometricOutcome, kind: Biometry = .face)` | From now on Face ID or the fingerprint reader answers as told. See [Biometrics in tests](/docs/tests#face-id-and-fingerprints) |
| `willSignIn(provider: String, outcome: SignInOutcome = .pass, email: String = "ama@example.com", name: String = "Ama Mensah")` | From now on sign-ins with `provider` turn out as told, without a browser. See [Sign-in](/docs/sign-in#test-it) |
| `setPermission(kind: Permission, to: PermissionStatus)` | Sets a permission as if changed in Settings; the app's `on resume` runs |
| `handedOff() -> List<String>` | What the app handed to the phone, oldest first: `"called 0302000000"`, `"picked 2 images"`. See [Permissions and hand-offs](/docs/tests#permissions-and-hand-offs) |
| `setLocation(to: Location)` | Puts the phone there: `Location.current()` gives it and each `on location` showing hears it. Until then the phone can't tell where it is |
| `willPick(files: List<String>)` | What the next photo or document picker, camera or recorder gives; `[]` cancels. Without it, small sample files |
| `willScan(code: String?)` | The code the scanner reads from now on; `none`, as when a test doesn't say, closes it unread |
| `push(title: String, body: String = "", data: Map<String, String> = [:], tap: Bool = false)` | A push message comes while the app is open (its `on push`); with `tap: true` the person taps it, opening `data["link"]` through `on open(link)`. See [Push and background refresh](/docs/push#test-it) |
| `backgroundRefresh()` | The phone gives the app a moment in the background: its `on backgroundRefresh` runs to the end |
| `products(ids: List<String>)` | The store sells only these ids, each at `"$0.99"`; until then, any id asked for |
| `willBuy(outcome: PurchaseStatus)` | How each `Store.buy` turns out from now on; `.purchased` until a test says |
| `completePurchase(product: String)` | Bought outside `Store.buy`: the person owns it, and the app's `on purchase(t)` runs. See [In-app purchases](/docs/purchases#test-it) |
| `willPickContact(name: String, phone: String)` | Who the person picks the next time the app shows the contact picker; until then, they close it |
| `addEvent(title: String, starts: Date, ends: Date, allDay: Bool = false, place: String = "")` | An event in the phone's calendar, for `Calendar.events` |
| `stopHere(minutes: Float = 10)`, `leaveHere()` | The phone has stopped where `setLocation` put it, and goes: the app's `on stop(stop)` runs. See [Notice a stop](/docs/geofencing#notice-a-stop) |
| `setPlace(city: String, country: String, countryCode: String = "", name: String = "")` | What `Location.name` answers from now on |
| `scrollTo(row: Int)` | Scrolls the list showing, one with `at:`, until that item is at its top |
| `scrollToEnd()` | Scrolls the list showing to its end: its `more:` loads the next page. See [Load more](/docs/lists#load-more-at-the-end) |
| `willPay(outcome: PayOutcome = .pass, token: String = "tok_test")` | How each `Pay.request` sheet turns out from now on; a sheet a test doesn't answer is closed. See [Card payments](/docs/payments#test-it) |
| `willCheckout(returning: String?)` | Where each `Browser.checkout` page comes back to from now on; `none`, as when a test doesn't say, closes it |
| `willInstallESim(outcome: ESimInstall)` | How each `ESim.install` turns out from now on; `.installed` until a test says |
| `visit(city: String, country: String, countryCode: String = "")` | The phone arrives there: the app's `on visit(place)` runs, once it watches visits and `.locationAlways` is allowed |
| `widget(name: String, size: WidgetSize = .small) -> String` | A widget's words as the app last drew it, joined with `, `; empty before the app draws it. See [Widgets](/docs/widgets#test-it) |
| `liveActivities() -> List<String>` | The Live Activities showing, oldest first, each as `Name: words` |


**Next:** every command in [The twila CLI](/docs/cli).
