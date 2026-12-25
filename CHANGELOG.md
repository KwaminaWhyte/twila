# Changelog

Every release of Twila, newest first. During the alpha a release may change the language; each change that can break your code is listed under **Breaking**.

## 0.1.0-alpha.10 (2026-12-25)

Upgrade with `brew upgrade twila`, or run the install script again. Nothing in the language changed.

### Fixed

- **A failed Google Play build no longer prints the upload key's password.** The message showed the whole Gradle command, `TWILA_KEYSTORE_PASSWORD` included. If one of your builds failed with `--release` and its log is somewhere others can read, change the key's password.
- **Two `twila build`s at the same time no longer break each other.** They share a build folder, so one could fail, or get the other app's code. The second now waits for the first.

## 0.1.0-alpha.9 (2026-12-25)

Upgrade with `brew upgrade twila`, or run the install script again, then build your app again. Nothing in the language changed.

### Fixed

- **Changing a row after reading it** (`rows[i].done = !rows[i].done`) no longer copies the list in release code. alpha.8 fixed this for `twila test` and `twila dev`, but a release app still copied every row each time: over 20,000 rows on a Galaxy S24, 3.59 s, now 0.014 s.

## 0.1.0-alpha.8 (2026-12-25)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **`forAll` in tests** (ADR-069): `forAll<List<Int>>() { xs in expect(...) }` runs its block on 100 made-up values, your own types included. When one fails, the test says the simplest value that does: `for [13], the simplest found that fails`. See [Tests](https://twila.dev/docs/tests#try-many-values).

### Faster

- **`filter`, `map`, `count`, `sum` and the others over a list** run their closure about 5 to 8 times faster, in release and in `twila dev` (ADR-068). A tick in a 10,000-row list that counts the done ones takes a quarter of the time it did.
- **Release code that works on numbers** runs about 20 to 30 times faster: loops, arithmetic and functions that call each other hold an `Int` as the processor does (ADR-068). Code that is mostly records, texts and lists gains less.
- **Changing a field or an item of a local** (`next.x += 1`, `xs[i] = v`) no longer copies the whole value.
- **Changing a list in `state`, in an entity or shared with a closure** no longer copies the list each time (ADR-070). 20,000 `append`s to a `state` list: 736 to 9 ms; `rows[i].done = true` over 20,000 rows: 1,733 to 11 ms.
- **Sorting by an `Int`, and building lists of records,** take about a third less time.
- **Android apps are 0.23 MB smaller** (hello world, arm64: 4.01 to 3.78 MB).
- **Launch waits less:** stored state opens while the phone is still making the window, and `background` workers start with the first `background`.

### Breaking

- **A change to an item works out its indexes first, then its arguments, then makes the change** (ADR-070). It matters only when an index or an argument runs code that changes the same value.

### Fixed

- **An index that runs code runs once.** `xs[next()] += 5` called `next` twice, and `xs[next()].tags.append(5)` three times.
- **`rows.append(add())` keeps both changes** when `add` changes `rows` too, or another task does during an `await` in the arguments. The first was lost.
- **`app.wait(30)` in a test on a phone passes 30 seconds, no less.** A countdown of one-second sleeps moved on by half of it or so, since each sleep also waited for the time since the phone's last tick.
- **A test writes dates, numbers and amounts as the app it launched does:** in the phone's language and region, or in `launch(..., locale:)`. `Date.now().format()` in a test on a phone set to US English didn't match the app's.
- **The Linux packages** no longer carry macOS's `._` files among the Android and Rust sources.

