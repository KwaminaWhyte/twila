# Examples: the target programs

These programs define what Kente v0 must accept **exactly as written**. They're the acceptance tests for the compiler: CI type-checks them from Phase 1, runs them headless from Phase 2 and on devices from Phase 3.

| File | Exercises |
|---|---|
| `counter.kn` | `app`, `state`, `view`, string interpolation, `if` in views, buttons |
| `todos.kn` | `type` with defaults, `stored state`, `derived`, bindings (`$`), `component` with `bind`, native recycled `List`, methods |
| `checkout.kn` | `use`, `enum` with payloads, typed errors (`!`, `try`, `catch`), `async` handlers, `match` in views, `screen` params, `start`, `back`, a hosted card page (`Browser.checkout`), Apple Pay and Google Pay (`Pay.available`, `Pay.request`), `willCheckout` and `willPay` in tests |
| `news.kn` | a paged `List` that loads more at the end (`more:`), `RichText` from an article's HTML with links opened in the app, `http` with mocks, `scrollToEnd` in tests |
| `notes.kn` | offline-first sync: `stored state` as a queue, `http.post` with `catch`, a retry loop in `on appear`, `if let` |
| `dodge.kn` | `game`, `canvas`, `on tick`, entities (`Sprite`), `Timer`, `input.tilt`, `Sound`, app-wide `stored state`, `go`, `replace`, mixing native screens with a game |
| [bank/](bank/README.md) | a project folder (code in `app/`, entry `app/app.kn`, beside `kente.toml` and `mocks/`): labelled `Tab` wrappers around components with mapped icons, pushed and replaced screens, `List` with search, refresh and swipe actions, segmented pickers, `$app` bindings, `http` with mocks, a built-in `Chart` with a picked bar, a budget ring and QR codes, receipts shared as pictures (`Share.image`), trips followed with `on visit` and travel data as an eSIM (`ESim.install`), a home screen balance `widget` and a transfer Live Activity (`Widgets.update`, `LiveActivity.start`) |

## Offline-first Notes

`notes.kn` keeps unsent notes in `stored state`. An `on appear` loop sends the oldest waiting note, then marks it synced after an HTTP 200 response. A failed send waits three seconds before trying again. This retry policy is written in the example, rather than provided by an automatic sync service.

With a locally built `kente` on your PATH, run these commands from the repository root:

```sh
kente check examples/notes.kn
kente test examples/notes.kn
kente dev --web examples/notes.kn
```

The companion `notes.mocks.json` is loaded automatically, so the test and preview can receive a successful response without a server. That mock does not demonstrate a real connection loss.

### Try a real server

Connect an Android phone or emulator with the dev host installed. Start the app against the local endpoint:

```sh
kente dev --android examples/notes.kn --api https://api.example.com=http://localhost:8788
```

In another terminal, from the same repository root:

```sh
kente drive type "Write a note" "Buy kenkey"
kente drive tap "Save"
kente drive wait "1 waiting to sync"
```

The server is still stopped. The app saves the note locally and displays the offline message when the request fails. Start the server in a third terminal:

```sh
python3 bench/syncserver.py
```

Then use `kente drive wait "All synced" 10` to observe the retry succeed. The Android dev command sets up `adb reverse` for the localhost server, and the API redirect applies before the first screen launches. Redirects are applied before matching mocks, so this localhost URL does not match the companion mock's original `https://api.example.com/notes` URL.

The test server stores notes in memory and uses the note ID to avoid inserting a duplicate on retries. Restarting the server clears its data. The [S24 demo record](../bench/results/2026-12-04-phase4-exit.md#demo-offline-first-app-syncs-on-reconnect) also covers force-stopping and reopening the app while the server was down.

### Use iOS or run native UI tests

With the [iOS dev host](../hosts/ios/README.md) installed, the same example runs on a connected iPhone or the simulator:

```sh
kente dev --ios examples/notes.kn
kente dev --ios examples/notes.kn --simulator
kente test --ios examples/
kente test --ios --simulator examples/
kente test --android examples/
```

For a real server on iOS, append `--api https://api.example.com=http://localhost:8788` to the dev command. The simulator shares the Mac's network; a real iPhone uses the Mac's address over Wi-Fi. Driver commands operate on the native platform selected by that dev session.

## Platform interaction and native fixtures

Dodge now has Android and iOS canvas hosts, packaged assets and native sound. Follow the [games guide](../site/docs/docs/games.md) to rebuild the dev host and run it; benchmark exit checks remain separate.

The runtime also includes two focused fixtures outside this directory:

- [`viewargs.kn`](../crates/kente-runtime/fixtures/viewargs.kn): search, segmented selection, horizontal paging, keyboard modes, pull to refresh and row actions. Search changes a match count; this fixture deliberately still lists all payees.
- [`natives.kn`](../crates/kente-runtime/fixtures/natives.kn): custom synchronous and asynchronous module calls, a native view event and built-in haptics. Preview calls are mocked or empty; a release app needs the matching native implementations.

The site explains these in [Platform interactions](../site/docs/docs/platform-interactions.md) and [Native modules](../site/docs/docs/native-modules.md).

## To add in Phase 0

- [ ] `login.kn`: form validation, secure text field, focus handling
- [ ] `tabs.kn`: native tab bar with three screens
- [ ] `settings.kn`: toggles, pickers, theme switching, dark mode
- [ ] `gallery.kn`: image grid, image loading and caching, `background {}` thumbnails
- [ ] `chat.kn`: the benchmark app (message list, incoming message every second)
- [ ] `quiz.kn`: a casual game using only native views (no canvas)

Changing an example after Phase 0 means changing the language. Record why in `docs/08-decisions.md`.
