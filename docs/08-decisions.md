# 08 — Architecture Decision Records

Each record: **Context → Decision → Consequences.** Change a decision by adding a new ADR that supersedes the old one; never edit history.

---

### ADR-001: Real native views for app UI, a GPU canvas for games
- **Context:** Flutter-style self-drawn UI is consistent but not truly native (accessibility, text input, platform look). Native views can be slower for games.
- **Decision:** App UI renders to UIKit and Android Views. Games render to a `wgpu` canvas, which is itself one native view.
- **Consequences:** Platform-correct controls and accessibility come free. We maintain two view mappings. Pixel-identical cross-platform UI is a non-goal.

### ADR-002: Compiler and runtime written in Rust
- **Context:** We need speed, memory safety, every mobile target, and a strong ecosystem (`taffy`, `wgpu`, `salsa`, `rowan`).
- **Decision:** Rust for everything except the thin Kotlin/Swift hosts.
- **Consequences:** One language for the core; slower compile times for us; Kwamina's Rust learning pays off directly.

### ADR-003: Release backend emits Rust; dev backend is a bytecode VM
- **Context:** Writing a native code generator is months of work. Hot reload needs something interpretable.
- **Decision:** Release: Kente → Rust source → `rustc`/LLVM. Dev: Kente → bytecode → VM in the dev host app.
- **Consequences:** LLVM optimization and all targets on day one. Two backends must behave identically, so the same test suite runs on both. Revisit Cranelift after alpha for faster release builds.

### ADR-004: Reference counting with compiler elision, no tracing GC
- **Context:** GC pauses cause dropped frames; manual ownership is too hard for our audience.
- **Decision:** Perceus-style RC inserted and optimized by the compiler; `type`s are copy-on-write values; `entity` is the only shared-mutable type; cycles broken with `weak` (rare: UI state is mostly a tree).
- **Consequences:** Predictable memory and no pauses. Leaks are possible with entity cycles, so we add a dev-mode cycle detector.