## 0.1.0-alpha.7 (2026-12-22)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **The bar at the top of a screen is the system's own on iOS** (ADR-063): `leading:` and `trailing:` buttons are its buttons, in Liquid Glass on iOS 26, and the content scrolls on under it and under the status bar. A `Picker(style: .segmented)` in the bar takes the title's place, on every platform.
- **The status bar's words go light over a dark color on iOS**, as the content scrolls under them.
- **`Slider(color:)`** colors it.
- **`"{value}"` shows what's in it**: `log("{item}")` writes `Item(title: "Bread", done: false)`, and an enum case its name. It wrote "a type".
- **A debugger**, `twila dap` (ADR-066): breakpoints, stepping, the call stack, a screen's `state` and log lines, in tests and the browser preview. It pauses on a crash or a failed `expect`.
- **A Zed extension** (`editors/zed`): highlighting, everything `twila lsp` does, run buttons beside tests, and the debugger.
- **The VS Code extension** has the debugger, the Testing view and snippets, and its Run button finds `app/app.twl`.
- **Compose Multiplatform, Nitro UI and Exact in the benchmark** (Android). Twila uses the least CPU; Compose is smaller, Exact opens faster, and Twila is last at flinging on the emulator.
- **`twila dev --mac`** opens the app in a window on a Mac (ADR-067), experimental and only for development. `examples/desk.twl` (a planner) and `examples/folio.twl` (notes, folders and an editor) are laid out for it.
- **`screen`, `component` and `game` can be names** inside braces and parentheses (ADR-065): `let game = launch(Dodge())`.
- **`catch { none }`** works where an optional goes: `let n: Int? = Int.parse(text) catch { none }`.
- **Clearer errors** for a list with a missing comma, `use float`, `sheet Rates()`, `#E4572E` and `0xFF` in code, `n %= 3`, a type written `(Int) -> Bool`, `type Dog implements Named`, `1..9 =>` in a `match`, and `page.type(...)` in a test. Most come with a fix.
- **A sample file the app no longer uses** that still asks for a type you removed is a warning in `twila check`, and `twila test` skips it. It stopped both.

### Breaking

These gave a wrong answer without saying so (ADR-064).

- **`String` counts the characters a person sees**: `"👍🏽".count` is 1, it was 2. `take` goes by them too, and `split("")` gives them.
- **A `Float` too big for an `Int` traps** in `round()`, `floor()` and `ceil()`. It gave the largest `Int`.
- **A whole number too long for an `Int` is an error** (E0135).
- **`Date.parse("2026-12-04")`, and a day with no time in JSON, is that day where the phone is.** It was midnight UTC, which is the day before in the Americas. A day that doesn't exist, like 30 February, fails to parse.
- **`sees`, `tap` and `spoken` in tests pass over a view at `opacity: 0`**, as a person does.
- **`try` with a `catch` after it is an error** (E0306), with a fix. The `try` passed the failure on, so the `catch` never ran and nothing said so.
- **`Float.parse` turns down "nan" and "infinity".**
- **`5.clamp(1..<5)` is 4.**
- **A function can call itself 450 deep**, the same in `twila dev` and a release build.

### Fixed

- **`device.window()` keeps the real size after a hot reload.** A tablet's or a turned phone's layout fell back to a small phone's until the window changed size.
- **`twila test` finds an app's tests when it's given a file's full path**, as editors do. It said there were none.
- **The dev error bar's buttons can be read in the Mac window.** They were black on black.
- **`bleed: true` works on iOS in a screen without a `Screen(...)`**, so its color runs up to the top.
- **A `Picker` over an enum shows each case's name.** Every option said "an enum case".
- **What a `for` draws goes with its item.** A component in a loop kept its `state` by place, so adding, removing or sorting items gave it to another one. Items with an `id` are told apart by it, as in a `List`, and a map's by its keys.
- **A `for` over thousands of items in a view no longer closes the app.**
- **A release app is 150 KB smaller** on each phone: the layout code was in it twice.
- **A test on a phone waits for what its tap started.** `tap` could answer before an `await` in the button's block was done, so the next step sometimes saw the app too early.
- Clearer errors for a `test` inside a screen, a `catch` block that gives nothing, and two types of one name.
- **Runaway recursion shows the crash screen on phones.** It could close the app with no report.
- **Two sets, or two maps, with the same things in them are equal** whatever order they went in. `[1, 1]` given as a `Set` holds one item.
- **`json.encode` keeps every digit of a `Float`.** It kept six after the point. "Not a number" is `null`, and an entity that holds itself says so; it hung the app.
- **Crash traces in `twila dev` name every function**, not only the innermost ones.
- **No crash** in `abs()`, `clamp`, `random` and ranges at the very ends of `Int` and `Float`, sorting a list with "not a number" in it, or checking three kinds of badly broken code.
- **A screen with `leading:` or `trailing:` buttons, or a `List` with `sections:`, no longer runs again after every change** in the app. In an app with a long list, typing anywhere lagged.
- **A form taller than the phone scrolls on to the bottom edge on iOS** in a modal. It was cut off above the home indicator.
- **The bar in a modal or a sheet no longer touches the card's top edge.** It sits as far from the top as from the sides, and on iOS 26 the card's corners are as round as the system's sheets. With `bar: .transparent`, what must clear the bar needs 12 more there.

