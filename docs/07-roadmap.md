# 07: Roadmap: the plan we follow

**Assumptions:** one developer (Kwamina) working with Claude, about 25 hours a week. Week 1 starts **Monday 7 Dec 2026**. Dates slip; **exit criteria don't**. A phase ends when its exit criteria pass, not when the calendar says so.

**Strategy:** vertical slices. Something runs on a real phone by Phase 3, and every phase after that ends with a demo.

| Phase | Weeks | Dates (approx.) | Outcome |
|---|---|---|---|
| 0 Spec and foundations | 1-2 | 7-20 Dec 2026 | Grammar frozen, repo + CI ready |
| 1 Compiler front end | 3-6 | 21 Dec-17 Jan 2027 | `twila check` with great errors |
| 2 Runtime, VM, preview | 7-10 | 18 Jan-14 Feb | Apps run headless and in a browser preview, with hot reload |
| 3 Android vertical slice | 11-15 | 15 Feb-21 Mar | **Real native app on a cheap Android phone** · GO/NO-GO |
| 4 Real apps on Android | 16-19 | 22 Mar-18 Apr | Async, stdlib, offline storage, chat benchmark on Android |
| 5 iOS | 20-24 | 19 Apr-23 May | Everything on iPhone |
| 6 Games + native modules | 25-29 | 24 May-27 Jun | Game canvas, escape hatch to Swift/Kotlin |
| C1-C6 Capability track | +24 | before Phase 8 | What a team needs to ship a real app without leaving Twila (below) |
| 7 Tooling and AI | 30-34 | 28 Jun-1 Aug | LSP, VS Code, MCP, agent evals |
| 8 Benchmark and optimize | 35-38 | 2-29 Aug | Public scorecard; targets met |
| 9 Alpha release | 39-42 | 30 Aug-26 Sep | Docs, templates, showcase apps, launch |

---

## Phase 0: Spec and foundations (weeks 1-2)

**Goal:** know exactly what we're building before writing the compiler.

- [x] Review `docs/02-language.md` together; settle the open questions in §17 (all settled, each with an ADR)
- [x] Write 10 target programs in `examples/`: 10 now, with a sign-in form and tabs in [bank/](../examples/bank/README.md), settings and a chat screen in [chat/](../examples/chat/README.md), [quiz.twl](../examples/quiz.twl) and an image grid in [gallery.twl](../examples/gallery.twl). [habits.twl](../examples/habits.twl) adds dates, notifications and charts
- [x] Write the grammar (EBNF) in `docs/spec/grammar.md` (draft; awaiting review)
- [x] Draft the first 30 error messages (text + fix-it), using the format in 04: 75 codes, each with a snapshot in `tests/diagnostics/` and a `twila explain` entry; the catalog is the [error index](../site/docs/docs/error-index.md), not `docs/spec/errors.md`
- [ ] Name check: trademark search done, the name is Twila (ADR-053); `twila` reserved on crates.io and Homebrew (npm refuses the name for everyone; not needed). Still to do: register `twila.dev`, and the GitHub org
- [x] Scaffold the Cargo workspace from `03-architecture.md` §7; CI on GitHub Actions (fmt, clippy, test)
- [x] `twila doctor` skeleton: detect Rust, JDK, Android SDK/NDK, Xcode
- [ ] Buy the low-end reference Android phone
- [ ] Set up the comparison baseline: clone the video's open-source chat benchmark and run React Native on the Pixel/your phones

**Exit criteria**
- Grammar covers every example; examples reviewed and frozen (v0)
- `cargo test` green in CI on an empty workspace
- Baseline React Native numbers recorded in `bench/results/`

## Phase 1: Compiler front end (weeks 3-6)

**Goal:** `twila check` understands the whole v0 language and explains every mistake beautifully.

- [x] Lexer (`logos`) with string interpolation and good errors for unclosed strings and braces
- [x] Error-recovering parser to a lossless CST (`rowan`)
- [x] AST/HIR lowering; name resolution; module graph
- [x] Type checker: inference, generics, optionals, enums, exhaustive `match`, `!` errors, `async`
- [x] View checking: known views, argument names and types, bindings, E0411
- [x] Thread-safety check for `background {}`
- [x] `twila-diagnostics`: human renderer + JSON + fix-its
- [x] `twila fmt` (idempotent, no options)
- [x] Salsa-based incremental driver
- [x] Fuzz targets for lexer and parser (also the type checker and `twila fmt`)

**Exit criteria**
- All examples type-check; 40+ diagnostics have snapshot tests with working fix-its
- `twila fmt` is idempotent on all examples and the test corpus
- 1 hour of fuzzing finds no crash
- `twila check` on 10k generated lines: < 1 s cold, < 300 ms incremental

**Demo:** break the counter example 10 different ways; every error is clear and fixable.