### ADR-005: Compile-time fine-grained reactivity, no virtual DOM
- **Context:** Virtual DOM diffing costs CPU and memory on every update.
- **Decision:** The compiler maps each `state` read in a `view` to the exact native property it affects and generates update code.
- **Consequences:** Minimal work per update. The compiler is more complex. Since Phase 4 both builds use the same plans (`kente-reactive`): a view argument that reads `state` is a *spot* whose new value goes straight to its native property, and a block of children whose shape depends on `state` (`if`, `match`, `for`, a component's arguments) re-runs alone and is diffed. A new screen, a crash or a reload still renders the whole view. Debug test runs compare every update against a full render.

### ADR-006: UI work on the main thread, same frame; heavy work only via `background {}`
- **Context:** The video shows the trade-off: RN's separate JS thread gives blank rows; Nitro UI's main-thread JS gives dropped frames under load.
- **Decision:** Compiled UI code runs on the main thread synchronously. Off-main-thread work is explicit and type-checked (values only).
- **Consequences:** No blank rows and no data races. We must keep main-thread work cheap: W0420 performance warnings plus CI budgets.

### ADR-007: Brace syntax, not significant indentation
- **Context:** Indentation-sensitive code breaks under copy-paste and AI partial edits.
- **Decision:** Braces + a mandatory formatter.
- **Consequences:** Slightly more punctuation; far more robust edits.

### ADR-008: Layout in Rust (`taffy`), text measured natively
- **Context:** Layout must be identical across platforms and fast; text metrics must match what the OS draws.
- **Decision:** `taffy` computes layout; hosts measure text via StaticLayout/TextKit with caching.
- **Consequences:** Predictable layout everywhere; measurement calls cross the FFI, so they're batched.

### ADR-009: Generated native projects
- **Context:** Hand-maintained Xcode/Gradle projects are a top source of pain.
- **Decision:** Generate them from `kente.toml` into `.kente/` on every build; `kente eject` for those who need control.
- **Consequences:** Clean repos and painless upgrades. Advanced native config needs `kente.toml` options or plugins.

### ADR-010: Android first, including 32-bit ARM
- **Context:** Our users are mostly on budget Android phones; Exact and Nitro UI are weakest on Android.
- **Decision:** Android ships first (Phase 3); iOS follows (Phase 5). Build `armeabi-v7a` as well as `arm64-v8a`.
- **Consequences:** Strongest differentiation where competitors are weak; iOS developers wait a few months.

### ADR-011: Typed errors, no exceptions
- **Decision:** `T ! E`, `try`, `catch`; unhandled failure is a compile error; `fail()` for bugs with crash boundaries.
- **Consequences:** Reliable apps; slightly more code at call sites, offset by fix-its.

### ADR-012: One formatter, zero options
- **Decision:** `kente fmt` has no configuration.
- **Consequences:** No style debates; consistent code for humans and models.

### ADR-013: v0 syntax decisions and how to change them
- **Context:** The Phase 0 grammar review raised 21 syntax questions (ranges, tuples, chains, `match`, methods, function types and more). Decisions are cheap now, before a parser exists, and get more expensive with every snapshot test and every user's code.
- **Decision:** The answers are recorded in `docs/spec/grammar.md` §12 and reflected in `docs/02-language.md` and `examples/`. Until the grammar is frozen (Phase 0 exit), they can change freely. After the freeze, a syntax change needs a new ADR, updated examples and grammar, and, once people have code, a `kente fix` migration with a high-confidence fix-it.
- **Consequences:** Phase 1 builds against one written grammar. Changing our minds stays possible, with a known cost and a paper trail.

### ADR-014: Built-ins are declared in Kente, and inference uses its own small table
- **Context:** The type checker needs the signatures of every built-in type, function and view (docs/02 §1, §12, §13 and the standard library). docs/03 planned `ena` for unification.
- **Decision:** `crates/kente-types/std/core.kn` declares them in Kente syntax: built-in types are `interface`s, the statics of type `X` live in `extern module x` (with `fn init` as the constructor `X(...)`), views live in `extern module views`, and a trailing `_` lets a name be a keyword (`on_` is the `on:` argument). It is loaded as one more file of the program, so built-ins are ordinary declarations. Unification is a small table in `kente-types/src/ty.rs` (with undo for trial unification), so there is no `ena` dependency.
- **Consequences:** Adding a built-in is a one-line change in `.kn`, readable by anyone who knows Kente, and the parser and resolver check it on every test run. The runtime still has to implement what `core.kn` promises; Phase 2 will check the two against each other.

### ADR-015: First release backend generates Rust over the VM's op semantics
- **Context:** ADR-003 wants release code as Rust. A fully typed generator (`i64`, real structs) is a large compiler and would need the runtime reworked around it. Phase 3 needs a release APK to measure size and cold start.
- **Decision:** `kente-codegen-rust` turns each compiled function that has no `await` into a Rust function: control flow, calls and simple stack ops are Rust; every other op calls `Vm::step`, the same code the VM runs. Functions that `await` stay bytecode until fibers are generated as state machines. A release build embeds the module (serde + postcard, function bodies stripped) and a `NATIVES` table, and leaves the compiler out. `kente-vm` therefore ships in release as the runtime library; only its dispatch loop is bypassed. `kente-native-tests` runs every example on both backends.
- **Consequences:** Identical behaviour by construction, small APKs (Todos: 1.43 MB arm64, 1.14 MB armv7), no compiler on the phone. Native code is only slightly faster than the VM today (launching 10k rows: 203 ms vs 219 ms), because the time is in value operations. A typed generator (option B) replaces this when profiles show the interpreter's ops matter; the `NATIVES` table is the seam where it plugs in.

### ADR-016: Stored state lives in SQLite, one row per value
- **Context:** Phase 4 first saved `stored state` as one checksummed file, replaced whole (temp file, fsync, rename) on each commit. It never corrupts, but every commit writes all stored data, so an app that stores a growing list (chat history) pays for all of it on every event. docs/03 planned SQLite via `rusqlite`.
- **Decision:** `kente_std::storage::SqliteStorage`: a `stored (key, value)` table in WAL mode with `synchronous = FULL`. Reads come from memory; each event's changes go to the existing writer thread, which merges anything queued and applies it in one transaction. SQLite is bundled (`rusqlite` with `bundled`), version 0.40 because later releases need Rust 1.89. A first open imports the old file format and renames it `state.imported`; a file that isn't a database is set aside as `.damaged` with a log line, as before.
- **Consequences:** A commit costs what changed, not what is stored. About 1 MB more native code per ABI. The kill-mid-write test runs 100 kills against both formats. Queries over stored data (a `db` module) are a separate language-design question, not part of this decision.

### ADR-017: Native modules and components cross one JSON bridge
- **Context:** Phase 6 needs platform APIs Kente doesn't wrap (docs/02 §14): an app's own Swift or Kotlin code, SwiftUI-only and Compose-only views, and the first built-in native modules (sound, haptics, share sheet, camera, notifications). The grammar already has `extern module` and `extern component` (grammar §ExternDecl).
- **Decision:**
  - An app's `extern module M { fn f(...) [async] -> T }` is native code. A call encodes its arguments as one JSON object keyed by parameter name and goes to the host's bridge. The reply is JSON, fitted to `T` the way `json.decode` fits it. An `async` function answers later through the same call id, so `await` works as it does for `http`.
  - The built-in modules that only a phone can do (`sound`, `haptics`, `share`, `camera`, `notifications`) are declared in `core.kn` and go through the same bridge, implemented in the hosts' own Swift and Kotlin.
  - `extern component C { fn init(...) }` is a view. Its plain parameters are props. Its `fn(...)` parameters are events the native view sends back with JSON arguments. On the wire its kind is `+C`, so no host or layout takes it for a built-in (like `@` for an app's own UIs). It sizes with the usual `width`, `height` and `grow`.
  - `kente build` generates a Swift protocol and a Kotlin interface per module and per component from the declarations. The app's code in `native/ios/` and `native/android/` implements them and is compiled into the release app.
  - Without native code (headless runs, tests, the web preview, the dev hosts), a call is logged. It is answered from the app's mocks (`"native": "M.f"`), or else with the type's empty value (`none`, `false`, `0`, `""`, `[]`), with a warning once per function.
- **Consequences:** One mechanism, one log line format and one test story for every native call. JSON costs microseconds per call: fine for platform APIs, wrong for per-frame work (games use the canvas, not the bridge). A dev host can't run an app's own native code: those calls are mocked until a release or custom dev build. Built-in modules work everywhere the hosts do.

### ADR-018: What the platform does for a view comes as view arguments
- **Context:** A banking app needs pull to refresh, swipe actions, a search field, segmented pickers, sideways paging and numeric keyboards. Each could be built from smaller pieces (a gesture API, a custom search row), but then no app would look native, and each would be built differently per app.
- **Decision:** They are arguments of the views that own them, declared in `core.kn`: `List(swipeToDelete:, swipeActions:, refresh:)`, `Screen(search:)`, `Picker(style: PickerStyle)`, `Scroll(axis: Axis, paging:)`, `TextField(keyboard: Keyboard, secure:)`. The runtime sends them as props (`refreshable`, `swipeable`, `search`, ...) and runs the handlers; each host draws the platform's own control (UIRefreshControl and SwipeRefreshLayout, trailing swipe actions and a row menu, UISearchBar and a search field, UISegmentedControl and a segment row, paging scroll views, keyboard types). `refresh:` is `async`: the spinner stops when it returns (`refreshing: false`). The test DSL gets `refresh()` and `swipe(row, action)`; `"Search"` names a screen's search field.
- **Consequences:** Apps get native behaviour by adding one argument, and tests reach it the way a person does. Android gains `androidx.swiperefreshlayout` (the platform has no pull to refresh). New platform behaviour follows the same rule: an argument on the view that owns it, not a new primitive.

### ADR-019: Sound plays through the platform players, not a Rust audio engine
- **Context:** Phase 6 asked to evaluate `kira` / `cpal` for game audio. Games need short effects with low latency and mixing; apps need the odd chime.
- **Decision:** `Sound.play(file:, volume:)` is a built-in native module (ADR-017): AVAudioPlayer with the ambient session on iOS (mixes with other audio, follows the silent switch), SoundPool on Android (preloaded, low latency). No Rust audio crate.
- **Consequences:** No new dependency, no audio thread to own, and the platform handles routing, interruptions and the silent switch. One JSON call per sound is fine for effects, not for synthesis or music sequencing; if a game needs those, a mixing engine (kira) goes behind the same `Sound` module in a new ADR.

### ADR-020: Navigation, motion and gestures (capability track C1 and C2)
- **Context:** Apps need modals, sheets and custom transitions, screens that hand a value back, animation and gestures past `tap` (docs/plans/capabilities.html). Each could be a new primitive; the owner chose these on 7 Dec 2026.
- **Decision:**
  - **Presentation and transition are screen arguments** (ADR-018): `Screen(presentation: .push | .modal | .fullScreen | .sheet, transition: .platform | .slide | .fade | .slideUp | .instant)`. One `go` can differ: `go NewPayment(to: p) as .sheet`. A screen above the first covers the tab bar whatever its presentation, unless the first screen's tabs keep a stack each (below).
  - **A screen hands a value back** with `back with value`; the caller waits for it with `let p = await go PickPayee()`, which is `none` if the person backs out. The result's type is the screen's `returns T`.
  - **Animation** is a block: `animate(.spring) { expanded = !expanded }`. What the changes inside it move, resize or recolour animates on the platform's animation system. A view shown by `if` or `for` takes `transition:` for how it comes and goes.
  - **Gestures** are `on` handlers like `on tap`: `on longPress`, `on doubleTap`, `on drag(d)`, `on dragEnd(d)`, `on pinch(p)`, `on swipe(dir)`. Drag and pinch values carry position, translation, velocity and scale.
  - **A stack per tab is opt-in** (amended 8 Dec 2026): `Tabs(stacks: true)` in the app's first screen. A `go` that pushes while nothing covers the tab bar goes inside the tab showing, under the bar; each tab keeps its stack while another shows; tapping the tab showing goes back to its first screen. A screen shown as `.modal`, `.fullScreen` or `.sheet` still covers the bar, and so does anything opened over it. The runtime owns the model: its stack is the first screen, the tab showing's stack, then what covers the bar, so `back`, `back to`, `replace`, `await go`, leave guards and hot reload work unchanged; the other tabs' stacks are parked by tab. It learns the tab showing from `selection:` when bound and from the host (`tab_shown`, `tab_again`) when the person taps the bar. Every stack stays mounted (state, scroll spots); the stack node of a screen inside a tab carries `tab` (its tab) and `depth` within that tab. Hosts show only the tab showing's: iOS puts those screens in the tab's page of its `UITabBarController` (the floating bar stays over them) and runs its own push and edge swipe there; Android and the web preview lay them out above the bottom bar. The default stays off, so apps whose details should cover the bar keep doing so.
- **Consequences:** New contextual words only (`as` after `go`, `with` after `back`, `returns` in a screen header, `animate`); exact grammar lands with each feature, with snapshot tests for every new diagnostic. Animations cost no VM work per frame. The driver grows `back()`, `dismiss()` and `drag(...)`.

### ADR-021 (accepted): Maps
- **Context:** `Map` is the last C3 view. iOS has MapKit built in, with no key. Android has no map in the platform: the choices were the Google Maps SDK (`play-services-maps`: an API key per app, Google's billing, Play services on the phone), MapLibre Native (open source, a larger dependency, and a tile source to choose), or osmdroid (OpenStreetMap's own tile servers don't allow heavy app traffic).
- **Decision:** `Map(center: Binding<Location>, zoom: Float = 14, pins: List<Pin> = [], pick: (fn(Pin) async)? = none)`. iOS draws MapKit (`MKMapView`). Android draws MapLibre Native (`org.maplibre.gl:android-sdk`) with OpenFreeMap's free, keyless vector style (`https://tiles.openfreemap.org/styles/liberty`), so an app shows a map with no account or key. `[maps] style = "https://..."` in kente.toml points Android and the web preview at another MapLibre style (a paid provider, the app's own tiles); release builds put it in the manifest and the dev host fetches it from `kente dev`. The web preview draws MapLibre GL JS from a CDN; offline, it shows the pins as a list that still answers taps.
- **API:** `Location(latitude:, longitude:)` is a std type, so location services (C5) reuse it. `center` is a binding: it follows the person's panning, and setting it moves the map; there is no separate "visible region" value. A pin is `Pin(title, location:, subtitle:)`; tapping one shows its title and runs `pick:` with it (an argument, per ADR-018, not `on`). Zoom counts 256-point tiles, as Apple's and Google's maps do; hosts convert (MapLibre's zoom is one less).
- **Protocol:** the runtime sends `latitude`, `longitude`, `zoom`, and `pins` as text (a line per pin: latitude, longitude, title, subtitle between tabs) and `picks` when there is a `pick:`. Hosts answer with the native-event path: `move [lat, lng]` after the person pans (never for a move the app made), `pick [index]` for a tapped pin.
- **Tests and screen readers:** a map's pin titles count as shown text, so `sees` finds them and `tap("Osu branch")` runs `pick:`. `spoken()` reads "Map", then each pin ("Osu branch, Oxford Street, button"); VoiceOver reads MapKit's pins, and TalkBack reads Android's through virtual views.
- **Cost:** MapLibre adds several MB to Android apps. OpenFreeMap is a free public service with no guarantees; an app that needs one sets its own style.

### ADR-022: Retries, timeouts and the 401 refresh run on the runtime's clock
- **Context:** C4 asks for query, headers, timeouts, retries with backoff, per-client base URLs and headers, uploads and downloads with progress, cancellation and a token refresh. Until now the `kente-std` worker retried on its own threads with `sleep`, so mocks (tests, previews) never retried and tests couldn't see backoff, timeouts or offline.
- **Decision:**
  - The options are named arguments on the calls that exist (`http.get(url, query:, headers:, timeout:, retries:)`), plus `patch`, `upload` and `download`. A client is a value, `http.client(base:, headers:, timeout:, retries:, refresh:)`, with the same calls; no middleware chain. The one interceptor apps need, a token refresh, is `refresh:`: an `async` function giving new headers, run once per client on a 401 while other requests wait for it.
  - A transport (URLSession, HttpURLConnection, the `plain` std::net client) makes **one try**. The runtime decides retries (no answer, 408, 429, 500, 502-504; GET/PUT/DELETE twice more unless said, POST/PATCH only when the call says), backoff (0.5 s doubling, or `Retry-After`) and the refresh, with timers on its clock. Mocks go through the same path, so a test sees exactly what a phone does; a mock's `delay` over the call's `timeout` times out.
  - Upload bodies (multipart) are built in Rust; hosts get bytes and headers and send them. Downloads go straight to their file on the host. Hosts report progress (`kente_http_progress`) and poll `kente_http_cancelled` to stop a request whose screen went away. The FFI reply carries headers: status line, header lines, blank line, body.
  - Offline is a runtime switch (`goOffline()` in tests, `kente drive offline on`): requests out fail and new ones get no answer.
- **Consequences:** One retry policy across hosts, testable headless. Hosts got simpler per try but now speak a wider fetch signature. No explicit cancel handle yet: tasks have no handle in the language, so cancellation is by screen; a handle waits for a task API if apps need one.

### ADR-023: Secrets are `secure stored state`; biometrics are a built-in native module
- **Context:** C4 needs a safe place for tokens and PINs (Keychain, Keystore) and Face ID / fingerprint unlock. A `secure` module with `get`/`set` would be a second, untyped way to keep values next to `stored state`.
- **Decision:**
  - `secure stored state name: T = ...` is stored state with one contextual word (`secure`, so it stays usable as a name). It reads, changes and restores like stored state; only where it lives differs. The runtime asks the host's keystore through the ADR-017 bridge (`secure.get` / `secure.set`, answered at once), one item per value keyed `Screen.name`: a Keychain generic password on iOS (`AfterFirstUnlockThisDeviceOnly`, cleared on the first launch after an install), and on Android an AES-GCM key in the Android Keystore encrypting values kept in private preferences. Values are never logged. Without a keystore (headless runs, tests, previews, `kente dev --web`) they're kept in memory, and a device's `kente test` launches keep them in memory too so the phone's own Keychain is left alone. `secure` without `stored` is E0133; a type that isn't plain data is E0213.
  - `Biometrics.kind() -> Biometry?` and `Biometrics.check(reason:) async -> Bool` are a built-in native module like `Camera` (ADR-017): LocalAuthentication on iOS (`NSFaceIDUsageDescription` written into Info.plist), the platform's `BiometricPrompt` on Android 9+ (`USE_BIOMETRIC`). A Bool, not an error enum: an app does the same thing for "failed", "cancelled" and "not set up" (fall back to its PIN), and `kind()` already says whether to offer it. Tests choose the outcome with `app.biometrics(.pass | .reject | .unavailable, kind:)`; without it, as in previews, nothing is set up.
- **Consequences:** No new dependency on either platform: Android uses the platform `BiometricPrompt`, not `androidx.biometric`, which needs a `FragmentActivity` (Kente's activity is a plain `Activity`); Android 8 and older answer `none`. Keystore calls are synchronous on the main thread, a few milliseconds each, and happen only when a secure value is first read or changes. Values are small secrets; big data belongs in stored state or files.

### ADR-024: Translations are keyed by the text as written, in `locales/<code>.json`
- **Context:** C3 needs localization. docs/02 §17 asked whether it needs syntax (`t"Hello {name}"`). Any marker on every string is ceremony people forget, and AI edits drop. React Native apps use keys (`t("home.title")`); Flutter uses ARB files with generated getters.
- **Decision:**
  - **No syntax.** The words of the built-in views (`Text`'s value, labels, titles, placeholders, `error:`, `message:`, `says:`, `hint:`, `toast`) are looked up in the translation for the app's locale. The compiler does it, only for apps that have translations, so others pay nothing.
  - **The key is the text as written**, holes and all: `Text("Send to {payee.name}")` is the key `Send to {payee.name}`. Written in the view, it's a template: the translation names the same holes, in any order. Text that comes from elsewhere (a `state`, a component's argument, a function's result) is looked up as it is when shown; with holes, by the translated template it fits, matched like a text pattern. `\{` and `\}` are braces.
  - **Plurals** are a function, `plural(count, one:, other:, zero:)`, keyed by its `other:` text. A translation gives an object of CLDR categories (`zero one two few many other`); the runtime knows the integer rules of the common languages.
  - **Files**: `locales/<code>.json` beside the app's entry file, a flat JSON object from key to text (or to plural forms). The best file for the phone's locale is used (`fr-CA`, else `fr`, else any `fr-*`). They're built into the program (the dev bundle carries them), so hot reload, tests and release builds see the same ones, with no host asset work.
  - **`kente i18n extract`** writes every string the views show, found by following values back from views through component arguments, `state` and functions. It keeps existing translations, adds new strings empty, and keeps ones no longer shown at the end for a person to delete.
  - **The locale** comes from the host (iOS `Locale.preferredLanguages`, Android's configuration, the browser's `navigator.language`) at start and on change; the runtime sends the whole tree again. `format()` on numbers, `Money` and `Date` follows it; `"{x}"` doesn't, so code that builds text for machines is unaffected.
  - **Right-to-left** (Arabic, Hebrew, Persian, Urdu): the root `App` node says `rtl`, `kente-layout` mirrors every frame inside its parent, and hosts set the platform's direction (iOS `semanticContentAttribute`, Android `layoutDirection`, web `dir="rtl"`) for text, bars, chevrons and the back swipe.
- **Consequences:** Existing apps become translatable by adding a file. Editing English text changes its key: `extract` then lists the old one as no longer shown, and the translator moves it. Two places that show the same words share one translation; text that must differ by context needs different source words. Text built with holes away from a view and then shown is found by pattern, so two templates that fit the same text resolve to the one with more fixed text. Translation and plural rules are built in (no ICU dependency): numbers use Latin digits in every language, and dates have a short form only.

### ADR-025: One permissions model, hand-offs, and a stand-in for the phone in tests
- **Context:** C5 needs permissions (camera, photos, notifications, microphone, location, contacts), the clipboard, opening links and other apps, calls, texts and the store's rating prompt. Each was going to be its own call shape (`Notifications.ask` was), and none could be tested: a test would dial a number or wait on a system prompt.
- **Decision:**
  - Built-in native modules (ADR-017): `Permissions.status(kind) async -> PermissionStatus`, `Permissions.ask(kind) async -> Bool`, `Permissions.openSettings()` for every `Permission`; `Clipboard.copy` / `text`; `Link.open(url)` (statics of `Link`, which is now a type and a view); `Phone.call(number)` and `Phone.text(to:, body:)`, which open the dialler and the composer, never call or send by themselves; `Store.askForReview()`. `Notifications.ask()` stays and is `Permissions.ask(.notifications)`.
  - Status is async everywhere because iOS only gives notification settings through a callback. Android has no "not asked" state: the host keeps the first answer, so a permission not granted is `.notAsked` until then and `.denied` after.
  - kente.toml's `[permissions]` holds the reason for each one (`camera = "To scan a QR code to pay"`). The iOS build writes the Info.plist keys and compiles the host's photos, contacts and location code only for the ones named (`KENTE_NO_PHOTOS` and so on), since the App Store turns away an app whose binary uses them without a reason. The Android build adds the `<uses-permission>` entries. Asking for one that isn't named is a no, with a log line saying what to add, never a crash.
  - Android's in-app review needs Google Play's `com.google.android.play:review`. The Kente library compiles against it but doesn't ship it; `kente build android` adds it only to apps that call `Store.askForReview`. The dev hosts carry it.
  - The runtime stands in for the phone (`kente_runtime::standin`) wherever no phone answers: headless runs, the web preview, and every `kente test`, on a phone too (each `launch` there starts one). Permissions start `.notAsked` and are allowed when asked; what the app hands off is recorded instead of done. Tests set a permission with `app.setPermission(kind, to:)` (as if changed in Settings: the app's `on resume` runs) and read `app.handedOff()`, plain lines like `"called 0302000000"`. A `Link` view tapped in a test is recorded the same way. The web preview copies and opens what the app hands off in the browser.
  - `on resume` and `on background`, documented in docs/02 but not wired, now run on the app and the top screen when the app comes to the front or goes behind (iOS foreground and background notifications, Android `onRestart` and `onStop`), so an app can check a permission again after Settings.
  - Built-in enums cross the bridge as a case's name: a reply fitted to `PermissionStatus` becomes the case (a new `Shape::Token`).
- **Consequences:** Every device service has the same shape: a module call, a reason in kente.toml, a line in `handedOff()`. Tests are repeatable on both phones and never leave the app. A test can't see the system prompt itself, only that it showed. After `kente test` on a phone, the dev host keeps the stand-in until it is opened again. Location services (C5) will reuse `.location`'s status and ask.

### ADR-026: Sockets, offline writes and cached answers live in the runtime, on its clock
- **Context:** C4 asks for WebSocket and server-sent events that reconnect, connectivity as a value, a queue of writes replayed when the connection returns, response caching with stale-while-revalidate, and clock control in tests. Each could be a library an app wires up itself (a reconnect loop, a queue in stored state, a cache map), but then each app does it differently and tests can't see it.
- **Decision:**
  - **No new syntax.** A socket is a value: `http.socket(url, headers:, receive:)` and `http.events(url, headers:, receive:)` (also a client's `events(path)`) give a `Socket` / `EventStream` with `status: Connection` (`.connecting`, `.open`, `.closed`), `send(text)` and `close()`. Messages arrive through the `receive:` function argument (as `progress:` does), not an `on` handler or a stream type: the language has neither streams nor `for await`, and a handler that sets state is all apps need. A `Message` reads like a `Response`: `event`, `text()`, `json<T>()`.
  - **A socket belongs to the screen that opened it** (an app's lives with the app) and closes with it, as tasks do (§8).
  - **Reconnecting is the runtime's**, on its clock (ADR-022): a host makes one try per connection and reports `opened`, `message`, `closed`; the runtime waits 0.5 s doubling to 30 s, connects at once when the phone is back online, and sends `Last-Event-ID`. Sends while it's down wait and go once it's open.
  - **Connectivity** is `device.online()`, beside `window()` and `locale()`: views that ask draw again. Hosts report it (NWPathMonitor, ConnectivityManager's default network callback, `navigator.onLine`); a test's `goOffline()` overrides it. Offline, requests fail at once, sockets drop and wait.
  - **Offline writes are a call option**, `queue: true` on post, put, patch and delete, not a separate API: the call goes as usual, and only if it can't be sent (offline, unreachable; not a timeout, which may have arrived) is it kept in storage and answered at once with `res.queued`. Kept writes go one at a time, in order, when the phone is online (at launch too): a 4xx drops one, no answer or a busy server keeps it for a later try. `http.queued()` counts them. A live client's headers (a refreshed token) are used; after a restart, the headers it had.
  - **Caching is a call option**, `get(..., cache: seconds)`, kept in storage (`storage.clear()` clears it; at most 100 answers of up to 512 KB). Fresh: answered from the cache with no request. Stale: answered from the cache at once while the request goes; if the server's answer differs, the waiting task's fiber, copied when it got the stale one, resumes again with the fresh one, so the lines after `await` run a second time and the screen redraws. Offline the stale answer stands.
  - **Tests**: mocks script sockets and event streams (`{"socket": url, "messages": [...]}`, `{"events": url, ...}`), sending each message once; `app.receive(text, from:, event:)` sends one; `app.wait(seconds)` moves the clock on (timers, backoff, cache ages, `date.now()`), `kente drive pass` on a phone.
  - **Hosts**: iOS uses `URLSessionWebSocketTask` and a streaming `URLSession` data task; Android uses OkHttp's WebSocket and a streamed call, since the platform has no WebSocket. OkHttp 4.12 is already in every Android app through MapLibre (ADR-021), so naming it adds nothing. Android needs `ACCESS_NETWORK_STATE` (granted at install).
- **Consequences:** Real-time, offline and cached screens are a few arguments, testable headless with no server. A cached `await` can resume twice, so the lines after it should only show what came (documented). Queued writes have no per-write result callback yet: an app sees the count go down and its own data on the next load; a callback waits for a need. The desktop preview's `plain` transport has no sockets: they need a mock there.

### ADR-028: Environments are `[env]` tables in kente.toml, read as `env.name`, checked at compile time
- **Context:** C6 needs dev, staging and production configs (an API base, a feature switch) and build-time secrets that never sit in the bundle as plain text. React Native apps read `process.env` through Babel or `app.config.js` (untyped, a typo is `undefined` at run time); Flutter has `--dart-define` and flavors (untyped strings).
- **Decision:**
  - **Config is data in kente.toml, not code.** `[env]` gives every environment's values, `[env.<name>]` overrides them for one (`dev`, `staging`, `production`, or any name). `[secrets]` maps a key to the environment variable it's read from at build time; the value comes from that variable, else from `.env.<name>` or `.env` beside kente.toml.
  - **Read with a std module.** `use env`, then `env.apiBase`, like `device.window()`; no new syntax. The checker reads kente.toml beside the entry file (as it reads `locales/`) and types each key from its value; secrets are `String`. A key no table gives is E0220, with a "did you mean" fix. kente.toml's own mistakes (a key with two types, a bad value) are reported by `kente check` and stop a build.
  - **Which environment:** `kente dev`, `run` and `test` build `dev`; `kente build android` and `ios` build `production`, or `--env <name>`. A key must have a value in the environment built, or the build stops and says where to add it. A missing secret stops a release build; a dev build warns and gives `""`.
  - **In the bundle:** the build seals each value of the chosen environment (XOR with a splitmix64 keystream, a fresh nonce per value per build) into the program's `env` table; other environments' values never go in. The VM unseals on read. A phone's dev build gets the values `kente dev` resolved in its bundle (`.kente/env`), next to kente.toml.
- **What sealing protects against, honestly:** `strings`, grep and secret scanners run over an APK or IPA, and casual copying. It is obfuscation, not encryption: the key is in the app because the app must read the value, so anyone who takes the app apart can recover it. A secret that must stay secret (a payment key, a database password) belongs on a server the app calls.
- **Consequences:** No dependency, no codegen step, one source of truth that tests see too (`kente test` runs in `dev`, so a test can assert `env.apiBase`). kente.toml is now read by the checker, so it is part of a dev bundle and a change to it reloads the app. The incremental driver (LSP) reads kente.toml from disk when the editor hasn't given it.

### ADR-029: Crash reports go to the app's `on crash(report)`; `log(...)` keeps a ring for them
- **Context:** C6 asks for crash reports and logs from release builds, symbolicated to `.kn` lines, with a hook for Sentry and similar. Release builds already caught crashes in the program (a crash view with "Try again") and stored a text report with the trace in `kente/crashes.log`. There was no way for the app to send one, and no log at all.
- **Decision:**
  - **The hook is an event on the app**, `on crash(report)`, like `on open(link)`: no new syntax, and the app sends the report with the `http` it already has, to any service (a Sentry store endpoint, Bugsnag, its own server). A `[crashes] send = "https://..."` setting was the other option; it would need the runtime to own a request format and auth for each service, and gives the app no say.
  - **`CrashReport`**: `message`, `screen`, `trace` (innermost first), `logs`, `at`, and `text` (all of it, as `kente crashes` shows it).
  - **Delivery is at least once.** A report is written to storage before `on crash` starts, and removed when the handler finishes, sent or not (it decides). If the app closes first, or the handler crashes, the next launch hands it over again, three tries in all; ten wait at most. A crash in `on crash` is logged and kept out of sight, and never handed to `on crash` again in that launch.
  - **`log(message)`** is a global function, like `toast`: one level, no tags. Dev builds show the lines (`kente dev`, `kente drive logs`); every build keeps the last 100, with the time, and a report carries them. Release builds don't write them to the system log.
  - **Symbolication is free:** the VM (and the Rust backend's frames) name each function with its `.kn` file and the line it starts on, so a release report needs no symbol files. The line is the function's, not the exact expression's.
- **Consequences:** No new dependency, nothing per platform. Crashes of the host itself (Swift, Kotlin, a Rust panic in the runtime) aren't Kente crashes: they still go to the platform's own reports (Xcode Organizer, Play Console). The exact line inside a function needs a line table per instruction (later).

### ADR-030: Analytics and feature flags are hooks the app owns
- **Context:** C6 asks for analytics and feature-flag hooks. Each vendor (Firebase, Amplitude, PostHog, LaunchDarkly) has its own SDK; wrapping any of them in the runtime would tie Kente to it and add native dependencies.
- **Decision:**
  - **`track(event, props:)`** is a global function, like `log`. It runs the app's `on track(event)` once the code that called it returns, with a `Tracked` (`name`, `props: Map<String, String>`); the app sends it with `http` or a native module. Without `on track`, nothing leaves the phone. The runtime keeps the names since launch for tests: `app.tracked()`.
  - **Flags** are a std module, `flags.enabled(name) -> Bool` and `flags.set(values)`. Where they come from is the app's business (its server, a remote-config service); the runtime only keeps them (in storage, so the last values hold offline and at the next launch), says off for one never set, and draws every view again on a change so screens follow without extra state. Tests set them with `app.flags([...])`, on the headless host and on phones (`kente drive flags name=on`).
- **Consequences:** No vendor code and no new dependency; any provider works through `http`. Flags aren't typed by name (a typo reads as off); a later `[flags]` table in kente.toml could list them and check names as `[env]` does.