## 0.1.0-alpha.6 (2026-12-13)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **What's tapped gives under the finger** (ADR-062): a component with `on tap` shrinks a little while it's held and springs back, on both phones and the web preview. Nothing to write.

### Fixed

- **`stored state` whose type gained a field** gives the field its default. It read `none`, which crashed the code that used it, on phones updating from an older version of the app.
- **A view no longer stops part of the way on Android** when a second `animate { }` starts while it's still moving: a button's words could end up cut off.
- **Tab labels are whole on iOS** in an app that animates something as it opens.
- **What's above the tab bar stays above it on iOS** when the tabs come after the app opened, as after signing in. It sat behind the bar until the next launch.

## 0.1.0-alpha.5 (2026-12-12)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **Stops** (ADR-059): `Location.watchStops(after:)` has the phone notice when it stays somewhere, and the app's `on stop(stop)` runs as it stops and as it leaves, with the app closed too.
- **The person's own look** (ADR-060): `Appearance.setColor(.primary, light:, dark:)` and `Appearance.setMode(.dark)` change the app's theme while it runs, and are kept.
- **Maps** (ADR-061): `Map(route:)` draws a line through places and `Pin(color:)` colors a pin. Android's default map goes dark in dark mode.
- `Color.hex("#E4572E")` reads a color a server sends.
- **`Notifications.schedule(link:)`**: tapping a reminder opens the app at a link, through `on open(link)`.
- `Location.name(of:)` gives the shop or street too, as `name`.

### Fixed

- Android: reminders, secure state, place names and widgets work in a handler the phone woke the app for (`on stop`, `on region`, `on backgroundRefresh`). They did nothing there unless the app was open.
- `List(padding:)`: rows fit inside the padding on phones (they ran off the trailing edge), and section titles line up with them. Android drew the first title twice.
- `twila build ios --simulator` signs the app to run locally, so `secure stored state` is kept between launches.
- VoiceOver and TalkBack stay in a modal or sheet; before, they also read the screen it covers.
- Android: a release build may reach a server on this computer over plain `http` (`localhost`, `10.0.2.2`), as on iOS; a `Slider` takes the theme's `primary` color; `Map(radius:)` rounds the map.

## 0.1.0-alpha.4 (2026-12-12)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **A new example, [Tearaway](examples/tearaway/README.md):** a tear-off calendar you decorate, which the features below were built for.
- **Drawing and stickers** (ADR-057): `Path(points)` draws a line through points, `on rotate`, `on rotateEnd` and `on pinchEnd` join the gestures, and any border can be `dashed:`.
- The status bar's icons go light over the camera or a dark view that `bleed`s.
- **Android draws behind clear status and navigation bars** from Android 8, as Android 15 does.
- **`await confirm("Delete this plan?", yes: "Delete", destructive: true)`** asks in the phone's own dialog and gives the answer.
- **`Phone.hideKeyboard()`** puts the keyboard away.
- **`List(padding:)`** works on iOS and Android, as it did in the web preview: rows scroll through it.
- **`bleed: true`** runs a list, picture, map or camera on under the status bar and home indicator.
- **`List(at: $row)`** opens a list at a row, scrolls it there, and says which row is first.
- **Pictures** (ADR-058): `Picture.of { view }`, `Picture.crop` and `Picture.cutout`, which takes the background away. Widgets show pictures from the app's folder. `files.delete` takes a file away.
- **`CameraView()`** shows the camera inside the app's own screen, and `Camera.capture()` takes what it shows.
- **`Calendar.events(from:, to:)`** reads the phone's calendars, and `Location.name(of:)` names a place.
- **33 more icons** on Android and in the preview: weather, undo and redo, repeat, brushes, and the `circle` and `checkmark.circle.fill` that drew nothing.
- **Days and months:** `addingDays`, `addingMonths`, `startOfDay`, `week`, `Date(2026, month: 8, day: 14)`, `.format(.month)`. Also `sqrt`, `pow`, `sin`, `cos`, `Point.distance`, `Point.angle`, `list.drop` and `Text(tracking:)`.

### Fixed

