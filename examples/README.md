# Examples: the target programs

These programs define what Twila v0 must accept **exactly as written**. They're the acceptance tests for the compiler: CI type-checks them from Phase 1, runs them headless from Phase 2 and on devices from Phase 3.

| File | Exercises |
|---|---|
| `counter.twl` | `app`, `state`, `view`, string interpolation, `if` in views, buttons |
| `todos.twl` | `type` with defaults, `stored state`, `derived`, bindings (`$`), `component` with `bind`, native recycled `List`, methods |
| `checkout.twl` | `use`, `enum` with payloads, typed errors (`!`, `try`, `catch`), `async` handlers, `match` in views, `screen` params, `start`, `back`, a hosted card page (`Browser.checkout`), Apple Pay and Google Pay (`Pay.available`, `Pay.request`), `willCheckout` and `willPay` in tests |
| `news.twl` | a paged `List` that loads more at the end (`more:`), `RichText` from an article's HTML with links opened in the app, `http` with mocks, `scrollToEnd` in tests |
| `notes.twl` | offline-first sync: `stored state` as a queue, `http.post` with `catch`, a retry loop in `on appear`, `if let` |
| `quiz.twl` | `enum` with data driving the screen, `match` in a view with a branch per phase, `if` as a value, `Progress`, haptics on right and wrong answers, a `stored state` best score, tests that play a whole round |
| `gallery.twl` | a 3-column photo grid from `http` with a one-hour cache, pull to refresh, a segmented filter, a shared-element `Image` into a detail screen, `on pinch` and `on doubleTap` zoom through a `bind` parameter with `animate`, the photo picker (`Photos.pick`), `Share.text`, a `stored` `Set` of favourites, `willPick`, `pinch` and `handedOff` in tests; mocks in `gallery.mocks.json` |
| `habits.twl` | dates and durations (`Date`, `time.hours`, day keys, weekdays), streaks worked out in plain functions, a `Progress` ring and a 7-day bar `Chart`, a week of evening reminders kept topped up (`Notifications.ask`, `schedule`, `cancel`) driven by `on change`, a `theme` colour with a dark value, haptics, `on resume`, `wait` a whole day in tests |
| `dodge.twl` | `game`, `canvas`, `on tick`, entities (`Sprite`, `Shape.circle`, `Particles`), `Timer`, `hits`, `input.tilt` and `input.touches`, `Sound`, a second game inside the menu (`Canvas(Drift(), height: 160)`), a store screen that spends coins on ships, app-wide `stored state` (best time, coins, ships owned), `go`, `replace`, mixing native screens with games |
| [pulse/](pulse/app/app.twl) | Bluetooth Low Energy: a scan listing devices nearby with `on found`, connecting to a heart rate strap, reading its battery and hearing its pulse with `subscribe` and `on reading`, `BluetoothError` matched into words; `willFind`, `setCharacteristic`, `setBluetooth` and `loseDevice` in tests |
| [bank/](bank/README.md) | a project folder (code in `app/`, entry `app/app.twl`, beside `twila.toml` and `mocks/`): labelled `Tab` wrappers around components with mapped icons, pushed and replaced screens, `List` with search, refresh and swipe actions, segmented pickers, `$app` bindings, `http` with mocks, a built-in `Chart` with a picked bar, a budget ring and QR codes, receipts shared as pictures (`Share.image`), trips followed with `on visit` and travel data as an eSIM (`ESim.install`), a home screen balance `widget` and a transfer Live Activity (`Widgets.update`, `LiveActivity.start`) |
| [chat/](chat/README.md) | Natter, a chat app: sign-in with an SMS code (`autofill: .oneTimeCode`), conversations and messages as `stored entity` records, one live `http.socket` for the app, typing and unread badges, swipe to archive, photos with upload progress, messages written offline (`queue: true`), context menus, pushes and links that open a chat |
| [delivery/](delivery/README.md) | Dispatch, a delivery tracker: orders cached for offline, a courier moving on a `Map` from server-sent events (`api.events`), the time left, a notification when they're nearly there, the delivered state and a rating, a bottom card dragged open with velocity snap (`on drag`, `on dragEnd`), calls and texts to the courier, pushes and links that open an order |
| [tearaway/](tearaway/README.md) | Tearaway, a tear-off calendar you decorate: a page torn off with `on drag`, stickers moved, sized and turned at once (`on pinch`, `on rotate`), drawing with `Path`, stickers cut from a photo (`CameraView`, `Camera.capture`, `Picture.cutout`), pages kept as pictures (`Picture.of`), weeks and months in a `List(at:)`, the phone's own plans (`Calendar.events`), weather, fonts, two home screen widgets |