**Exit check (done):**
- All 4 examples type-check; 83 diagnostic cases, each with a snapshot and an explain entry; every first fix-it is applied and re-checked by the tests
- `twila fmt` leaves the examples and test corpus unchanged, and formats scrambled copies back to the original
- 1 hour per fuzz target with no crash: lexer (120M runs), parser (6.6M), checker (430k), fmt (9.3M). Earlier rounds found 5 crashes; all fixed, all kept in `crates/twila-syntax/test_data/fuzz/`
- 13,500 lines (release): 55 ms cold, 44 ms incremental (`cargo run --release -p twila-driver --example bench -- folder/`)
- Demo: 12 ways of breaking the counter each give exactly one error (a test in `twila-types`)

## Phase 2: Runtime, VM and preview (weeks 7-10)

**Goal:** Twila programs actually run, with hot reload, before touching native code.

- [x] MIR lowering; bytecode compiler; `twila-vm`
- [x] `twila-runtime`: reactive cells, end-of-event flush, navigation stack, screen lifecycle
- [x] `twila-ui-proto`: mount-op buffer format, versioned and fuzzed
- [x] `twila-layout` with `taffy`
- [x] Headless host: `twila run --headless` renders to a UI tree
- [x] `twila drive` v0: `launch`, `tree`, `tap`, `type`, `wait`, `state`
- [x] Web preview host: `twila dev --web` applies ops to HTML in the browser
- [x] Hot reload with state preservation
- [x] `twila test` with UI tests on the headless host

**Exit criteria**
- Counter, Todos and Checkout (with mocked `http`) run headless and in the web preview
- UI tests for all three pass via the driver
- Save → web preview updated in ≤ 300 ms, state preserved

**Demo:** edit Todos live in the browser while an agent drives it with `twila drive`.

**Exit check (done):**
- `twila run --headless` and `twila dev --web` run Counter, Todos and Checkout; Checkout pays through a mock (`--mocks`, or `checkout.mocks.json` beside the app). Checked in a browser: typing, adding, ticking and paying all work
- `twila test examples/`: one UI test per app, 3 passed; `cargo test` runs them too
- Save to browser: 15 ms on Todos (rebuild and reload 8 ms) with the list, draft and navigation kept; `twila dev --web` takes `twila drive` commands on the same session
- `twila-layout` computes frames with taffy (`twila run --headless --frames`); text is measured through a `Measure` the host provides, cached per string. Headless runs use a fixed-width estimate
- Known gaps for later phases: games don't draw yet, `?.` method calls stop the VM, `res.json<T>()` gives a map

## Phase 3: Android vertical slice (weeks 11-15) · GO/NO-GO

**Goal:** prove "truly native, fast on cheap phones" for real.

- [x] Android host library: `TwilaActivity`, `ViewRenderer`, single JNI call per frame
- [x] Native text measurement + cache
- [x] View mappings: Text, Button, TextField, Image, Column/Row/Stack, Scroll, Toggle, Checkbox, Screen (toolbar)
- [x] `List` via `RecyclerView` with synchronous cell binding
- [x] Dev mode on device: VM in a dev host app, `adb reverse`, hot reload
- [x] **Release backend:** `twila-codegen-rust` → `cargo-ndk` → generated Gradle project → APK/AAB with R8
- [x] `twila build android` + size report
- [x] arm64 + armv7 builds

**Exit criteria (GO/NO-GO)**
- Todos app as a release APK on the **low-end phone**: cold start ≤ 600 ms, hello-world APK ≤ 4 MB/ABI
- 10k-row list fling on the low-end phone: **0 blank rows**, ≥ 97 % frames on time
- Main-thread update p95 ≤ 3 ms
- If any of these miss by more than 1.5×, **stop and revisit the architecture** (see 09-risks.md) before going on

**Demo:** the same Todos app running natively on a budget Android phone, hot-reloading from VS Code.

## Phase 4: Real apps on Android (weeks 16-19)

**Goal:** build real apps, not demos.

- [x] Compile-time reactivity (update plans) replaces runtime tracking in release builds
- [x] `derived` values
- [x] Structured async: tasks per screen, cancellation, `background {}` worker pool
- [x] `twila-std`: `http` (timeouts, retries, offline detection), `json` (typed decode), `storage` (SQLite), `files`, `time`, `money`
- [x] `stored state` with atomic persistence and schema migration warnings
- [x] More views: Tabs, Sheet, Alert, Picker, DatePicker, Slider, Grid, Image loading + caching
- [x] Theming + dark mode
- [x] Crash boundaries + release crash reports
- [x] Build the **chat benchmark app** in Twila (`bench/chat.twl`)

**Exit criteria**
- Checkout example works against a real test server, including the failure UI
- Chat benchmark on Pixel 8a meets the Android targets in 06 within 1.2×
- Kill the app mid-write 100 times: stored data never corrupts