- A button that closed its own screen or component and then set its own state crashed the screen.
- Android: a home screen widget drew each update under the last one, and ignored `justify:` in a `Column` or `Row` that grows.
- Android: a view with a `menu:` let no tap or drag through to its component; a view put somewhere just as its `animate` ended could stay where the animation left it; a sheet that `expands` stayed under the keyboard; a list could lose its `gap`.
- A `time.sleep`, a toast or a retry that began while another timer waited could end early, by as long as the app had sat idle.
- A `Toggle`'s knob can be seen on a very light `primary` (iOS), and `Toggle` and `Checkbox` use the app's `primary` (Android).
- iOS: an empty part of a `Stack`'s upper layer took the taps meant for what's under it.
- A child bigger than its `Stack` is placed over its edges (`place: .center` centres it), not from its top corner.
- `Share.image` and `Picture.of` draw once the pictures inside have loaded, not after a guess; on Android an `Image` keeps its `opacity:` once loaded.
- A picked file's stored path stopped working on iOS after the app updated.
- A `Location` sent to native code or as JSON was text; it's an object with its fields.
- `shadow:` looked different on the two phones, and a picture's shadow was a box on Android.

### Known

- Two-finger gestures, `CameraView` on an iPhone and the new widget pictures on iOS are tested on simulators and with fakes, not on a real phone yet.
- `Picture.cutout` on Android needs a plain background.

### Breaking

None. Apps on Android 8 to 14 now draw behind clear system bars, as Android 15 already did.

## 0.1.0-alpha.3 (2026-12-11)

Upgrade with `brew upgrade twila`, or run the install script again.

### New

- **Bluetooth Low Energy** with no Swift or Kotlin: `Bluetooth.scan`, `connect`, `read`, `write` and `subscribe`, with `on found(device)` and `on reading(r)`, and a `BluetoothError` for each way it fails. `[permissions] bluetooth = "..."` in `twila.toml` writes what each platform asks for. Tests fake the radio with `app.willFind(...)` and `setCharacteristic`. See [examples/pulse](examples/pulse/app/app.twl) and ADR-056.
- **Dodge** is a fuller demo: finger steering, coins, a store that sells ships, and a small game inside the menu.

### Faster and lighter (measured on a Galaxy S24)

- A chat app drew two frames for every new message; now one. Chat CPU went from 1.73-1.80 % of a core to 1.32-1.38 %, about 11 % less than Flutter.
- Games: a round starts in 4-6 ms instead of 35 ms, games share their shaders and images, a covered game gives back its buffers, and the GPU device is let go 10 s after the last game leaves the screen. Dodge in play went from 145 to 128 MB.
- Flinging a long list: 0.11-0.22 % late frames on the phone, level with React Native.

### Fixed

- `Canvas(...)` showed nothing: an embedded game was dropped without an error.
- A game under a pushed screen kept running; it now pauses and picks up where it was (Android).
- Each canvas made its own GPU device; they share one.
- Particle bursts that came between two frames were lost.

### Known

- Dodge uses 128 MB in play against a 60 MB goal. On a 1080x2340 screen even a plain counter app uses 64.5 MB, so the goal is judged on the low-end phone, which is still to run.
- Bluetooth's scan is proven on a phone; connect, read and subscribe are tested with fakes only, for want of a gadget that takes connections. iOS Bluetooth hasn't met a real radio.

### Breaking

None.

## 0.1.0-alpha.2 (2026-12-10)

Upgrade with `brew upgrade twila`, or run the install script again.

### Language

- **Loops with two names:** `for i, item in items { }` gives each place and item; `for key, value in map { }` walks a map. `for _ in 1...3 { }` when you don't need the name.
- **`if let` with a pattern:** `if let .loaded(user) = state { }` checks one case without a whole `match`.
- **`throw`:** `throw .taken` fails a function with your own error, in any function marked `! YourError`.
- **List functions:** `min(by:)`, `max(by:)`, `indexOf`, `flatMap`, `reduce`, `unique`, `toSet`, and `Set.toList()`.
- `expect` and `==` work with `none`, `[]` and `.case` on either side.
- `Notifications.schedule` takes `every: .hour`, `.day` or `.week`.

### Tools

- `twila dev`: a save that doesn't build shows its error in a small box at the bottom of the app. Show expands it; Dismiss hides it, unless the error stops the app.
- An app that crashes shows Something went wrong, with Try again and Go back.
- Every command has `--help`, and `twila help <command>` says the same. A mistyped command or flag gets a did-you-mean.
- Errors name Twila's way for dozens of habits from other languages (`raise`, `for (i, x)`, `fold`, `maxBy`, `||` as a fallback and more), most with a fix.
- A test tap that finds nothing lists what's on screen to tap.
- Hover in the editor shows a declaration's type.
- `twila mcp` names a mistyped tool or argument instead of ignoring it.

### Apps