## Offline-first Notes

`notes.twl` keeps unsent notes in `stored state`. An `on appear` loop sends the oldest waiting note, then marks it synced after an HTTP 200 response. A failed send waits three seconds before trying again. This retry policy is written in the example, rather than provided by an automatic sync service.

With a locally built `twila` on your PATH, run these commands from the repository root:

```sh
twila check examples/notes.twl
twila test examples/notes.twl
twila dev --web examples/notes.twl
```

The companion `notes.mocks.json` is loaded automatically, so the test and preview can receive a successful response without a server. That mock does not demonstrate a real connection loss.

### Try a real server

Connect an Android phone or emulator with the dev host installed. Start the app against the local endpoint:

```sh
twila dev --android examples/notes.twl --api https://api.example.com=http://localhost:8788
```

In another terminal, from the same repository root:

```sh
twila drive type "Write a note" "Buy kenkey"
twila drive tap "Save"
twila drive wait "1 waiting to sync"
```

The server is still stopped. The app saves the note locally and displays the offline message when the request fails. Start the server in a third terminal:

```sh
python3 bench/syncserver.py
```

Then use `twila drive wait "All synced" 10` to observe the retry succeed. The Android dev command sets up `adb reverse` for the localhost server, and the API redirect applies before the first screen launches. Redirects are applied before matching mocks, so this localhost URL does not match the companion mock's original `https://api.example.com/notes` URL.

The test server stores notes in memory and uses the note ID to avoid inserting a duplicate on retries. Restarting the server clears its data. The [S24 demo record](../bench/results/2026-12-04-phase4-exit.md#demo-offline-first-app-syncs-on-reconnect) also covers force-stopping and reopening the app while the server was down.

### Use iOS or run native UI tests

With the [iOS dev host](../hosts/ios/README.md) installed, the same example runs on a connected iPhone or the simulator:

```sh
twila dev --ios examples/notes.twl
twila dev --ios examples/notes.twl --simulator
twila test --ios examples/
twila test --ios --simulator examples/
twila test --android examples/
```

For a real server on iOS, append `--api https://api.example.com=http://localhost:8788` to the dev command. The simulator shares the Mac's network; a real iPhone uses the Mac's address over Wi-Fi. Driver commands operate on the native platform selected by that dev session.

## Platform interaction and native fixtures

Dodge now has Android and iOS canvas hosts, packaged assets and native sound. Follow the [games guide](../site/docs/docs/games.md) to rebuild the dev host and run it; benchmark exit checks remain separate.

The runtime also includes two focused fixtures outside this directory:

- [`viewargs.twl`](../crates/twila-runtime/fixtures/viewargs.twl): search, segmented selection, horizontal paging, keyboard modes, pull to refresh and row actions. Search changes a match count; this fixture deliberately still lists all payees.
- [`natives.twl`](../crates/twila-runtime/fixtures/natives.twl): custom synchronous and asynchronous module calls, a native view event and built-in haptics. Preview calls are mocked or empty; a release app needs the matching native implementations.

The site explains these in [Platform interactions](../site/docs/docs/platform-interactions.md) and [Native modules](../site/docs/docs/native-modules.md).

## The Phase 0 list, and where each landed

- [x] Login: the sign-in screens in [bank/](bank/README.md) (PIN, phone number mask, Apple and Google) and [chat/](chat/README.md) (an SMS code)
- [x] Tabs: [bank/](bank/README.md) and [chat/](chat/README.md)
- [x] Settings: [chat/](chat/README.md)'s settings screen
- [x] Gallery: `gallery.twl`, an image grid with loading, caching, pinch to zoom and the photo picker
- [x] Chat: [chat/](chat/README.md), and the benchmark in `bench/chat.twl`
- [x] `quiz.twl`: a casual game using only native views (no canvas)

Changing an example after Phase 0 means changing the language. Record why in `docs/08-decisions.md`.