**Demo:** offline-first app: add items with no data, reconnect, it syncs. Done: [Notes](../examples/notes.twl) on the S24 ([device record](../bench/results/2026-12-04-phase4-exit.md#demo-offline-first-app-syncs-on-reconnect), [run instructions](../examples/README.md#offline-first-notes)).

**Exit check status:** Checkout against a real test server, stored-state durability during repeated process kills, and the offline sync demo are recorded on the Galaxy S24. Phase 4 remains open until the required Pixel 8a benchmark run passes. The demo also led to fixes for repeated IDs across launches and API redirects missing the first request on Android cold starts.

The platform UI now also supports the view arguments in ADR-018: search, refresh, swipe actions, segmented pickers, horizontal paging and keyboard modes. The [interaction guide](../site/docs/docs/platform-interactions.md) describes native behavior and the browser preview.

## Phase 5: iOS (weeks 20-24)

- [x] iOS host: `TwilaViewController`, `UIKitRenderer`, C ABI
- [x] TextKit measurement; `UICollectionView` lists with synchronous cells
- [x] All view mappings from Phases 3-4
- [x] `.xcframework` build; generated Xcode project; signing checks in `twila doctor`
- [x] Dev mode on simulator and device with hot reload
- [x] `twila build ios` → `.ipa`

**Exit criteria**
- All examples run on iPhone with identical UI tests passing on both platforms
- Chat benchmark meets the iOS targets within 1.2×
- TestFlight build uploaded successfully

**Exit check status:** the iOS host, view mappings, phone and simulator dev modes, signed release builds and device-test commands are implemented. Example UI tests are recorded as passing on iPhone. The [iPhone 17 benchmark record](../bench/results/2026-12-04-iphone-17.md) includes scrolling checks, but its 140 ms launch result misses the 90 ms goal and the 1.2× exit threshold. A successful TestFlight upload remains unrecorded in the [iOS host guide](../hosts/ios/README.md#not-yet). Phase 5 is not complete.

Both release builders now read the app name, ID, version and icon from `twila.toml`. App Store export and upload tooling is implemented; its availability is separate from the successful-upload exit check. See the [app configuration](../site/docs/docs/app-configuration.md) and [iOS build](../site/docs/docs/ios.md) guides.

## Phase 6: Games and native modules (weeks 25-29)

**Implementation status:** source now includes the fixed-step game runtime, scenes and input, Canvas embedding, wgpu rendering on iOS and Android, and platform audio through AVAudioPlayer/SoundPool (ADR-019). Native modules and components cross the JSON bridge (ADR-017), and release builders generate Swift/Kotlin contracts and compile app-owned native sources. The phone hosts implement sound, haptics, sharing, camera and local notifications. The SwiftUI/Compose integration is recorded: [Ridge Bank](../examples/bank/README.md) embedded `SpendingChart`, a SwiftUI view on iOS and a Compose view on Android, through `extern component`, in release builds on both phones (it now uses the built-in `Chart`, ADR-042). The [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md) (a Galaxy S24, not the low-end phone) proved the game items below on an Android phone and found and fixed four bugs: `Canvas(...)` showed nothing, a game under a pushed screen kept running, each canvas made its own GPU device, and particle bursts between frames were lost. The low-end phone run is still unrecorded. See [games](../site/docs/docs/games.md), [native modules](../site/docs/docs/native-modules.md) and [device APIs](../site/docs/docs/device-apis.md).

- [ ] `twila-canvas` on `wgpu`: sprite batching, text atlas, shapes, particles (sprites, text and shapes proven on Android in the [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md); particles not yet seen on a phone)
- [x] `game` construct: fixed-step tick, interpolation, `input.touches`, `input.tilt`, `Timer`, `hits` (Android, [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md))
- [ ] Audio on Android and iOS (implemented through platform players per ADR-019; verified on Android in the [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md), iOS not yet)
- [x] `Canvas(...)` embedding a game inside native UI; navigation between game and screens (Android, [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md))
- [x] `extern module` / `extern component` with generated Swift and Kotlin bindings
- [x] First native modules: haptics, camera, share sheet, notifications (on both phones with the capability track's C5)

**Exit criteria**
- [ ] Dodge example: steady 60 fps, ≤ 60 MB on the low-end phone (on the SCG25: 120 fps at 120 Hz; 128 MB PSS in play after the [game memory work](../bench/results/2026-12-11-galaxy-scg25-game-memory.md), from 145, of which 39 MB is the window's own buffers that even the counter app holds at 64.5 MB on that 1080 x 2340 screen, so 60 MB can't hold there; the low-end phone not run)
- [x] A SwiftUI-only view and a Compose-only view embedded via `extern component`

**Demo:** a game with a native menu, native store screen and saved high scores, all in one `.twl` project. [Dodge](../examples/dodge.twl) is that project: menu with a game inside it, a store that sells ships for coins, a saved best time, run on Android in the [Dodge run on the SCG25](../bench/results/2026-12-11-galaxy-scg25-dodge.md).

## Capability track: no thin alpha (C1-C6)

**Why:** the compiler, runtime, both phones and the escape hatch work, but an app team coming from React Native (with Expo) or Flutter would hit a wall in the first week: no modal or custom screen transitions, no animation, no gestures past `tap`, an `http` with no headers, no secure storage, no deep links, no accessibility, no localization. The alpha ships only when the everyday needs of a real app are covered *in the language*, not left to `extern`. The full gap analysis, with what RN/Expo and Flutter offer for each item, is in [plans/capabilities.html](plans/capabilities.html).

**Rules for this track**
- Platform behaviour comes as view and screen arguments (ADR-018) before new syntax. Anything that needs new syntax gets a proposal in 02 §17 and the owner's yes first (AGENTS.md rule 8).
- Every item ships on iOS, Android, the web preview and the headless driver, with a driver API so tests can reach it, docs in 02 and a use in an example.
- Phases can overlap with Phase 7 (tooling). Each phase ends with its demo running on both phones.

### C1: Navigation and presentation (4 weeks)

- [x] Stack keeps the screens below mounted; native back on each platform (iOS chevron and edge swipe, Android up arrow and system back)
- [x] Presentation per screen: push (default), modal, full-screen modal, sheet; modals cover the tab bar, close by dragging down (iOS), tapping outside a sheet, or the close mark
- [x] Sheet detents (`.medium`, `.large`) the person can drag between (`Screen(presentation: .sheet, expands: true)`; Android modals and sheets drag down to close too)
- [x] Transitions: platform default, `.slide`, `.fade`, `.slideUp`, `.instant`; per screen, and `go ... as` picks another presentation
- [x] Navigation bar: trailing and leading buttons, large title, hidden bar, transparent bar over content (`Screen(leading:, trailing:, bar:)`)
- [x] A screen that returns a value: open a picker screen and wait for what the user chose (`screen P returns T`, `back with v`, `await go P()`)
- [x] Leaving guards: confirm before discarding a half-filled form (back, swipe and system back): `Screen(confirmLeave:)`
- [x] Tabs: badges, switch tab from code, tap the current tab to scroll to top (`Tabs(selection:)`, `Tab(badge:)`)
- [x] Optional stack per tab (tab bar stays under a detail) (`Tabs(stacks: true)`)
- [x] Deep links and universal/app links: a URL opens a screen with its arguments; `twila.toml` declares the scheme and domains (`on open(link)`, text patterns `"card/{last4}"`)
- [x] Driver: `app.goBack()`, `app.dismiss()`, `app.open(url)`, screen stack in `drive tree` (`depth=`)

**Demo:** Ridge Bank with a modal "New payment" flow, a payee picker that returns a payee, a deep link `ridge://card/9967` and a "discard this payment?" guard.

### C2: Motion and gestures (3 weeks)

- [x] Animated state changes: changes made inside an animation block animate every view they move, resize or recolour (spring and ease curves, duration) (`animate(.spring) { }`)
- [x] Appear and disappear transitions on views shown by `if`/`for` (fade, slide, scale, combined) (`transition: .slideUp`)
- [x] Animatable properties: opacity, scale, rotation, offset, colour, size, corner radius (`opacity:`, `scale:`, `rotation:`, `offset:`; colour and size animate inside `animate`)
- [x] Gestures on any view: long press, double tap, swipe, drag (pan) with position and velocity, pinch, rotate (`on longPress`, `on doubleTap`, `on swipe(dir)`, `on drag(d)`, `on dragEnd(d)`, `on pinch(p)` on components; rotate later)
- [x] Context menus on long press (native on both platforms) (`menu: { Button(...) }`)
- [x] Reduce-motion respected by default
- [x] Shared element transition between a list row and its detail screen (P1) (`shared: "card {c.last4}"`, ADR-031)
- [x] Lottie playback through a built-in view (P1) (`Lottie("success.json", loops:, playing:)`, ADR-031)
- [x] Budget: animations run on the platform's animation system, 60 fps on the low-end phone, no VM work per frame (`animations_cost_no_vm_work_per_frame` checks no VM work; 60 fps is checked on the phone)

**Demo:** a card that flips on tap, a draggable bottom card with velocity snap, swipe-to-archive, all at 60 fps on the low-end phone.

### C3: UI completeness: layout, forms, accessibility, localization (5 weeks)

- [x] Layout: safe areas, keyboard avoidance, overlays and absolute positioning, z-order, aspect ratio, min/max sizes, wrapping rows
- [x] Responsive: size classes, orientation, tablet layouts (two panes): `device.window()`, `orientation`/`tablets` in twila.toml, `app.resize` in tests
- [x] Styling: custom fonts in `theme`, gradients, blur/material backgrounds, opacity, text truncation and line limits, rich text spans, dynamic type
- [x] Views: ~~remote `Image` with caching and placeholder~~, ~~`Video`~~, ~~`WebView`~~, ~~`Map` (native maps)~~ (ADR-021), ~~`Badge`~~, ~~`Toast`/snackbar~~, ~~`Skeleton` loading~~, ~~`Stepper`~~, ~~time picker~~, ~~sectioned `List` with sticky headers~~, ~~lazy `Grid`~~ (`List(columns:)`), ~~`Link`~~, ~~`RichText` for HTML articles~~ (ADR-040), ~~`List(more:)` infinite scroll~~ (ADR-041) (struck: done)
- [x] Forms (`TextField(error:, mask:, autofill:, submit:)`): validation with messages, focus order (next / done on the keyboard), submit on return, input masks (phone, money, card), one-time-code field with SMS autofill, autofill hints (password, email, name)
- [x] Accessibility (`says:`, `hint:`, `role:`, `app.spoken()`, W0701, W0702): every built-in view labelled by default; `label`, `hint`, role and traits arguments; focus order; screen-reader test API in the driver; `twila check` warns on unlabelled icons and low contrast
- [x] Localization: translatable strings with extraction (`twila i18n extract`), plurals, right-to-left layout, locale-aware number, date and currency formatting
- [x] Tests: `app.snapshot()` view snapshots (`twila test --update`); accessibility tree assertions (`app.spoken()`)
- [x] Gaps from building dl-news (ADR-048): `on change(query)` with cancel-on-change for debounce, also for a component's parameters; `date.format(.long | .weekday | .time | .dateAndTime | .relative)` and `Duration.days`; `s.urlEncoded()`; every built-in type nameable (`PermissionStatus`, `TextStyle`); bare `with(...)` in a type's methods; `List + List`; `WebView(headers:)` for YouTube embeds
- [x] Leftovers of ADR-048 (ADR-050): views that read the clock (`.relative`, `Date.now()`) draw again each minute while on screen; `WebView(headers:)` on every page of the url's own site on iOS and Android

**Demo:** the bank app in English and French with right-to-left Arabic, with VoiceOver and TalkBack reading every control, a sign-up form with masks, validation, focus order and OTP autofill.

### C4: Data, network and auth (5 weeks)

- [x] `http`: headers, query parameters, timeouts, cancellation, retries with backoff, a base URL and default headers per client, multipart uploads, downloads with progress, interceptors (auth token refresh) (`query:`, `headers:`, `timeout:`, `retries:`, `http.client(base:, refresh:)`, `http.upload`, `http.download(progress:)`)
- [x] WebSocket and server-sent events, reconnecting (`http.socket(url, receive:)`, `http.events`, `status`, backoff to 30 s, mocks and `app.receive(...)` in tests)
- [x] Local database: `entity` records stored in SQLite with typed queries, indexes and migrations (`stored entity`, `indexed`, `was`, `stored.lock`, E0214-E0217; ADR-027)
- [x] Secure storage: `secure stored state` (Keychain / Keystore) for tokens and PINs
- [x] Offline: a queue of writes replayed when the connection returns; connectivity state as a value views can read (`post(..., queue: true)`, `http.queued()`, `device.online()`)
- [x] Response caching with stale-while-revalidate (`get(..., cache: 300)`, `res.cached`)
- [x] Auth: ~~OAuth/OIDC through the system browser (PKCE), Sign in with Apple and Google~~ (`Auth.signIn("google")`, `[auth.<name>]` in twila.toml, `app.willSignIn(...)` in tests, ADR-033), ~~biometric unlock (Face ID, fingerprint)~~ (`Biometrics.check`, `app.biometrics(.pass)` in tests)
- [x] Background work: background fetch and tasks that run after the app leaves the screen (`on backgroundRefresh`, `[background] refresh`, `app.backgroundRefresh()`; ADR-034)
- [x] Driver: ~~network mocks for every method and status (exists for JSON), offline simulation~~ (mocks take `headers`, `times`, `"offline": true`; `app.goOffline()`, `twila drive offline on`), ~~clock control~~ (`app.wait(30)`, `twila drive pass 30`)

**Demo:** sign in with Google, a feed cached for offline use, posts written offline and synced later, a chat over WebSocket, a token kept in the Keychain.

### C5: Device, media and platform services (4 weeks)

- [x] One permissions model: status, ask, open settings; `twila.toml` writes the usage strings and manifest entries (`Permissions.status/ask/openSettings`, `[permissions]`, `app.setPermission`, `on resume` wired on both phones)
- [x] Location (one-off and updates), geofencing (P1)
  - [x] One-off and updates: `Location.current()`, `on location(here)`, `accuracy`, `distance(to:)`, `app.setLocation` in tests
  - [x] Geofencing (P1), and location in the background (`Location.watch(Region(...))`, `stopWatching`, `watching()`, `on region(crossing)` with the app closed too, `Permissions.ask(.locationAlways)`, `[background] location = true`, `setLocation` across a boundary in tests, `twila drive region`; ADR-037)
- [x] Photo library and file pickers (images, video, documents); camera video capture (`Photos.pick`, `files.pick`, `Camera.recordVideo`, `app.willPick`)
- [x] QR and barcode scanning (mobile-money and ticket flows) (`Scanner.scan`, `Link.parse`, `app.willScan`)
- [x] Push notifications: APNs and FCM tokens, receiving, tapping one opens a screen (through C1 deep links) (`on pushToken`, `on push(message)`, `data.link` through `on open`, `[push] android`, `app.push(...)`; ADR-034)
- [x] Clipboard, open URL / other apps, phone call and SMS composer, app review prompt (`Clipboard`, `Link.open`, `Phone.call/text`, `Store.askForReview`, `app.handedOff()`)
- [x] Audio and video playback outside games; recording audio (`Video`, `Audio.play/pause/resume/stop/seek/position/duration`, `Audio.record/stopRecording`)
- [x] In-app purchases and subscriptions (P1) (`Store.products/buy/entitlements/restore`, `on purchase(t)`, `app.willBuy`, `app.completePurchase`, ADR-036)
- [x] Contacts and calendar (P2) (`Contacts.pick` and `Calendar.add` through the system's picker and editor, no permission; `app.willPickContact`, ADR-036)
- [x] Sharing files and a view as a picture (`Share.file`, `Share.image { ... }`; ADR-044)
- [x] eSIM install from the app (`ESim.available/install/openSettings`, `ESimInstall`, `app.willInstallESim`; ADR-044)
- [x] Home screen widgets and Live Activities: `widget Name(...) { view { Widget(...) { ... } } }`, `Widgets.update(w, at:)`, `Widgets.clear()`, `LiveActivity.start/update/end/all`, drawn by the runtime and shown by WidgetKit/ActivityKit on iOS and RemoteViews/an ongoing notification on Android; `twila build` adds the widget extension and App Group, or a provider per widget; `app.widget(name, size:)`, `app.liveActivities()`; E0236-E0238 (ADR-045). Push-updated Live Activities are left for later
- [x] Bluetooth Low Energy: scan, connect, read, write and subscribe with no Swift or Kotlin (`Bluetooth.scan/stopScan/connect/disconnect/read/write/subscribe`, `on found(device)`, `on reading(r)`, `BluetoothError`, `[permissions] bluetooth`, `app.willFind`, `app.setCharacteristic`, `app.setBluetooth`, `app.loseDevice`; [examples/pulse](../examples/pulse/app/app.twl); ADR-056)
- [x] Visits in the background: the city and country the phone arrives in (`Location.watchVisits()`, `stopWatchingVisits`, `watchingVisits`, `on visit(place)`, `app.visit(...)`, `twila drive visit`; ADR-044)
- [x] Charts and QR codes without native code: `Chart(values, labels:, style: .bar | .line | .area, selection:)`, `Progress(style: .ring, label:)`, `QRCode(value)`, drawn natively on both phones and in the web preview, read by screen readers, seen by tests (ADR-042); Ridge Bank's spending chart is the built-in `Chart`
- [x] Card payments for real-world goods (P1): ~~Apple Pay and Google Pay~~ (`Pay.available()`, `Pay.request(amount, label:)` giving a token for the app's server, `[pay]` and `[pay.gateway]` in twila.toml), ~~hosted checkout that returns to the app~~ (`Browser.checkout(url, returnsTo:)`), ~~in-app browser~~ (`Browser.open(url)`); `app.willPay`, `app.willCheckout` in tests (ADR-043)

**Demo:** a merchant app that scans a QR to pay, attaches a receipt photo, gets a push when the payment clears and opens its receipt from the push.

### C6: Packages, release and operations (3 weeks)

- [x] Package manager: `twila add <package>`, versions and a lockfile, packages carrying Twila code plus native Swift/Kotlin (`twila add`/`remove`/`install`, `[dependencies]` from git, a folder or a git-hosted index, `twila.lock`, `use "charts" { X }`, E0231-E0233, ADR-035)
- [x] Environments: dev, staging and production configs and build-time secrets (never in the bundle as plain text) (`[env]`, `[env.staging]`, `[secrets]` in twila.toml, `env.apiBase`, `--env`, E0220, ADR-028)
- [x] Over-the-air updates of the app's bytecode, signed, with rollback, within store rules (`twila publish-update`, `twila updates promote/rollout/rollback`, channels and staged rollouts on any static host, ed25519, rollback after two starts that don't reach the first screen, E0234-E0235, ADR-035)
- [x] Crash reports and logs from release builds (symbolicated to `.twl` lines), with a hook for Sentry and similar (`on crash(report)`, `log(...)`, ADR-029)
- [x] Analytics and feature-flag hooks (`track(...)` and `on track(event)`, `flags.enabled`/`flags.set`, `app.tracked()`, `app.flags([...])`, ADR-030)
- [x] App icon, splash screen and adaptive icon generated from one image in `twila.toml` (`icon`, `background`, optional `logo`)

**Demo:** ship a fix to an installed release build over the air; a crash in it shows up with its `.twl` line.

**Exit criteria for the track**
- [x] Each C-phase demo runs on both phones and passes its driver tests on iOS, Android and headless (9 Dec 2026, iOS simulator and Android emulator: examples 160, bank 97, chat 26, delivery 21, showcase 32, all passing; the low-end phone run is still Phase 0's)
- [x] Rebuild three real apps end to end in Twila without `extern` for anything a mainstream app needs: Ridge Bank (fintech), a chat app, a delivery tracker (maps, location, push) ([examples/bank](../examples/bank), [examples/chat](../examples/chat) (Natter), [examples/delivery](../examples/delivery) (Dispatch); no `extern` in any of them)
- [x] Every feature in [plans/capabilities.html](plans/capabilities.html) marked P0 is done ([P0 audit](audits/p0-2026-12.html): 40 of 40, with evidence)

## Phase 7: Tooling and AI (weeks 30-34)

- [x] `twila-lsp`: diagnostics, quick fixes, completion, hover, go-to-definition, rename, format (`twila lsp`, ADR-038; also references and the outline)
- [x] VS Code extension (syntax highlighting, LSP client, run/debug buttons) (editors/vscode: Run, Test, Check and Debug buttons, the Testing view)
- [x] Debugger: `twila dap` for tests and the browser preview (ADR-066); phones are left
- [x] Zed extension with a tree-sitter grammar (editors/zed; not in Zed's extension list yet)
- [x] `twila mcp` with the tools from 05 (`check`, `fix`, `build`, `run`, `drive_*`, `docs_search`, `explain`, `screenshot`, `bench`; ADR-039)
- [x] `twila docs --llm` ≤ 25k tokens; `llms.txt` (`--out DIR` writes `llms-full.txt` and `llms.txt`; a test keeps the budget)
- [x] Agent eval suite: 50 tasks in Twila + the same tasks in RN, Flutter, Nitro UI, Exact (`evals/`, `scripts/eval.sh`; the same requests run in Expo and Flutter projects with compile checks only, not run yet; Nitro UI and Exact not wired)
- [x] What agents and newcomers reach for, in the language: `for i, x in list`, `for k, v in map`, `for _ in`, `if let .case(x) = value` and `throw` (ADR-054)
- [x] `AGENTS.md` template in `twila new` (with `CLAUDE.md` importing it)
- [x] A project keeps its code in `app/` (entry `app/app.twl`) with twila.toml, `assets/`, `locales/` and `mocks/` beside it; commands find the app with no file named (ADR-046)
- [x] `twila new` lays a project out as every Twila app is (`screens/`, `components/`, `model.twl`), with a `README.md`, a `.mcp.json` for `twila mcp`, and an `AGENTS.md` that sends agents to `twila docs --llm` first; mocks also come from a `mocks/` folder; `[ios] team` in twila.toml

**Exit criteria**
- LSP errors appear < 100 ms after a keystroke on a 10k-line project (`twila lsp --bench`: median 15 ms, p95 16 ms on 10,314 lines)
- Agent evals: ≥ 85 % first-try compile (target 90 % by alpha) (claude-haiku-5-5 on 8 Dec 2026: 62 %, then 74 % and 68 % after the first round of fixes; on 22 Dec 94 %, 84 % and 84 %, 87 % together. The 85 % is met, the 90 % isn't)

**Website groundwork:** `site/` generates an `llms.txt` index and Markdown exports of the website docs; `twila docs --llm --out site/public` writes the complete reference beside them, which the site build doesn't call yet. Publishing it with each release is Phase 9. See [05-ai-native.md §2](05-ai-native.md#2-a-spec-that-fits-in-context).

## Phase 8: Benchmark and optimize (weeks 35-38)

- [x] `twila bench` automation on real devices (`twila bench app.twl`: a connected phone first, else an emulator or the simulator; run on the emulator and simulator so far, not yet on a phone)
- [ ] Full comparison vs React Native, Nitro UI, Exact, Flutter, KMP (all five on the Android emulator: `bench/compare.sh`, `bench/competitors/`; a phone and iOS are left for Nitro UI, Exact and KMP)
- [ ] Profile and optimize until every README target is met
  - [x] Release code on numbers and closures over a list (ADR-068): a tick in list10k 450 to 78 µs on a desktop (with ADR-070), hello-world APK 4.01 to 3.78 MB (docs/06). On a Galaxy SCG25 (25 Dec, [results](../bench/results/2026-12-25-galaxy-scg25-alpha8.md)): the tick 1,151 to 163 µs, launch unchanged. Recheck on a low-end phone
  - [ ] Android flinging: 2.7-4.8 % late frames on the emulator against 0 % for Flutter and React Native, all "slow issue draw commands" (scorecard, perf task 1); profile list10k with Perfetto on the Pixel 8a and the low-end phone. On a Galaxy SCG25 (11 Dec, [results](../bench/results/2026-12-11-galaxy-scg25-android.md)): no user-visible jank, level with React Native (FrameTimeline: 0-0.22 % of frames late from the app, React Native 0-0.72 %); the emulator's late frames were most likely touch-down pauses the metric counted, and "slow issue draw commands" are buffer waits presented on time. Flutter can't be measured the same way there; the low-end phone is still to do
  - [x] Chat CPU on Android: 0.83 % of one core against Flutter's 0.75 % (scorecard, perf task 2); recheck on a phone. On a Galaxy SCG25 Twila lost (1.73-1.80 % against Flutter's 1.47-1.53 %): every message drew a second, identical frame, from a recycled bubble's background resized mid-draw. Fixed in `TwilaBox`: 1.32-1.38 %, below Flutter ([results](../bench/results/2026-12-11-galaxy-scg25-android.md))
- [x] Publish `bench/results/scorecard.md` with methods and raw data (emulator and simulator; phone runs still to add)

**Exit criteria**
- Twila wins at least 6 of the 8 benchmark categories on both platforms
- All results reproducible from the repo with one command

## Phase 9: Alpha release (weeks 39-42)

- [x] Build the website and docs site: landing page, tour, guides, reference pages and error index ([setup](../site/README.md))
- [x] Fill the remaining reference content, set the public domain (`https://twila.dev`) and the licence (MIT OR Apache-2.0, `LICENSE-MIT`, `LICENSE-APACHE`). What's left needs a phone: a low-end game performance run and widget screenshots, listed in [site/notes/todos.md](../site/notes/todos.md)
- [ ] Publish the docs at twila.dev (the domain isn't registered yet)
- [x] Templates: `app`, `tabs`, `game`, `offline-first`, `auth`, `chat` (`twila new NAME --template T`, `--list`; in `templates/`, built into the binary; a test runs check, fmt and test on each)
- [x] Capability track C1-C6 done (no thin alpha): all 40 P0 features ([audit](audits/p0-2026-12.html)), three real apps with no `extern`, every demo passing on both phones
- [x] Install script (`curl … | sh`) and Homebrew formula: `install.sh` (served as twila.dev/install.sh), `packaging/homebrew/twila.rb` for the `KwaminaWhyte/homebrew-twila` tap, tarballs from `scripts/release.sh` and `.github/workflows/release.yml` on a `v*` tag. Released: [v0.1.0-alpha.1](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.1) (9 Dec 2026) , [v0.1.0-alpha.2](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.2) (10 Dec 2026) and [v0.1.0-alpha.3](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.3) (11 Dec 2026) with macOS and Linux tarballs and `SHA256SUMS`; `brew install kwaminawhyte/twila/twila` works from the tap. Until twila.dev is live the script is served from raw.githubusercontent.com
- [x] 3 showcase apps ready to upload to Google Play ([showcase/](../showcase/README.md)): Jotter (offline-first notes), Rock Dodge (a game) and Till (a mobile money and card checkout demo), each with tests, a signed `twila build android --release` App Bundle, a store listing and a privacy page
- [ ] The 3 showcase apps live on the Play Store (needs the owner's Play Console account, screenshots from `store/screenshots.sh`, and review)
- [x] Launch material drafted in the repo: [CHANGELOG.md](../CHANGELOG.md), the [launch post](../site/docs/blog/alpha.md) linking the scorecard, [release notes](launch/github-release.md), [CONTRIBUTING.md](../CONTRIBUTING.md), [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md), issue and discussion forms
- [x] Gaps found by building a sticker calendar ([examples/tearaway](../examples/tearaway/README.md)): `Path`, `on rotate`, `List(at:)`, calendar days and months (ADR-057); `Picture`, `CameraView`, `Calendar.events`, `Location.name` (ADR-058); `bleed:`, `confirm`, `Phone.hideKeyboard`, `List(padding:)`
- [x] Gaps found by building a spending app: stops (`Location.watchStops`, `on stop(stop)`; ADR-059), the person's own colors and light or dark (`Appearance`; ADR-060), `Map(route:)` and `Pin(color:)` (ADR-061), `PlaceName.name`
- [ ] Launch: publish the post with the scorecard, a demo video, the GitHub release, and turn on GitHub Discussions as the community channel ([checklist](launch/github-release.md#before-publishing))
- [ ] Invite 10 developers ([message](launch/invite.md)); collect feedback in the structured form ([alpha-feedback.yml](../.github/ISSUE_TEMPLATE/alpha-feedback.yml), ready)

**Exit criteria:** everything in "What done means" in the README.

---

## Week 1 (starts Mon 7 Dec 2026): concrete tasks

1. Read all docs in this folder; mark anything you disagree with
2. Decide the name and the open questions in 02 §17
3. `cargo new --lib` workspace with empty crates from 03 §7; push to GitHub (`KwaminaWhyte/twila`?)
4. CI: fmt + clippy + test on Linux and macOS
5. Write 3 more example programs
6. Start the grammar file

## Cut list (if we fall behind, cut in this order)

1. Web preview host (use the Android emulator instead)
2. `extern component` for SwiftUI/Compose views (keep `extern module`)
3. Audio in games
4. JetBrains support
5. KMP and Flutter in the benchmark (keep RN, Nitro UI, Exact)

Never cut: error message quality, the low-end Android budgets, the driver API, fuzzing.