- Charts on phones draw a base line, and say No data yet when empty.
- Screen readers announce error and warning banners.
- `Progress(label:)` and `Widget(title:, description:)` are translated.
- The web preview has dark mode colors.
- Fixed: `Set.remove` crashed; an empty list's `Money` sum; `Money` compared with `<`; an Android title sliding under a bar button.
- New examples: gallery, habit tracker and quiz.

### Breaking

None.

## 0.1.0-alpha.1 (2026-12-09)

The first alpha. Twila is one language for native Android and iOS apps and games. It's built for most of the world's phones: cheap ones with little RAM, on networks that come and go, where data costs real money.

This is an alpha for people who like to build early and tell us what broke.

### Install

On macOS (Apple silicon or Intel) or Linux (x86_64 or arm64):

```sh
brew install kwaminawhyte/twila/twila
```

or

```sh
curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh
```

Tarballs and `SHA256SUMS` are on the [release page](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.1). Windows isn't supported; use WSL.

### What you can do

- **Write an app in `.twl` files** and see it as real native views: UIKit on iPhone, Android Views on Android. No JavaScript, no WebView.
- **Run it everywhere while you work.** `twila dev --web`, `--android` and `--ios` with hot reload that keeps state. `twila run --headless` for a screen-less run.
- **Test it like a person would.** `test` blocks tap, type and swipe on a headless host in milliseconds, and `twila test --android` and `--ios` run the same tests on phones. `twila drive` drives a running app from the shell.
- **Build for the stores.** `twila build android` makes APKs per ABI or an App Bundle with a size report. `twila build ios` makes a signed `.ipa`, with App Store export and upload.
- **Talk to the world, offline first.** HTTP clients with retries and token refresh, uploads and downloads, sockets and server-sent events that reconnect, writes queued while offline, cached answers, `stored state` and `stored entity` records in SQLite with migrations.
- **Use the phone.** Location and geofences, photo and document pickers, the camera, QR scanning, audio, push notifications, background refresh, the clipboard, contacts, the calendar, haptics, sharing, biometrics, secure storage, sign-in with Apple, Google or any OpenID Connect provider, in-app purchases, card payments, Apple Pay and Google Pay, eSIMs, home screen widgets and Live Activities.
- **Make games.** A `game` with sprites, shapes, particles, timers, touch and tilt on a GPU canvas, in the same language and the same app as your screens.
- **Ship and keep shipping.** Environments and build-time secrets, crash reports that point at `.twl` lines, analytics and feature-flag hooks, a package manager with `twila.lock`, and signed over-the-air updates with channels, rollouts and rollback.
- **Read errors that teach.** Every error has a code, says what happened and how to fix it, and most offer a fix: `twila fix` applies them, `twila explain E0204` explains one. Errors know words from SwiftUI, Compose, Flutter, React and TypeScript and say Twila's way.
- **Work with an AI agent.** `twila mcp` (an MCP server with 48 tools), `twila docs --llm` (the whole reference in about 21,000 tokens), `twila check --json`, and `twila new`, which writes an app with an `AGENTS.md`.
- **Edit with help.** `twila lsp` and a VS Code extension: errors as you type, quick fixes, completion, hover, go to definition, rename and formatting.

### What isn't done

- **Benchmarks are partial.** The chat benchmark has run on a Galaxy S24 and an iPhone 17. The full comparison against React Native, Flutter and the rest, on a low-end phone, is in [bench/results/scorecard.md](bench/results/scorecard.md) as it lands. Treat the README's numbers as goals until the scorecard says otherwise.
- **Some exit checks still need a phone run:** the Pixel 8a run for Phase 4, a TestFlight upload, the game performance run on a low-end phone, and widget screenshots on a home screen.
- **No debugger** in VS Code yet. `twila crashes` reads Android phones only; iPhone crash reports come through `on crash` or Xcode.
- **One template.** `twila new` writes one two-screen app; templates for tabs, games, offline-first, auth and chat come later.
- **Release signing on Android is by hand.** `twila build android` signs with a debug key; sign with your own key before uploading (see the Android guide).
- **The agent eval suite** that measures how often an agent's first try compiles isn't published yet.

### Licence

Twila is dual-licensed under MIT OR Apache-2.0.

### Breaking

- The project was called Kente. It's now Twila (ADR-053): files are `.twl`, the CLI is `twila`, the manifest is `twila.toml`. Rename `.kn` files to `.twl` and `kente.toml` to `twila.toml`.
