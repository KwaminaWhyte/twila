# 02 — Language Design

## Design rules

1. **Reads like a description of the app.** `state`, `view`, `on tap`, `go Checkout`.
2. **One obvious way.** If two features overlap, one goes.
3. **Familiar first.** Borrow from Swift, Kotlin, TypeScript and Rust where it helps (humans and AI models already know them). Invent only where it buys real clarity.
4. **No surprises.** No null, no exceptions, no implicit conversions, no inheritance, no macros, no global mutable state.
5. **The compiler can always explain itself.** Types are explicit at boundaries (function signatures, component params, `pub` items), inferred everywhere else.
6. **Braces, not indentation.** Copy-paste safe, AI-safe, formatter-friendly (see ADR-007).

---

## 1. The basics

```twl
let name = "Ama"            // immutable; type inferred as String
var taps = 0                // mutable Int
let ratio: Float = 0.75     // explicit type
let big = 1_000_000

let greeting = "Hello, {name}! You tapped {taps} times."
let poem = """
  Multi-line strings
  strip the shared indentation
  """
```

- Types: `Int` (64-bit, overflow traps), `Float` (64-bit), `Bool`, `String` (UTF-8, counted in the characters a person sees: `"👍🏽".count` is 1), `Id`, `Date`, `Duration`, `Money`, `Color`, `Point`, `Range<T>`, `List<T>`, `Map<K, V>`, `Set<T>`
- No implicit conversions: `taps.toFloat()`, `ratio.round()` (too big for an `Int` traps; "not a number", as `0.0 / 0.0` gives, is 0). Number *literals* adapt to the expected type (`let x: Float = 2` is fine); variables never convert silently.
- No semicolons. One statement per line.
- Operators: `+ - * / %`, `== != < > <= >=`, `&& || !`, `??`. Comparisons don't chain.
- Ranges are values: `1..10` includes 10, `0..<n` stops before `n`. A range of whole numbers works as the list of them: `(1..12).map { "Month {it}" }`; `contains` works on any range: `(0.0..1.0).contains(x)`.
- Dates and durations: `later - start` is a `Duration` (`.minutes`, `.days`); `due + time.days(3)` and `due - d` are dates.
- Collections: `[1, 2, 3]` is a list, `["a": 1, "b": 2]` a map, `[]` and `[:]` empty ones. `list[i]` outside the list traps (a bug, like overflow); `list.get(i)` and `map[key]` give an optional. `a + b` joins lists (`stories += page.items`); `names.join(" / ")` makes text (`", "` by default). `txns.sorted(by: .date).reversed().take(5)` is the five newest. `max()`, `min(by: .price)` and `indexOf(x)` are `none` when there's none; `xs.reduce(0) { sum, x in sum + x }`; `unique()` and `set.toList()` keep the order.
- A `Set` holds each item once, a literal too (`[1, 1]` is one item). Sets and maps are equal whatever order things went in.
- `"{value}"` shows any value, for a `log`: `Item(title: "Bread", done: false)`, an enum case by its name, an entity by its type's.
- Text: `name.take(2)` is its first two characters; `word.split("")` is all of them; `name.endsWith(".pdf")`; `q.urlEncoded()` escapes it for a web address.
- `(x, y)` is a `Point` literal (two `Float`s), e.g. `at: (180, 560)`. There are no general tuples.
- `Location(latitude: 5.6037, longitude: -0.187)` is a place on Earth, in degrees (north and east positive). A `Map` takes one.
- Loops: `for x in xs { }`, `while cond { }`, with `break` and `continue`. `for i, x in xs` (index, item), `for k, v in map`, `for _ in 0..<3`.
- Names may use any Unicode letters (`let ɔdɔ = 1`). Comments are `//`; `///` documents the item below it.

## 2. Types (values)

```twl
type User {
  id: Id
  name: String
  email: String?              // optional: may be missing
  joined: Date = Date.now()   // default value
}

let ama = User(id: Id.new(), name: "Ama", email: none)
let renamed = ama.with(name: "Ama K.")   // copy with one change
```

`type`s have **value semantics**: assignment copies (cheaply, copy-on-write). No one can change your copy behind your back.

Methods go inside the body and can read fields, call the type's methods and `with(...)` directly:

```twl
type User {
  name: String
  email: String?

  fn contact() -> String {
    email ?? name
  }
}
```

A `type`'s methods can't change its fields (return a changed copy with `.with(...)`); an `entity`'s methods can. `enum`s can have methods too.

## 3. Enums (tagged unions)

```twl
enum Status {
  idle
  loading
  loaded(items: List<Item>)
  failed(message: String)
}
```

## 4. Optionals: no null, ever

```twl
let email = user.email ?? "no email"
if let e = user.email { send(to: e) }
let lower = user.email?.lowercase()
```

## 5. Match (always exhaustive)

```twl
match status {
  .idle, .loading => Spinner()
  .loaded(items)  => ItemList(items)
  .failed(msg)    => ErrorBanner(msg)
}
```

Forget a case and the compiler lists the missing ones and offers to add them.

- One arm per line. Several patterns can share an arm: `.idle, .loading =>`
- Payloads bind by position (`.failed(msg)`); write the label to be explicit: `.failed(message: msg)`
- `_` matches everything not listed yet
- Text matches text. A `{name}` in a text pattern takes what's there, as a new `String`: `"card/{last4}" => showCard(last4)`. Each name takes at least one character; put some text between two names (E0131). A `match` on text always needs a `_` arm
- One case: `if let .loaded(x) = s { }`
- An arm with several lines uses a block:

```twl
match status {
  .failed(msg) => {
    log(msg)
    status = .idle
  }
  _ => back
}
```

## 6. Functions and calls

```twl
fn greet(name: String, excited: Bool = false) -> String {
  if excited { "Hello, {name}!" } else { "Hello, {name}." }
}

greet("Kofi", excited: true)
```

- **Call rule:** the first argument may be positional; every other argument is named. (One rule, no exceptions, easy for humans and models.)
- The last expression is the result; `return` is for early exit.
- A function can call itself about 400 deep before it traps ("calls itself too deeply"): the stack on a phone is small. Use a loop and a list for more.
- **Trailing block:** a final closure argument goes after the call: `Button("Save") { save() }`
- **Closures:** `{ x in x * 2 }`, or `it` for a single parameter: `todos.filter { it.done }`
- **Key-path shorthand:** `users.map(.name)`, `cart.sum(.price)`, `List(todos, sort: .created)`
- **Function types:** `fn(Todo) -> Bool`, `fn()`, `fn(Id) async -> User ! HttpError`. A component can take one as a parameter: `component SaveButton(onSave: fn())`
- **Long chains** continue on the next line with a leading dot:

```twl
let names = users
  .filter { it.active }
  .map(.name)
```

## 7. Errors: typed, visible, impossible to ignore

```twl
fn loadUser(id: Id) async -> User ! HttpError {
  let res = try await http.get("/users/{id}")
  try res.json<User>()
}
```

- `T ! E` means "gives a `T` or fails with an `E`"
- `try` passes the failure up to the caller
- `catch` handles it on the spot:

```twl
let user = await loadUser(id) catch e {
  status = .failed(e.message)
  return
}
```

- `throw .taken` fails with your own error, in a fn marked `! SignUpError`; `catch` needs no `try` before the call

- Calling something that can fail without `try` or `catch` is a **compile error** (E0302)
- `try` and `await` apply to the one call after them
- A function with no result can still fail: `fn save(todo: Todo) async ! StorageError`. The order is always `async -> T ! E`.
- The name after `catch` is optional, and the block can give a fallback value instead of leaving: `let n = Int.parse(text) catch { 0 }`
- Decoding is typed: `res.json<User>()` and `json.decode(text)` build a real `User` (the type comes from `<User>` or from where the value goes). Missing fields take their defaults, or `none` if optional; anything else that doesn't fit fails with where it is: "`.lines[0].qty` should be a whole number, but it's text". An enum case is its name (`"open"`), or `{"case": "shipped", "carrier": "DHL"}` when it has fields. A `Date` is ISO 8601 text (a day with no time, `"2026-12-04"`, is that day where the phone is) or seconds since 1970; `Money` is `{"amount": 12.5, "currency": "GHS"}` or `"GHS 12.50"`. A `Duration` is a number of seconds. `json.encode` writes the same forms, so encode then decode gives the value back.
- Bugs and impossible states use `fail("reason")`. In a test, `expect(cond)` fails it unless `cond` holds, saying what each side of a comparison was: `expect(bank.handedOff() == ["called 0302000000"])`. In release builds, a crash boundary around each screen shows a recovery UI instead of killing the app.
- **Crash reports and the log** (ADR-029). Every crash leaves a report: when, which screen, the message, the functions it went through with the `.twl` file and line each starts on (`Send.pay (send.twl:29)`), and the app's last `log(...)` lines. `log("transfer failed: status {e.status}")` writes a line: `twila dev` shows it, and every build keeps the last 100 for reports. Phones keep reports in the app's files (`twila crashes` reads Android's). The app's `on crash(report)` gets each one to send where it likes, your own server; a report it didn't finish with (the app closed, or the handler crashed) comes again at the next launch, three times at most.

  ```twl
  app Bank {
    on crash(report) {
      await api.post("/crashes", json: ["screen": report.screen, "report": report.text]) catch e {
        return
      }
    }
  }
  ```

## 8. Async and threads, safe by construction

```twl
on tap {
  let user = await loadUser(id) catch e { return }   // handlers may await directly
  name = user.name
}

let thumbs = await background {                       // runs on a worker thread
  photos.map { it.resize(to: 200) }
}
```

- **Tasks belong to the screen that started them.** Leave the screen and they're cancelled. A finished request can never update a screen that's gone: what it sets there is dropped.
- **`background { }`** is the only way onto another thread. Only values (`type`, `enum`, primitives) can go in or come out. `entity` and UI state can't, and the compiler enforces it. **Data races are impossible.**
- UI code runs on the main thread, compiled, in the same frame as the event.

### Network requests

```twl
use http

let api = http.client(base: "https://api.ridge.bank", headers: ["Authorization": "Bearer {token}"], timeout: 10, refresh: renew)

let res = try await api.get("/rates", query: ["day": "today"], retries: 3)
let sent = try await api.post("/transfers", json: payment, headers: ["Idempotency-Key": key])
let up = try await http.upload("https://files.ridge.bank/receipts", files: ["receipt": photo], fields: ["note": "lunch"], progress: { p in uploaded = p })
let pdf = try await api.download("/statements/2026-11", to: "statements/nov.pdf", progress: { p in got = p })
```

- `http.get`, `post`, `put`, `patch` and `delete` (`json:` for the body) each take `query:` (escaped onto the address), `headers:`, `timeout:` (seconds per try, 15 unless said) and `retries:`. The result is a `Response` (`status`, `headers` with lowercase names, `text()`, `json<T>()`) or an `HttpError` (`message`, `status`; 0 when no answer came: offline, timed out, unreachable). `message` is fit to show as it is: the server's own reason when its answer gives one (`{"error": "Card declined"}` or a short line of text), else a sentence for the status ("Something went wrong on the server. Try again in a moment.").
- **Retries** happen when no answer comes or the server is busy or down (408, 429, 500, 502-504): after 0.5 s, then 1 s, 2 s, or the server's `Retry-After`. GET, PUT and DELETE try twice more unless said; POST and PATCH only when the call gives `retries:`, since sending a payment twice is worse than failing once.
- **`http.client(base:)`** keeps a server's address, `headers`, `timeout` and `retries` for every call through it; a call's own options win. Its `headers` and `refresh` go only to its own server (the `base`'s scheme, host and port): a full address elsewhere (`api.get("https://cdn.other.com/x")`) goes without them, so a token never leaks to another site (ADR-049). `refresh:` is an `async` function giving new headers: on a 401 it runs once, its headers replace those of the same name, and the request goes again. If it fails, the request fails with the 401.
- **`http.upload(url, files:, fields:)`** sends a multipart form: `files` maps each field to a file in the app's folder or one the camera gave. **`http.download(url, to:)`** saves the body to a file in the app's folder. Both take `progress:`, a function that hears how far it has got, 0 to 1.
- **Cancelled with the screen.** A request still out when its screen goes away is stopped on the phone, not just ignored.
- **Cached answers.** `api.get("/rates", cache: 300)` keeps the answer for 300 seconds, in storage. A call within them gets it at once, with no request. After them it still comes at once, and the request goes too: if the server's answer differs, the lines after `await` run again with it, so the screen shows it (stale while revalidate). Offline, the kept answer comes instead of an error. `res.cached` says it came from the cache. Keep the lines after a cached `await` to showing what came, since they may run twice.
- **Writes made offline.** `api.post("/transfers", json: t, queue: true)` (also `put`, `patch`, `delete`) sends as usual when it can. When it can't (offline, or the server can't be reached) it's kept, in storage, and the call gives a `Response` with `queued` true at once. Kept writes go in order when the phone is back online, even after a restart; one the server turns down (a 4xx) is dropped, one with no answer or a busy server waits for the next try. A write that timed out may have arrived, so it fails as usual. `http.queued()` is how many wait; views that ask draw again. Give each write an `Idempotency-Key` header so the server can tell a repeat.
- **Online or not.** `device.online()` is whether the phone has a connection (NWPathMonitor on iOS, ConnectivityManager on Android, `navigator.onLine` in the web preview). Views that ask draw again when it changes.
- **Sockets and server-sent events** stay open and hear what the server sends:

```twl
screen Chat {
  state messages: List<String> = []
  state socket: Socket? = none
  view {
    if socket?.status != .open { Text("Connecting…") }
    for m in messages { Text(m) }
    Button("Say hi") { socket?.send("hi") }
  }
  on appear {
    socket = http.socket("wss://chat.ridge.bank/room", receive: { m in messages.append(m.text()) })
  }
}
```

  `http.socket(url, headers:, receive:)` is a WebSocket; `http.events(url, headers:, receive:)` (or a client's `api.events(path)`,) reads `text/event-stream`. `receive` hears a `Message`: `event` (an event stream's event name, else "message"), `text()` and `json<T>()`. `status` is `.connecting`, `.open` or `.closed`; views that read it draw again. A socket's `send(text)` goes now, or once it's open again. When the connection drops it connects again by itself after 0.5 s, then longer, up to 30 s, and at once when the phone is back online; an event stream says the last event's id (`Last-Event-ID`). It closes with the screen that opened it (an app's stays open), or with `close()`.
- **Mocks** (`app.mocks.json` beside the app, then each `.json` file in `mocks/`) answer any method with any status: `{"method": "GET", "url": "https://api.ridge.bank/rates", "status": 503, "times": 1, "headers": {"Retry-After": "1"}, "delay": 0.5}`. The longest `url` that starts the request wins. `times` answers that many requests; `"request": {"email": "a@example.com"}` answers only requests whose JSON body has those fields, before a mock without them; `"offline": true` never answers; a `delay` over the call's `timeout` times out. `launch(Main(), offline: true)` starts offline; `bank.goOffline()` (requests fail, new ones get no answer, sockets drop) and `bank.goOnline()` switch it, as `twila drive offline on` does. Sockets and event streams: `{"socket": "wss://chat.ridge.bank", "messages": [{"body": "hi", "delay": 1}]}` or `{"events": "https://api.ridge.bank/live", "messages": [{"event": "credit", "body": {...}, "delay": 2}]}` send each message once, its `delay` after connecting (connecting again carries on). A test sends one with `bank.receive(json.encode(credit), from: "https://api.ridge.bank/live", event: "credit")`. `bank.wait(30)` (`twila drive pass 30`) passes 30 seconds at once: sleeps end, retries and reconnects go, caches age, `date.now()` moves.

## 9. Interfaces and generics

```twl
interface Priced {
  price: Money
}

fn total<T: Priced>(items: List<T>) -> Money {
  items.sum(.price)
}
```

No inheritance. Types conform to interfaces structurally or with `type Product: Priced { ... }`.

## 10. Entities (reference types, use sparingly)

```twl
entity Player {
  var x: Float
  var y: Float
  var hp: Int = 3
}
```

An `entity` has identity and shared mutation. Use one for game objects and live shared models. Default to `type`.

### Stored entities: records kept on the phone

`stored entity` keeps its records in SQLite on the phone, beside stored state (ADR-027). The entity's name is its table:

```twl
stored entity Payee {
  id: Id = Id.new()
  indexed var name: String
  var phone: String
  var starred: Bool = false
}

Payee.insert(Payee(name: "Ama Mensah", phone: "0244 123 456"))
let found = Payee.filter { it.name.contains(query) }.sorted(by: { it.name })
if let ama = Payee.find { it.name == "Ama Mensah" } {
  ama.starred = true          // saved at the end of the event
}
```

- A table works like a list of its records: `Payee.all`, `Payee.count`, `Payee.isEmpty`, `Payee.get(id)`, `Payee.filter { }`, `Payee.find { }`, `Payee.count { }`, `Payee.contains(p)`. `Payee.insert(p)` adds a record, or replaces the one with its id; `Payee.remove(p)`, `Payee.removeWhere { }` and `Payee.clear()` take them away. A `Payee(...)` that isn't inserted is a draft and isn't kept.
- Changing a field of a record the table holds saves it. Views and `derived` values that read a table show the change.
- Every stored entity has `id: Id`, which never changes (E0214), and fields of plain data: text, numbers, dates, ids, enums, records and lists of them, not other entities (keep their id, E0215).
- `indexed` makes queries on a field fast: in `Payee.filter { it.name == q }`, comparisons of an indexed field with a value (`==`, `!=`, `<`, `>`, `<=`, `>=`, `contains`, `startsWith`, joined with `&&`) are answered by SQLite. The rest of a test (`it.name.lowercase()`, `||`, fields that aren't indexed) is checked record by record, so the answer is the same either way. Index text, numbers, `Bool`, `Id`, `Date`, `Duration` or enum cases without values (E0216).
- Changing the fields moves the records over on the next launch: a removed field goes, a new one takes its default, and a renamed one says what it `was`: `var mobile: String was phone`. `twila check` writes `stored.lock` in the project folder (commit it) and stops changes saved records can't follow: a new field with no default that isn't optional, or a field whose type changed (E0217).
- Records live on the main thread, so `background { }` can't read them (E0503): read them first and send the values. Tests reach them through the app they `launch`, which starts with no records, as just installed.

## 11. Modules and packages

```twl
use http                         // standard library
use "charts" { Sparkline }       // package from twila.toml
use "./models" { User, Order }   // local file
```

- One file = one module. `pub` makes something visible outside it.
- **Packages** (ADR-035). A package is a folder with a twila.toml (`[package] name = "charts"`, `version = "1.2.0"`), `.twl` files and, if it needs them, `native/ios` and `native/android`. `use "charts" { Sparkline }` reads its `lib.twl`, `use "charts/bars" { Bars }` its `bars.twl`; only `pub` names can be imported. `use charts` is E0231, with a fix. `twila add` puts it in twila.toml's `[dependencies]` and writes `twila.lock` (commit it):

  ```toml
  [dependencies]
  charts = { git = "https://github.com/twila-pkgs/charts", version = "^1.2" }  # newest fitting tag
  sparkline = { git = "https://github.com/twila-pkgs/sparkline", tag = "v0.3.1" }
  ghphone = { path = "../packages/ghphone" }                                 # a folder
  money = "^2.0"                                       # from `[registry] index = "<git url>"`
  ```

  `twila add charts --git https://...`, `twila add ghphone --path ../packages/ghphone`, `twila add charts@^1.2` (registry), `twila remove charts`, and `twila install` (after a pull, or a line added by hand: E0232 until then). Ranges are Cargo's; the program gets one version of each package, the newest that fits everyone, and a conflict is E0233 with the `twila add` that fixes it. Release builds compile packages' Swift and Kotlin with the app's (§14).
- **Over-the-air updates** (ADR-035). A release app takes new code and assets from any static host: `[updates] url = "https://..."` in twila.toml, `twila publish-update --new-key bank.twl` once, then `twila publish-update bank.twl [--channel staging] [--rollout 10]` writes a signed bundle and the channel's `manifest.json` to upload. Apps switch at the next launch; an update that fails to reach its first screen twice is rolled back. `twila updates list`, `promote 3 --to production`, `rollout 50` and `rollback` edit the manifests. Native code, permissions and link schemes need a store build: `publish-update` refuses changes to them (E0234).
- `use http` brings in the module's name for its functions (`http.get(...)`) and its types by name (`HttpError`); the file's own `type Message` wins over the module's. `use money` brings `GHS` and the other currencies.
- `use "./models" { User }` reads `models.twl` next to this file. Files may import each other.
- **A project** keeps its code in `app/` (entry `app/app.twl`) and `twila.toml`, `assets/`, `locales/`, `mocks/` and `stored.lock` beside that folder, in the *project folder*. A lone `app.twl` with them beside it works too. Run in the project folder, commands find the app: `twila dev --web`.
- An app split into files is one program: the file with the `app` is its entry. Every file of it sees the app's `theme`, and `app.x` means that app (see [examples/bank](../examples/bank/README.md)). `twila check` given one file of an app checks the whole app. A `test` goes in the file of the screen it tests: `twila test app/app.twl` runs every test of the app, `twila test app/screens/send.twl` only that file's.
- **Environments** (ADR-028). `use env` and `env.apiBase` read a value from the `[env]` tables in the project's `twila.toml`. Each environment can give its own: `twila dev`, `run` and `test` use `dev`; `twila build android` and `ios` use `production` unless `--env staging` says. The checker knows every key and its type (E0220). A secret (an API key) goes under `[secrets]` and names the environment variable the build reads it from, or a line in `.env` (or `.env.staging`) beside twila.toml; keep those files out of git. A release build refuses to go without one; a dev build gives `""`.

  ```toml
  [env]                          # every environment
  apiBase = "https://api.ridge.example"

  [env.dev]
  apiBase = "https://api.example.com"

  [env.staging]
  apiBase = "https://staging.ridge.example"

  [secrets]
  mapsKey = "RIDGE_MAPS_KEY"     # read when building, never written here
  ```

  ```twl
  use env
  use http

  let api = http.client(base: env.apiBase)
  ```

  Values go into the app sealed, which stops secret scanners, not a person who takes the app apart. Keys that must stay secret belong on your server.
- **Analytics and feature flags** (ADR-030). `track("sent money", props: ["network": "mtn"])` hands an event to the app's `on track(event)` (`event.name`, `event.props`), which sends it to whatever analytics the app uses; a test sees the names with `app.tracked()`. `use flags`, then `flags.enabled("newHome")` is a flag the app set with `flags.set(["newHome": true])`. Flags are kept between launches, a flag never set is off, and setting them draws every view again. A test sets them with `app.flags(["newHome": true])`.
- Every type a built-in gives can be named (`state alerts: PermissionStatus`, `fn size() -> TextStyle`); a module's own types need its `use` (`HttpError`).
- **Where names come from**, nearest first: locals (from the line that declares them to the end of their block), the fields and methods of the type you're in, the state, parameters and functions of the app/screen/component/game you're in, the file's own declarations, imports, then built-ins. Declarations, members and fields can be used above the line that declares them; locals can't.
- Built-ins with a narrower home: `input` only inside a `game`, `launch` only inside a `test`.
- A `let` inside a block may reuse an outer name until the block ends. Anything else declared twice in one place is an error (E0104).

---

## 12. Building UI

### Building blocks

| Keyword | What it is |
|---|---|
| `app` | The root. Has its own `view`, or `start SomeScreen` |
| `screen` | A navigable page with typed parameters. `go Checkout(cart: cart)` pushes, `replace GameOver(score: 3)` swaps the current screen, `back` pops, `back to Menu` pops to a screen |
| `component` | A reusable piece of UI |
| `game` | A canvas scene with a tick loop |
| `state` | Reactive value owned by this screen/component |
| `stored state` | Like `state`, but saved on the device automatically and restored on launch |
| `secure stored state` | Stored state for secrets (a session token, a PIN): kept in the Keychain on iOS, encrypted with the Keystore on Android |
| `derived` | Cached value computed from other state; recomputed only when its inputs change |
| `on …` | Lifecycle and events: `on appear`, `on disappear`, `on change(query)` (below), `on resume` and `on background` (the app came back to the front or went behind; they run on the `app` and the top screen), `on location(here)` (where the phone is, below), `on tick(dt)` (`dt` is seconds, a `Float`). In a `component`, `on tap` makes the whole component tappable. In the `app`, `on open(link)` runs when a link opens the app, `on pushToken(token)`, `on push(message)`, `on backgroundRefresh`, `on region(crossing)` and `on visit(place)` when the phone wakes it, and `on purchase(t)` when a purchase completes outside `Store.buy` (below). On the app or a screen, `on found(device)` and `on reading(r)` hear Bluetooth (below) |
| `fn` inside a screen | A method that can read and change that screen's state |

State declared on the `app` is shared by every screen as `app.name` (e.g. `app.best` for a high score).

**Reacting to a change.** `on change(query) { ... }` runs after an event leaves `query` different: state, a parameter (a component's changes when its caller draws it again), `app.x`, or several (`on change(source, sort)`). It doesn't run for the first value. A newer change cancels a run still waiting, so a search debounces itself:

```twl
on change(query) {
  await time.sleep(0.3)
  results = await api.search(query) catch e { return }
}
```

**Secrets.** `secure stored state` reads and changes like any state, survives restarts like stored state, and is kept apart from it, in the phone's keystore:

```twl
app Bank {
  secure stored state session: String? = none   // set at sign-in, `none` at sign-out
}
```

It holds plain data: text, numbers, records, enums and lists of them, not entities or functions (E0213). Setting it to `none` removes it; so do `storage.clear()` and deleting the app, on iOS as well. Tests, previews and `twila dev --web` keep it in memory, so every `launch(...)` starts without it.

**Biometric unlock.** `Biometrics.kind()` is `.face`, `.fingerprint`, or `none` when the phone has nothing set up. `await Biometrics.check(reason: "Unlock Ridge Bank")` asks for Face ID, Touch ID or a fingerprint and gives `true` when it's the person; `false` when it isn't, they cancel, or nothing is set up (the app's own PIN is the fallback). A test says how it turns out: `bank.biometrics(.pass)`, `.reject` or `.unavailable` (the default, as in a preview), and `kind: .fingerprint` for a fingerprint reader.

```twl
if app.session != none {
  if let kind = Biometrics.kind() {
    Button(if kind == .face { "Unlock with Face ID" } else { "Unlock with fingerprint" }) {
      if await Biometrics.check(reason: "Unlock Ridge Bank") { enter() }
    }
  }
}
```

**Sign-in with Google, Apple or any OpenID Connect provider** (ADR-033). `await Auth.signIn("google")` shows the provider's page in the phone's sign-in browser (PKCE) and gives a `Credential`: `user` (the provider's id for the person), `email`, `name`, `idToken` (for your server to check), `accessToken`, `refreshToken`, `expires`. It's `none` when the person closes the page, and fails with an `AuthError` when the provider says no or no answer comes. `Auth.signIn("apple")` is Apple's own sheet on an iPhone (`idToken` and a one-time `code` for your server; no access token). Elsewhere `Auth.available("apple")` is false: show the button only where it's true. `await Auth.refresh(credential)` gets new tokens with the refresh token, without asking. Keep it in `secure stored state`.

```twl
if Auth.available("google") {
  Button("Continue with Google") {
    let who = await Auth.signIn("google") catch e {
      error = "We couldn't sign you in. Try again, or use your PIN."
      return
    }
    if let w = who {
      app.linked = w   // secure stored state linked: Credential? = none
      enter()
    }
  }
}
```

Providers are set up in twila.toml, not in code; a provider named in quotes that twila.toml doesn't have is E0221. Google and Apple know their own addresses; any other provider gives its `issuer` or `authorize` and `token`. `client` is the app's client id; `ios`, `android` and `web` (the preview's) override it per platform. Sign-in comes back to `[app] scheme` (`ridge:/auth`), or `redirect`; Google's to its client id reversed. `twila build` registers these schemes on both phones, and the Sign in with Apple capability for `[auth.apple]`.

```toml
[app]
scheme = "ridge"

[auth.google]
client = "1234-abcd.apps.googleusercontent.com"   # an iOS client: it works on both phones

[auth.apple]                                      # nothing more on an iPhone

[auth.ridge]
issuer = "https://login.ridge.example"
client = "ridge-app"
web = "ridge-preview"                             # the web preview's
scopes = "openid profile email offline_access"
```

Tests never open a browser: `bank.willSignIn("google", email: "efua@example.com")` makes the next sign-ins with Google pass as that person; `outcome: .cancel`, `.reject` and `.unavailable` (which makes `Auth.available` false) turn out the other ways. A sign-in a test didn't answer is cancelled. Each sign-in shows in `bank.handedOff()` as `sign in with google`; `twila drive willSignIn google cancel` does the same.

### Built-in views (all map to real native controls)

Layout: `Column`, `Row`, `Stack`, `Grid`, `Scroll`, `List` (virtualized via `RecyclerView` / `UICollectionView`), `Spacer`, `Divider`
Content: `Text`, `Image`, `Icon`, `Spinner`, `Progress`, `Banner`, `Badge`, `Link`, `Video`, `Lottie`, `Chart`, `QRCode`
Input: `Button`, `TextField`, `TextArea`, `Toggle`, `Checkbox`, `Slider`, `Stepper`, `Picker`, `DatePicker`
Structure: `Screen` (native nav bar), `Tabs` (native tab bar), `Tab`, `Sheet`, `Alert`, `Menu`
Games: `Canvas` (embeds a `game` inside any UI)

`Badge("3")` is a small pill in the theme's `primary` color (`background:` and `color:` change it); in a `Stack` over an icon, `place: .topTrailing` puts it on the corner. `Link("Fees", to: "https://ridge.example/fees")` is underlined text that opens a web address, `mailto:` or `tel:` link in the phone's own app.

`Stepper("Guests: {guests}", value: $guests, range: 1..10)` is a label with − and + that change a whole number by `step:` (1 unless given) within `range:`; at an end, that button dims. `Slider(value: $volume, range: 0..10)` slides across its `range:` the same way. A test sets a stepper by its label: `enter("5", into: "Guests")`.

`DatePicker("Day", date: $day)` picks a date with the system's own picker; `shows: .time` picks the time of day instead (the date stays), and `shows: .dateAndTime` both. The label shows the pick the phone's way: "7 Dec 2026", "10:30 PM".

`Image("https://…/ama.jpg", description: "Ama's photo", width: 64, height: 64, radius: 32)` shows a picture from the web or an asset's name (`Image("logo.png")`). In dark mode an asset's `~dark` twin shows instead when there is one (`assets/logo~dark.png`, ADR-047). Once loaded it's kept on the phone, so it shows at once next time and offline. While it loads its frame pulses softly on the theme's surface color; if it can't load, a picture glyph shows instead. Once loaded, only the picture shows, so a logo's clear parts show what's behind it; a `background:` stays. `description:` is what a screen reader says, and what a test finds it by; leave it out for decoration. `fit:` takes the same `Fit` as a game's canvas: `.cover` (the default) fills the frame and crops, `.contain` shows the whole picture, `.fill` stretches it.

`Video("https://ridge.example/how-to-send.mp4")` plays a video from the web or the app's assets with the phone's own player and controls. It's 16:9 unless given a `height:`. `autoplay: true` starts it muted (tap for sound); `loops: true` plays it again from the start. It pauses when it leaves the screen.

`Map(center: $here, zoom: 12, pins: branches.map { Pin(it.name, location: it.location, subtitle: it.hours) }, pick: { pin in picked = pin.title })` shows the phone's map around `center`, with a pin at each `Pin`. `$here` (a `state` holding a `Location`) follows the person as they pan, and setting it moves the map there. `zoom` is how close: 3 a continent, 10 a city, 14 (the default) a neighbourhood, 18 a street. Tapping a pin shows its title and runs `pick:` with it. Like a `List`, a map takes the space left unless given a `height:`. A pin's title is what a screen reader says and what a test finds: `app.sees("Osu branch")`, and `app.tap("Osu branch")` taps the pin. `route: places` draws a line through a `List<Location>` in the theme's `primary`, under the pins, and `Pin(..., color: .danger)` colors a pin (ADR-061). iOS draws Apple's maps; Android and the web preview draw MapLibre with OpenFreeMap's tiles, which need no key; `[maps] style = "https://..."` in twila.toml picks another MapLibre style (ADR-021).

`Lottie("success.json")` plays a Lottie animation from the app's assets or the web, with Airbnb's player on each platform (ADR-031). It plays once when it shows; `loops: true` plays it again and again, and `playing: false` holds it still. It's square unless given a `height:`, with the picture fitted inside. With reduced motion it shows its last frame. A screen reader skips it unless it has `says:`.

`Chart(usage, labels: days, style: .bar, selection: $day)` draws values as bars, a line (`.line`) or a filled line (`.area`), each over its label, scaled from 0 to the largest. It's as wide as it's given and 180 points tall unless given a `height:`, drawn in the theme's `primary` color unless given `color:`. With `selection:` (a `state` holding an `Int?`), tapping a bar or point picks its index, and tapping it again lets go (`none`). A screen reader says the chart first ("Data used, 7 bars, lowest 0.2, highest 1.4"), then each value with its label ("Mon, 0.4"), and picks one with a double tap. A test taps a bar by its label: `app.tap("Mon")`. It grows in the first time it shows, unless motion is reduced (ADR-042).

```twila
state day: Int? = none

Chart([0.4, 1.2, 0.2, 1.4], labels: ["Mon", "Tue", "Wed", "Thu"], selection: $day, says: "Data used")
Progress(0.62, style: .ring, label: "3.1 GB left")
QRCode("LPA:1$smdp.example.com$ABC123")
```

`Progress(0.62)` is a thin bar; `style: .ring` makes it a ring that fills clockwise from the top with `label:` in the middle (the percent without one), 120 points square unless given a `width:`. A screen reader says the label, then the percent: "3.1 GB left, progress, 62%".

`QRCode("LPA:1$smdp.example.com$ABC123")` draws a QR code of the text with the quiet zone scanners need: 200 points square unless given a `width:`, black on white unless given `color:` and `background:`. The runtime encodes it (medium error correction, the smallest size that fits), so every phone draws the same modules. A screen reader says "QR code" (or its `says:`); a test sees the text it encodes: `app.sees("LPA:1$smdp.example.com$ABC123")`.

`WebView("https://ridge.example/help")` shows a web page inside the screen, taking the space left like a `List` unless it has a `height:` or `aspectRatio:`, which it keeps (`aspectRatio: 1.78` for a video above a `Scroll`). Links stay inside it; `tel:` and `mailto:` links go to their apps. Only `http` and `https` addresses load. `headers:` go with every page it opens on the site of `url` (the same scheme, host and port), links followed inside it too, but never to another site: a YouTube embed needs `headers: ["Referer": "https://dl.news"]` (ADR-050).

`RichText(article.body, base: "https://news.example.com/", open: { l in Link.open(l.url) })` shows an article's HTML as the app's own views, not a web page (ADR-040): paragraphs, headings, bold, italic, underlined and struck words, links, quotes, lists, images, figures, tables, and YouTube or Vimeo cards. Scripts and styles are dropped; other tags show their words. A tapped link runs `open:`; without it, the phone opens it. Tests see the words and tap a link by its words.

`List(stories, more: { await next() }) { s in ... }` loads the next page when the last rows near the screen, never twice at once, with a spinner under the rows meanwhile (ADR-041).

`List(days, at: $first) { d in ... }` keeps `first` (an `Int`) at the first row showing, counted from 0: the list opens there, setting it scrolls there, and scrolling changes it, so a heading can follow the month on screen (ADR-057). A test goes to a row with `app.scrollTo(row: 40)`.

`Path(points, color: .primary, thickness: 4)` draws a line through a `List<Point>` as a pen would: a person's drawing (add each `d.location` in `on drag(d)`), a signature, a route (ADR-057). `smooth: false` keeps the corners, `closed: true` joins the ends and `fill:` colors the inside. Points are from the view's top left; one point is a dot.

`CameraView()` shows what the camera sees, live, inside the app's own screen (ADR-058); `front: true` is the camera facing the person. `await Camera.capture()` gives what it shows as a photo's path. It takes the space left unless given a `height:`, asks for `.camera` when it first shows, and is black until then; `Camera.available()` is `false` on an iOS simulator.

`Skeleton(lines: 3)` stands where text will be while it loads: grey lines that pulse (still, when the phone asks for less motion), the last one shorter. Screen readers say "Loading".

`x.format()` groups a number: "1,175.5"; `x.format(decimals: 2)` keeps that many places: "1,175.50". It writes it as the app's language does ("1 175,50" in French), as do `money.format()` and `date.format()` (see Languages below). `date.format(.long)` is "Tuesday, 8 December 2026"; also `.weekday`, `.time` ("2:30 PM"), `.dateAndTime` and `.relative` ("5 min ago", "yesterday", "in 3 days"). A view that reads the clock as it draws (`.relative`, `Date.now()`) draws again each minute while the app is on screen, and at once when it comes back from behind; nothing ticks when no view reads it (ADR-050).

`toast("Copied")` shows a short message near the bottom of the screen that goes away by itself after a couple of seconds (longer for more words); a newer one takes its place, and screen readers read it out. It's for news that needs no answer: "Saved", "3 new payments". Use a `Banner` for something the person must act on.

Layout args: `gap`, `padding`, `align`, `justify`, `width`, `height`, `grow`
Style args: `color`, `background`, `radius`, `border`, `dashed` (the border in dashes), `shadow`, `style` (theme token)

`bleed: true` runs a `List`, `Scroll`, `Image`, `CameraView`, `Map` or `Video` that reaches the edge on under the status bar and home indicator; what scrolls in it still starts and ends clear of them.

`shadow: 6` lifts a view that many points. A picture with clear parts and no background casts its own shape, as a sticker does.

What the platform does for a view comes as its arguments (ADR-018), so it looks and feels native everywhere:

```twl
Screen(title: "Payees", search: $query) {            // the native search field
  Picker("Period", selection: $period, options: ["Week", "Month"], style: .segmented)
  Scroll(.horizontal, paging: true) { Row(gap: 12) { for c in cards { CardView(c) } } }
  TextField("Amount", text: $amount, keyboard: .decimal)
  TextField("PIN", text: $pin, keyboard: .number, secure: true)
  List($payees, swipeToDelete: true,
       swipeActions: { p in Button("Star") { star(p.id) } },
       refresh: { await reload() }) { $p in Text(p.name) }
}
```

- A list of items is as tall as the room it's given, not its rows: straight in a `Screen`, or in a component that is, it fills the rest of the screen. A `Column` hugs what's in it, so a list in one has no room and shows nothing unless the column has `grow: 1` (or the list a `height:`); tests say so too.
- `List(refresh:)` is pull to refresh; the spinner stays until the `async` function returns. `swipeActions:` gives each row's buttons (`.destructive` ones go red); `swipeToDelete: true` adds Delete, which removes the row through the binding.
- `List(photos, columns: 3, gap: 4) { p in Image(p.url, aspectRatio: 1) }` lays rows out in columns, `gap:` apart: a gallery that only builds what's on screen, however many items. (`Grid` is for a few views written out.) With `sections:`, each section starts a new row.
- `List(txns, sections: { monthOf(it.date) }) { t in ... }` groups rows under titles: each run of rows with the same title is a section, and its title stays at the top while its rows scroll under it. Sort the items first; the list doesn't.
- `Screen(search:)` binds the screen's search field. Tests name it `"Search"`: `app.enter(text: "es", into: "Search")`.
- `Picker(style:)` is `.menu` (default) or `.segmented`. `Scroll(axis:)` is `.vertical` (default) or `.horizontal`; `paging: true` settles on whole pages.
- `TextField(keyboard:)` is `.text`, `.number`, `.decimal`, `.phone` or `.email`; `secure: true` hides what's typed.
- Forms: `error:` shows a message under the field in red, and a screen reader reads it with the field (`none`: it's fine). `mask: "### ### ####"` shapes what's typed (`#` a digit, `A` a letter, `*` either; anything else is written as it is). `autofill:` lets the phone fill it in: `.name`, `.email`, `.phone`, `.username`, `.password`, `.newPassword`, `.oneTimeCode` (the code from a text message), `.address`, `.postalCode`. The return key moves to the next field on the screen, in the order they're written; on the last it says Done and runs `submit:`. Number pads get a Next or Done bar above them. A test presses return with `submit("PIN")`.
  ```twila
  TextField("PIN", text: $pin, keyboard: .number, secure: true, error: if wrong { "That PIN isn't right." } else { none }, submit: { signIn() })
  ```
- Tests: `bank.refresh()` pulls the list down; `bank.swipe("Kofi", action: "Star")` taps a row's swipe action.

Controls are **platform-adaptive**: `Button` is a `UIButton` on iOS and a Material button on Android, `Tabs` is the native tab bar, `Screen(title:)` is the native navigation bar.

**Navigation stack.** `go Detail(id: x)` puts a screen on top of the one showing, which stays as it was underneath: its state, its tab bar's chosen tab and its scroll position. `back` (or the platform's own back) returns to it. A screen deeper than the first gets a back button in its navigation bar with nothing to write: a chevron on iOS, which also goes back on a swipe from the screen's leading edge, and Material's up arrow on Android, beside the system back gesture. A pushed screen slides in over the one it covers and slides away on `back`; `replace` swaps the top screen in place, and `back to Main` returns to the nearest `Main` below.

**How a screen is shown** is up to the screen (ADR-020): `Screen(title: "Airtime", presentation: .modal)`. `.push` (the default) slides in with a back button; `.modal` is a card from the bottom over the dimmed screen below, closed by dragging it down or its close mark; `.fullScreen` covers everything and closes with its close mark; `.sheet` covers the lower part, and tapping outside it or dragging it down closes it too; with `expands: true` the person can drag it up to full height and back. `transition:` picks the animation: `.platform` (the default: slide for a push, up from the bottom for the rest), `.slide`, `.fade`, `.slideUp` or `.instant`. One `go` can show a screen another way: `go Accounts() as .fullScreen`.

```twl
screen Forex {
  view {
    Screen(title: "Exchange rates", presentation: .sheet) { ... }
  }
}

QuickAction(icon: "creditcard", label: "Accounts") { go Accounts() as .fullScreen }
```

**Asking before leaving.** `Screen(confirmLeave: "Discard this payment?")` asks before the person leaves by any of the platform's ways (back, a swipe, a drag down, a tap outside), in its own dialog with **Discard** and **Keep editing**. Set it only when there is something to lose (`confirmLeave: if amount.isEmpty { none } else { "Discard this payment?" }`). A `back` in code doesn't ask: the program chose to leave.

`if await confirm("Delete this plan?", yes: "Delete", destructive: true) { ... }` asks in the same dialog.

Tests and `twila drive` go back as the person would: `bank.goBack()` (`twila drive back`) asks first like the back button, and `bank.dismiss()` (`twila drive dismiss`) closes the modal or sheet showing. The dialog's buttons are tapped by name: `bank.tap("Discard")`.

**Links.** `scheme = "ridge"` in twila.toml makes `ridge://...` links open the app; `domains = ["ridge.example"]` does the same for web links (universal links on iOS, app links on Android; the site serves the platforms' association files). The app's `on open(link)` gets a `Link`: `link.path` is what it points at (`card/9967`, without the scheme, domain, slashes at the ends or `?`), `link.query` the values after `?`, `link.url` the whole link. A link that launches the app runs once the app has started; one that comes while it runs, at once. The app decides what to do, often with a text pattern:

```twila
app Bank {
  on open(link) {
    match link.path {
      "card/{last4}" => showCard(last4)
      _ => {}
    }
  }
}
```

The app's own `fn`s are called from screens as `app.showCard(last4)`. A test opens a link with `app.open("ridge://card/9967")`; `twila drive open URL` does the same.

**Push notifications** (ADR-034). Three app events, no new syntax. `on pushToken(token)` gets the phone's push token (a `String`: APNs on iOS, Firebase Cloud Messaging on Android) at launch and whenever it changes; send it to your server. `on push(message)` runs when a push comes while the app is open: a `PushMessage` with `title`, `body`, `data` (a `Map<String, String>`) and `link`, which is `data["link"]` read as a `Link`. A message with a title shows as a banner too, open or closed. Tapping a notification opens its `link` through the app's `on open(link)`, the app closed or not, so a push opens a screen the way any link does. Showing notifications needs `Notifications.ask()` first; the token doesn't.

```twila
app Bank {
  on pushToken(token) {
    await api.post("/devices", json: ["token": token]) catch e { return }
  }
  on push(message) {
    if message.data["kind"] == "credit" { await reloadBalances() }
  }
  on open(link) {
    match link.path {
      "receipt/{reference}" => showReceipt(reference)
      _ => {}
    }
  }
}
```

iOS builds of an app with `on push` or `on pushToken` get the push entitlement. Android's come through FCM: put the app's `google-services.json` from the Firebase console beside twila.toml and name it, and `twila build android` adds FCM to that app only.

```toml
[push]
android = "google-services.json"
```

**Background refresh** (ADR-034). `on backgroundRefresh` runs when the phone gives the app a moment after it has left the screen: fetch what the next launch should show, warm the cache (`api.get("/rates", cache: 300)`), send what waits. The phone chooses when, at most every `[background] refresh` minutes (30 if not given, 15 at least), with a network; iOS gives about 30 seconds. If the app isn't running, it starts with no screen: stored state, records, `http` and the cache work as usual, and nothing is drawn. The handler should end when its work is done, and the phone is told.

```twila
app Bank {
  on backgroundRefresh {
    await api.get("/rates", cache: 300) catch e { return }
  }
}
```

Tests stand in for the phone: a launched app gets the token `"twila-test-push-token"`, `bank.push("You received GHS 50.00", body:, data: ["link": "ridge://receipt/TX-9"])` delivers a message to `on push` (`tap: true` taps it instead, opening its link), and `bank.backgroundRefresh()` runs `on backgroundRefresh` to the end. `twila drive push open|tap '{"title": ...}'` and `twila drive backgroundRefresh` do the same on a running app.

**Permissions.** One model for everything the person must allow: `Permission` is `.camera`, `.photos`, `.notifications`, `.microphone`, `.location`, `.locationAlways` or `.contacts`. `await Permissions.status(.camera)` is a `PermissionStatus` (`.granted`, `.denied`, `.notAsked`, `.restricted`) without asking. `await Permissions.ask(.camera)` shows the phone's prompt the first time and gives the answer after that: true when it's allowed. After a no, only Settings can change it: `Permissions.openSettings()` opens the app's page there, and the app's `on resume` runs when the person comes back. `Notifications.ask()` is `Permissions.ask(.notifications)`. `.location` asks for while the app is in use; `.locationAlways` for with the app behind or closed too, which watching regions needs: it asks for `.location` first, then for "always" in a prompt of its own (on Android 11 and later, the app's location page in Settings).

```twila
if await Permissions.ask(.camera) {
  go ScanToPay()
} else if await Permissions.status(.camera) == .denied {
  Permissions.openSettings()
}
```

twila.toml says why the app asks, in words the phone shows in its prompt; the build writes them into Info.plist on iOS and the matching `<uses-permission>` into the Android manifest. iOS leaves out the code for photos, contacts and location an app doesn't name, as the App Store wants; asking for one that isn't named is a no, and the log says what to add.

```toml
[permissions]
camera = "To scan a merchant's QR code to pay"
contacts = "To pick who to send money to"
```

**Handing off to the phone.** `Clipboard.copy(number)` puts text on the clipboard and `await Clipboard.text()` reads it (`none` when empty). `Link.open("https://wa.me/233500000000")` opens a web page or another app by its link, as a `Link` view does when tapped. `Phone.call("0302 000 000")` opens the phone app with the number in, and `Phone.text(to: "1515", body: "BAL")` a new text message; the person taps to call or send. `Phone.hideKeyboard()` puts the keyboard away. `Store.askForReview()` shows the store's rating prompt in the app, if the store agrees: ask once something went well, not from a button. The web preview copies, and opens links, calls and texts in the browser.

**Sharing** (ADR-044). `await Share.text("Paid", url: link)` opens the share sheet with text, `await Share.file(path, text: "Statement")` with a file, and `await Share.image(text: "My receipt") { ReceiptCard(txn: txn) }` with a picture of a view: the view is laid out off the screen at the screen's width (give it a `width` to make it narrower), drawn into a PNG and shared. Each is `true` once the sheet showed (`false` with no sheet or no file); neither phone says whether the person sent it. In tests nothing opens: `handedOff()` has `shared text: Paid https://...` (the text, then the link), `shared receipt.pdf` or `shared a picture: Paid GHS 120.00` (the picture's words, so a test can check what it shows).

```twila
Button("Share receipt") {
  Share.image(text: "Ridge Bank receipt") { ReceiptCard(txn: txn) }
}
```

**Widgets and Live Activities** (ADR-045). A `widget` is a component the phone shows outside the app: on the home screen, and on the lock screen and Dynamic Island as a Live Activity. Its parameters are what it shows, and each needs a default (the widget gallery shows the defaults). Its root is `Widget(title:, description:, sizes:, link:)`; tapping it opens `link` through `on open(link)`. It can only use views the phone draws outside the app: `Column`, `Row`, `Stack`, `Spacer`, `Divider`, `Text`, `Image`, `Icon`, `Progress`, `Badge` and `Link` (anything else is error E0236). A `size: WidgetSize` parameter is set to the size being drawn. A widget with `sizes: [.lockScreen]` is only a Live Activity, not offered on the home screen.

The app draws it with `Widgets.update(Balance(total: ...))`. The phone keeps the drawing, so it shows with the app closed; `at:` plans an entry for later, and `on backgroundRefresh` can draw it again. `LiveActivity.start(widget)` shows one on the lock screen (an ongoing notification on Android) and gives a `LiveActivity?`; `a.update(widget)` and `a.end(widget?)` change and close it. A screen can show a widget too, as a card its size: that's its preview while you build it. Tests read them: `bank.widget("Balance", size: .medium)` gives its words, `bank.liveActivities()` the ones showing.

```twila
widget Balance(total: String = "GHS ••••••", size: WidgetSize = .small) {
  view {
    Widget(title: "Balance", sizes: [.small, .medium], link: "ridge://home") {
      Text("Total balance", style: .caption)
      Text(total, style: .headline)
    }
  }
}

Widgets.update(Balance(total: cedis(total)))
let live = await LiveActivity.start(Transfer(to: "Ama", amount: 50.0))
```

**eSIMs** (ADR-044). `ESim.available()` says whether this phone can install an eSIM from an app. `await ESim.install(code)` installs one from its activation code (`LPA:1$smdp.example.com$...`, as an eSIM seller's server gives it) and says how it went, an `ESimInstall`: `.installed`, `.handedOff` (the phone's own eSIM setup took over and the person finishes there), `.cancelled`, `.failed` or `.unsupported`. `ESim.openSettings()` opens the phone's mobile data settings, where the person turns the line and roaming on. On Android it installs in the app after Android's consent screen; on iOS 17.4 and later it hands off to Apple's eSIM setup unless the app has Apple's carrier entitlement, which installs in the app. In tests it's `.installed` unless `app.willInstallESim(.failed)` says, and `handedOff()` has `installed an eSIM` and the like.

```twila
let outcome = await ESim.install(order.code)
said = match outcome {
  .installed => "Your eSIM is ready"
  .handedOff => "Finish installing in Settings"
  .cancelled => ""
  .failed, .unsupported => "Install it in Settings with the code"
}
```

**Bluetooth** (ADR-056): `await Bluetooth.scan()` finds Bluetooth Low Energy devices nearby, each running `on found(device)`, and `connect(id)`, `read`, `write` and `subscribe` (heard by `on reading(r)`) talk to one, failing with a `BluetoothError`. `scan(services: ["180D"])` finds only devices advertising one of those services; it asks for `.bluetooth` the first time (its reason is `[permissions] bluetooth`) and goes on until `Bluetooth.stopScan()` or until nothing showing has `on found`. A `BluetoothDevice` has `id` (what to connect with), `name`, `rssi` and `services`. `read(id, service: "180F", characteristic: "2A19")` gives the bytes as a `List<Int>`, `write(id, service:, characteristic:, bytes: [1])` sends some, and `subscribe(...)` runs `on reading(r)` (`device`, `service`, `characteristic`, `bytes`) with each new value until `disconnect(id)`. UUIDs are the short form for standard ones (`"2A37"`), else the full one. A `BluetoothError` is `.off`, `.denied`, `.unsupported` (the web preview has no Bluetooth), `.notFound`, `.disconnected` or `.failed`. Tests fake the radio: `app.willFind("hr-1", name: "Polar H10", services: ["180D"])` puts a device nearby, `app.setCharacteristic("hr-1", service:, characteristic:, bytes:)` gives it a value (a subscription hears it), `app.setBluetooth(enabled: false)` and `app.loseDevice("hr-1")` take them away; `handedOff()` has `scanning for Bluetooth devices`, `connected to Polar H10` and `wrote 01 to 2A39 on Polar H10`. [examples/pulse](../examples/pulse/app/app.twl) reads a heart rate strap.

Tests stand in for the phone, so nothing is dialled or opened: each permission starts `.notAsked` and the person allows it when asked. `bank.setPermission(.notifications, to: .denied)` changes it as if in Settings (the app's `on resume` runs), and `bank.handedOff()` lists what the app handed to the phone, oldest first:

```twila
test "help calls the bank" {
  let bank = launch(ProfileTab())
  bank.tap("Call us")
  if bank.handedOff() != ["called 0302000000"] {
    fail("handed off: {bank.handedOff().join(" | ")}")
  }
}
```

The lines read `asked for camera`, `opened settings`, `copied 1020 4471 0063`, `opened https://...` (a `Link` tapped too), `called 0302000000`, `texted 1515: BAL`, `asked for a review`, `sign in with google` and `notified: Kofi is nearly there` (a `Notifications.schedule`; with `every: .day` it reads `notified: Water (every day)`). `twila drive permission camera denied` and `twila drive handedOff` do the same.

**Selling in the app** (ADR-036). `Store` sells what App Store Connect and the Play Console list, through StoreKit 2 and Google Play Billing. The app names product ids in code. `await Store.products(["ridge.premium.monthly"])` gives each `Product` the store knows: `id`, `title`, `description`, `price` as the store shows it in the person's money (`"GH₵25.00"`), and `period` for a subscription (`"month"`, `"year"`, `"3 months"`; `none` for one bought once). `await Store.buy(product)` shows the store's sheet and gives a `Purchase`: its `status` is `.purchased` (with the `transaction`), `.pending` (a parent's approval or a payment that clears later), `.cancelled` or `.failed` (with an `error` to show). `await Store.entitlements()` is what the person owns now, products bought once and subscriptions that haven't run out, as `Transaction`s; `await Store.restore()` asks the store again first, for a "Restore purchases" button. A purchase that completes outside `buy` (approved later, renewed, bought on another phone) runs the app's `on purchase(t)`.

```twila
on purchase(t) {
  if t.product == premiumId {
    premium = true
  }
}

fn subscribe(p: Product) async {
  let r = await Store.buy(p)
  match r.status {
    .purchased => premium = true
    .pending => status = "Waiting for approval"
    .cancelled => {}
    .failed => status = r.error ?? "Nothing was charged"
  }
}
```

A `Transaction` has `id`, `product`, `at`, `expires` (a subscription's end; `none` on Android, where only the server can ask), `store` (`"appStore"`, `"googlePlay"`) and `receipt`: the signed transaction (a JWS) from Apple, the purchase token from Google. Checking it with the store is the server's job; send it with `http`. Twila finishes (iOS) and acknowledges (Android) each transaction once the app has it. Consumable products (bought again and again) aren't covered yet.

**Where the phone is.** `await Location.current()` asks for `.location` the first time and gives a `Location`, or `none` when the person says no or the phone can't tell within `timeout:` seconds (15). `precise: false` is quicker and kinder to the battery, within a few hundred metres. A reading has `accuracy`, how far off it may be in metres, and any two places have `a.distance(to: b)` in metres. A screen (or the app) with `on location(here)` hears where the phone is and again each time it moves 10 m or so, while it shows; it never asks by itself, so it starts once `Location.current()` or `Permissions.ask(.location)` has been allowed. Ask where the person can see why:

```twila
screen Branches {
  state here: Location? = none
  derived nearest: Branch? = if let p = here { branches.sorted { it.location.distance(to: p) }.first } else { none }

  on location(at) { here = at }

  view {
    Screen(title: "Branches") {
      if let b = nearest {
        Text("Nearest: {b.name}")
      } else {
        Button("Find the nearest branch") { here = await Location.current(precise: false) }
      }
    }
  }
}
```

**Watching places** (ADR-037). `Location.watch(Region("osu", center: osu, radius: 150))` has the phone watch a circle (metres; under 100 it may notice late). Each time the phone goes in or out, the app's `on region(crossing)` runs (`id`, `entered`, `region`), with the app open, behind or closed (it then starts with no screen, as for a background refresh). Watching a region the phone is in counts as going in. The phone keeps watching after a restart, until `Location.stopWatching("osu")`; the same id moves it, and `Location.watching()` lists them. 20 at most (iOS's limit, on Android too): a 21st is an error. It needs `.locationAlways` (asks `.location` first) and its reason in `[permissions]`.

```twila
fn remindNear(b: Branch) async {
  if await Permissions.ask(.locationAlways) {
    Location.watch(Region(b.name, center: b.location))
  }
}

app Bank {
  on region(crossing) {
    if crossing.entered { toast("You're near {crossing.id}") }
  }
}
```

**Visits** (ADR-044). `Location.watchVisits()` has the phone note the city and country it arrives in, with the app open, behind or closed, until `Location.stopWatchingVisits()`; `Location.watchingVisits()` says whether it does. Each new place runs the app's `on visit(place)`, a `Visit` (`city`, which may be `none` at sea or in the countryside, `country`, `countryCode` like `"PT"`, `location` and `at`). A place the same as the last one doesn't run it again. It needs `.locationAlways`, like regions. The phone notices a move of a kilometre or so, minutes late. The place is named on the phone.

```twila
app Bank {
  stored state visited: List<String> = []

  on visit(place) {
    if !visited.contains(place.country) { visited.append(place.country) }
    toast("Welcome to {place.country}")
  }
}
```

In tests `app.visit(city: "Lisbon", country: "Portugal", countryCode: "PT")` says the phone arrived there (once `.locationAlways` is allowed and the app watches visits); `handedOff()` has `watching visits`; `twila drive visit Lisbon Portugal PT` does the same on a phone.

**Stops** (ADR-059): after `Location.watchStops()`, the app's `on stop(stop)` runs when the phone has stayed somewhere, and again when it leaves (same `stop.id`, `left` set), with the app open, behind or closed. It needs `.locationAlways`. iPhones decide for themselves how long counts (Android: `after:`, 5 minutes unless you say). `app.stopHere(minutes: 10)` and `app.leaveHere()` do it in tests.

**Location in the background.** `[background] location = true` in twila.toml keeps `on location` hearing the phone with the app behind (iOS's background mode, an Android foreground service). In tests, `setLocation` across a watched region's edge runs `on region` once `.locationAlways` is allowed; `handedOff()` has `watching osu` and `stopped watching osu`; `twila drive region enter|leave osu` says the phone crossed one.

**Contacts and the calendar.** `await Contacts.pick()` shows the phone's contact picker; the person picks someone's number and the app gets a `Contact` (`name`, `phone`), or `none` if they close it. `await Calendar.add("Pay ECG bill", starts: due, allDay: true, notes: "Meter 0417")` opens the phone's new-event editor filled in (`ends:` too); the person picks the calendar and saves, and it's `true` when they did (Android doesn't say: there it's `true` once the calendar opened). Neither needs a permission: the system shows them, not the app.

`await Calendar.events(from: day, to: day.addingDays(1))` reads what's in the phone's calendars, earliest first, each time of a repeating event by itself (ADR-058): a `CalendarEvent` has `title`, `starts`, `ends`, `allDay`, `place`, `notes`, `calendar` and `repeats`. It asks for `.calendar`, with its reason in `[permissions] calendar = "..."`, and is empty when the person says no. A test adds one with `app.addEvent("Dentist", starts: nine, ends: ten, place: "Osu")`.

In tests the store sells any product at `"$0.99"` and each buy goes through; the contact picker is closed. `app.products(["ridge.premium.monthly"])` limits what the store sells, `app.willBuy(.pending)` (or `.cancelled`, `.failed`) changes how each buy turns out, `app.completePurchase("ridge.premium.monthly")` completes one outside `buy` (the app's `on purchase(t)` runs), and `app.willPickContact("Ama Mensah", phone: "024 412 3456")` is who the next pick gives. `handedOff()` reads `bought ridge.premium.monthly`, `tried to buy ridge.premium.monthly: pending`, `restored purchases`, `picked Ama Mensah` (or `closed the contact picker`) and `added Pay ECG bill to the calendar`. A mock such as `{"native": "store.products", "result": [...]}` gives the web preview and tests real-looking products. `twila drive products`, `willBuy`, `completePurchase` and `willPickContact` do the same.

**Paying for real-world goods** (ADR-043). Digital goods go through `Store.buy`; data bundles, tickets and deliveries are paid by card, and Twila charges nothing itself: the app's server charges through its payment provider (Stripe, Adyen, Paystack...). Two ways in:

- **The provider's hosted checkout page.** The server makes the page; `await Browser.checkout(url, returnsTo: "shop://payment")` shows it in the phone's sign-in browser (ASWebAuthenticationSession, a Custom Tab), and the sheet closes when the page goes to an address in `returnsTo`'s scheme. It gives that address as a `Link` (read `path` and `query`), or `none` when the person closed it. `returnsTo` is in the app's own scheme (`[app] scheme`), never `https:`.
- **Apple Pay or Google Pay.** `await Pay.available()` says whether the phone has a wallet with a card the app takes; `await Pay.request(total, label: "Ghana 5 GB")` shows the wallet's sheet and gives a `WalletPayment` (`token`, `wallet`, `card`, `network`), `none` when closed, or a `PayError`. Nothing is charged yet: post `token` to the server. Apple Pay's token is its payment data (JSON), which Stripe takes as `pk_token` and most providers take as is; Google Pay's is made by the gateway in `[pay.gateway]` (with Stripe, a Stripe token's JSON).

```twl
Button("Pay with card") {
  let page = await api.checkoutPage(order) catch e { return }
  if let came = await Browser.checkout(page.url, returnsTo: "shop://payment") {
    if came.path == "payment/success" { status = .paid(ref: came.query["ref"] ?? "") }
  }
}
if wallet {   // state wallet = false; on appear { wallet = await Pay.available() }
  Button("Pay with Apple Pay or Google Pay") {
    let paid = await Pay.request(total, label: "Ghana 5 GB") catch e {
      error = e.message
      return
    }
    if let p = paid { await api.charge(token: p.token, total: total) }
  }
}
```

`await Browser.open(url)` shows any page over the app (SFSafariViewController, a Custom Tab) and finishes when the person closes it; `Link.open` leaves the app for the browser instead. Stripe's PaymentSheet is Stripe's own SDK, not built in: use its hosted Checkout with `Browser.checkout`, or `Pay.request` and Stripe on the server.

```toml
[pay]
merchant = "merchant.com.clickesim.mobile"   # Apple Pay's merchant id
name = "Click Mobile"                        # who's paid; default the app's name
country = "GH"                               # the merchant's country
networks = ["visa", "mastercard"]            # default visa, mastercard, amex
google = "test"                              # Google Pay's environment: test or production
googleMerchant = "BCR2DN4T..."               # Google Pay's merchant id, for production

[pay.gateway]                                # as the provider's Google Pay docs say
gateway = "stripe"
"stripe:version" = "2020-08-27"
"stripe:publishableKey" = "pk_test_..."
```

`twila build ios` adds the Apple Pay capability with `merchant` to apps that call `Pay`; `twila build android` adds Play services' wallet library and Google Pay's manifest switch, and warns when an App Bundle still runs in Google Pay's test environment. A build of an app that calls `Pay` without what its platform needs stops and says what to add. In tests no sheet opens: an unanswered sheet or page is closed. `app.willPay(.pass, token: "tok_visa")` (or `.cancel`, `.decline`, `.unavailable`) says how payment sheets turn out, `app.willCheckout(returning: "shop://payment/success?ref=r-1")` where checkout pages come back to (`none` closes them), and `handedOff()` reads `paid GHS 295.00 for Twila shop`, `tried to pay GHS 295.00 for Twila shop: cancel`, `checkout https://...` and `browsed https://...`. `twila drive willPay` and `willCheckout` do the same on a phone. The web preview opens checkout pages in a tab and asks where they came back to, and plays the wallet's sheet with a test card.
**Photos, files and the camera.** `await Photos.pick(.images, limit: 3)` shows the phone's photo picker (`.videos`, `.any`) and `await files.pick(types: [.pdf, .image])` its document picker (`.any`, `.pdf`, `.image`, `.video`, `.audio`, `.text`); each gives a list of paths, empty when the person cancels. `await Camera.takePhoto()` and `await Camera.recordVideo()` give one path or `none`. The files are copied into the app's folder and keep their names, so the paths work with `Image`, `Video`, `files.read` and `http.upload`. The pickers show only what the person picks and need no permission; the camera needs a `camera` reason, filming a `microphone` one too. `await files.delete(path)` takes one away.

**Pictures the app makes** (ADR-058). `await Picture.of { Page(day: day) }` draws a view into a PNG and gives its path, for an `Image`, or a widget that can't draw the view itself. `await Picture.crop(path, x: 0.1, y: 0.2, width: 0.5, height: 0.5, radius: 0.5)` cuts a piece out, in shares of the picture; `radius: 0.5` is a circle. `await Picture.cutout(path, border: 0.03)` takes the background away, with a white edge like a die-cut sticker; it's `none` when nothing stands out. An iPhone finds people, animals and things; Android needs a plain background. Delete what's no longer shown with `files.delete`.

```twila
if let p = (await Photos.pick(.images)).first {
  await api.upload("/receipts", files: ["photo": p])
}
```

**Scanning codes.** `await Scanner.scan(kinds: [.qr])` shows the camera full screen until it reads a code (`.qr`, `.ean13`, `.ean8`, `.upcE`, `.code128`, `.code39`, `.pdf417`, `.aztec`, `.dataMatrix`) and gives its text, or `none` if the person closes it. `Link.parse(text)` splits a link into `path` and `query`, as `on open(link)` does: `ridge://pay?to=0244123456` has path `"pay"` and `query["to"]`.

**Longer sound.** `Sound.play` is for short effects (§13). `Audio.play("https://.../episode.m4a")` plays a file, an asset or a web address with the phone's player, one at a time, with `Audio.pause()`, `resume()`, `stop()`, `seek(to: 30)`, `position()` and `duration()` in seconds. `await Audio.record()` starts recording from the microphone (asking the first time; true when it started) and `await Audio.stopRecording()` gives the recording's path (AAC in an `.m4a`).

Tests stand in for these too, so a test never waits on a camera or a GPS fix. The phone is nowhere until `app.setLocation(Location(latitude: 5.556, longitude: -0.182))` puts it somewhere; calling it again moves it, and `on location` hears each move. The camera and pickers give small sample files (`photo-1.png`, `document-2.pdf`) unless `app.willPick(["/tmp/invoice.jpg"])` says what the person picks (`[]` cancels). The scanner reads what `app.willScan("ridge://pay?to=0244123456")` says, and is closed without it. `handedOff()` adds `took a photo`, `recorded a video`, `closed the camera`, `picked 2 images`, `picked 1 file`, `closed the picker`, `scanned ridge://pay?...`, `closed the scanner`, `playing x.m4a`, `paused audio`, `stopped audio`, `recording audio` and `recorded audio`. `twila drive location 5.556 -0.182`, `twila drive pick a.jpg b.jpg` and `twila drive scan CODE` do the same. On a simulator, `xcrun simctl location booted set 5.556,-0.182` moves the phone; on an emulator, `adb emu geo fix -0.182 5.556`. The web preview follows the computer's location, opens a file chooser for the camera and pickers, and asks for the code a scan reads.

**Room on screen.** `device.window()` (with `use device`) is the app's window: `width` and `height` in points, `wide` when it's 600 or more across (a tablet, or a phone on its side) and `landscape` when it's wider than tall. A view that reads it shows again when the phone turns, so a two-pane layout is one `if`:

```twila
if device.window().wide {
  Row { List(...) Detail(...) }
} else {
  List(...)
}
```

**Icon and splash screen.** `icon = "icon.png"` (a 1024 x 1024 PNG) in twila.toml's `[app]` is the home screen icon on both phones, and Android's adaptive icon: the icon fills the part the launcher shows, on `background`. While the app starts, the splash screen shows the icon in the middle of `background = "#0E1420"` (white if not given): iOS's launch screen, and Android 12's splash screen (a window background on older phones). `logo = "logo.png"`, a square PNG with a transparent background, takes the icon's place on the splash screen and in the adaptive icon. `twila build` makes every size from the one image.

An app turns with the phone unless `orientation = "portrait"` (or `"landscape"`) in twila.toml keeps it one way; `tablets = true` builds the iOS app for iPad too. A test makes the window any size with `app.resize(width: 1024, height: 768)`; on a phone (`twila test --ios`, `--android`) the window is the screen, so that test is skipped, not failed. The web preview's Turn button turns its phone.

**Animation.** Wrap a change in `animate` and what it moves, resizes or recolours animates on the phone's own animation system: `animate(.spring) { showNumber = !showNumber }`. The style is `.smooth` (the default), `.spring`, `.bouncy` or `.quick`; `duration:` sets the seconds. Views the change brings in fade in where they belong. A view an `if` or `for` shows or hides can say how it comes and goes: `Text("Saved", transition: .slideUp)`, with `.fade`, `.slide`, `.slideUp`, `.scale` or `.instant`; it animates whether or not the change was in `animate`. Nothing runs in Twila per frame, and with Reduce Motion on (iOS) or animations off (Android) the change just happens.

**Shared views.** A view on one screen and a view on the next can share a name with `shared:`; when the screen goes on, the first grows or shrinks into the second, its corners and picture changing as it goes, and it flies back on the way back (ADR-031). A card on a list becomes the card on its detail screen:

```twila
for c in app.cards {
  CardFace(card: c, width: 320, shared: "card {c.last4}")
}
// on CardDetail
CardFace(card: card, shared: "card {card.last4}")
```

The screen fades in under the flight unless its `Screen(transition:)` says otherwise, and `.instant` has no flight. A view scrolled out of sight doesn't fly. Tests see the name in snapshots (`shared="card 9967"`); the flight itself only happens on a phone and in the web preview.

**Sizing and placing.** Any view takes `minWidth:`, `maxWidth:`, `minHeight:` and `maxHeight:`, and `aspectRatio:` (width over height, `16 / 9`). `place:` says where it sits in its parent: across a `Column` or `Row`, and both ways in a `Stack`, whose children sit on top of each other, later ones in front (`Text("3", place: .topTrailing)` is a badge in a corner). `Row(wrap: true)` puts what doesn't fit on the next line, like tags. `Text(note, lines: 2)` shows at most two lines and cuts the last one short.

**Colors and text.** `background: gradient(.primary, to: .gold)` runs from one color to the other, downward unless you say `toward: .trailing` (any `Place`). `background: .material` lets what's behind show through, blurred (a see-through surface on Android). `Text("Pay **GHS 20** to *Ama*", markdown: true)` shows **bold**, *italic*, ~~struck~~, `code` and `[links](url)`; tapping it opens the first link, and tests see the words as shown. Text follows the phone's text size setting, and layout makes room as it grows.

**Moving a view after layout.** Any view takes `opacity:` (0 to 1), `scale:` (1 is as laid out), `rotation:` (degrees, clockwise) and `offset: (x, y)` (points). They move the view without moving what's around it, and inside `animate { }` they animate: `Column(offset: (0, y), scale: size) { ... }`.

**Gestures.** A component hears gestures with `on` handlers, like `on tap`: `on doubleTap`, `on longPress`, `on swipe(dir)` (a `Direction`: `.left`, `.right`, `.up`, `.down`), `on drag(d)` while the finger moves and `on dragEnd(d)` when it lifts (a `Drag`: `translation`, `location` and `velocity`, each a `Point`), `on pinch(p)` and `on pinchEnd(p)` (a `Pinch`: `scale` and `velocity`), and `on rotate(r)` and `on rotateEnd(r)` (a `Rotate`: `angle`, in degrees, and `velocity`). A view can pinch, turn and drag at once. Tests (`let bank = launch(...)`) use `bank.longPress("Card")`, `bank.doubleTap(...)`, `bank.swipe("Card", to: .right)`, `bank.drag("Card", by: (0, 120))` `bank.pinch("Card", scale: 2)` and `bank.rotate("Card", by: 15)`; `twila drive` has the same verbs.

**Accessibility.** VoiceOver, TalkBack and the web preview's screen readers read the views in the order they're written. Built-ins name themselves: a `Text` its words (`.title` and `.headline` are headings), a `Button` its label, a field its placeholder and `error:`, an `Image` its `description:`; an `Icon` says nothing. A component with `on tap` is one button named by the words inside it. Every view, a component included, also takes:
- `says:` what a screen reader says in place of what it shows. On a `Row` or `Column` the group is read as one: `Row(says: "Balance, GHS 40.00") { ... }`. Tests and `twila drive` find a view by it too: `app.tap("Saved stories")` taps a `Column(says: "Saved stories")` with `on tap`.
- `hint:` what happens when it's used, read after a pause.
- `role:` a `Role`: `.header`, `.button`, `.link`, `.image`, or `.decoration` (skipped).

`bank.spoken()` reads the screen as a screen reader would, one item per swipe: `["Home, heading", "Send, button", "Home, tab, selected"]`. `twila check` warns (W0701) when a component tapped as a whole has no words inside, and (W0702) when the theme's text colors are under 4.5:1 against what they sit on.

**Snapshots.** `bank.snapshot("short PIN")` saves the screen as text in `snapshots/<file>/<test> - <name>.txt` beside the test file on the first run, and fails the test on later runs if the screen differs, showing the first line that changed. `twila test --update` saves them again after a change you meant. On a phone the file ends `.ios.txt` or `.android.txt`. Commit the files with the tests.

```twila
component Card() {
  state y = 0.0
  on drag(d) { y = d.translation.y }
  on dragEnd(d) {
    animate(.spring) { y = 0 }
  }
  view {
    Column(padding: 24, background: .primary, radius: 20, offset: (0, y)) {
      Text("Pull me")
    }
  }
}
```

**Context menus.** Any view takes `menu:`, buttons the platform's own menu shows when the person presses and holds it (a right-click in the web preview). A destructive button shows in red; an `if` can leave one out:

```twila
Row(gap: 12, menu: {
  Button("View receipt") { go Receipt(txn: txn, fresh: false) }
  Button("Delete", style: .destructive) { remove(txn) }
}) { ... }
```

Tests open it with `bank.menu("Mobile money", action: "Send again")`; `twila drive menu <text> <action>` does the same.

**The bar.** A screen's bar holds its title and back button. `trailing:` and `leading:` put your own buttons in it, at either end; they stay put while the content scrolls. `bar:` picks its look: `.standard`, `.large` (a big title, as a top-level screen often has), `.hidden` (no bar; back still works by gesture) or `.transparent` (the content runs under the bar, for a photo or a map). A segmented `Picker` in `trailing:` replaces the title.

```twila
Screen(title: "Saved recipients", trailing: { Button("Add", style: .plain) { go Recipients() } }) { ... }
Screen(title: "Payments", bar: .large) { ... }
```

**Tabs.** `Tabs(selection: $app.tab)` binds the tab showing to an `Int` (0 is the first): the person picking a tab sets it, and setting it in code switches tab (`Button("Manage cards") { app.tab = 2 }`). `Tab("Cards", icon: "creditcard", badge: "1")` shows a small count on the tab; `none` hides it. Tapping the tab already showing scrolls it back to the top, as on every phone.

**A stack per tab.** By default a screen pushed from a tab covers the tab bar. With `Tabs(stacks: true)` in the app's first screen, each tab keeps its own navigation stack instead: a `go` while a tab shows pushes inside that tab, and the tab bar stays under it. Switching tabs shows the other tab's stack as it was left; switching back finds this one as it was. Tapping the tab already showing goes back to its first screen (a `confirmLeave:` screen on top asks first), and at its first screen scrolls it to the top. A `.modal`, `.fullScreen` or `.sheet` still covers everything, tab bar included, and so does anything opened over it. `back`, `back with`, `await go`, `back to`, `replace` and the platform's back all work on the stack of the tab showing. Setting `selection:` in code brings that tab's stack along: `app.tab = 2` then `go CardDetail(cardId: id)` opens the card on the Cards tab, as a link does.

```twl
Tabs(selection: $app.tab, stacks: true) {
  Tab("Home", icon: "house") { HomeTab() }        // a receipt opened here keeps the bar
  Tab("Cards", icon: "creditcard") { CardsTab() }
}
```

**A screen can hand a value back.** It says what in its header, `screen PickPayee returns Payee`, and closes with `back with payee`. The screen that opened it waits with `await go`, and gets `Payee?`: `none` if the person closed it any other way (`back`, the close mark, a drag down, the system back). Waiting on a person isn't work in progress: tests and the dev loop don't wait for it.

```twl
screen PickPayee returns Payee {
  view {
    Screen(title: "Choose a recipient", presentation: .sheet, expands: true) {
      List(app.payees) { p in
        PayeeRow(payee: p, picked: { back with p })
      }
    }
  }
}

// in Airtime
fn choose() async {
  if let p = await go PickPayee() {
    phone = p.phone
  }
}
```

### Bindings

`$name` makes a two-way binding:

```twl
TextField("Your name", text: $name)
Toggle("Notifications", on: $settings.notify)

component TodoRow(bind todo: Todo) {
  view {
    Row(gap: 12) {
      Checkbox(checked: $todo.done)
      Text(todo.title, strike: todo.done)
    }
  }
}

List($todos) { $todo in TodoRow($todo) }   // rows get bindings; items with an `id` are keyed automatically
```

`Tabs` holds one `Tab` per item in the bar: `Tab("Home", icon: "house") { HomeTab() }`. The icon is an SF Symbol name, as for `Icon`; Android and the web preview draw the matching Material glyph (an unknown name draws nothing). It's the phone's own tab bar; on iOS content scrolls on under it. A tab without `Tab` takes its label from its first `Screen`'s title.

A binding names a place: a state, then fields and indexes. `$app.alerts` binds app state from any screen; `$app.cards[i].frozen` binds one field of one list item.

`List(messages, anchor: .bottom) { m in Bubble(message: m) }` rests at the end, for chats and logs:

- It opens at the last item. Items stay in their order (oldest first); only where the list rests changes.
- A new item at the end scrolls into view only while the user is at the end (the last item at least partly showing). Someone reading older items stays where they are.
- Older items loaded above (a page of history) don't move what's on screen.
- `anchor:` only says where the list rests. `at:` jumps to an item.

### Theming

```twl
theme {
  color primary = #0B6E4F / #3DDC97   // light / dark
  color danger  = #C62828
  text  title   = 28 bold
  text  body    = 16
  radius card   = 16
  space  gutter = 16
}
```

After a `text` token's size come a weight (`regular`, `medium`, `semibold`, `bold`), `italic`, and the name of a font file of the app's own: `text brand = 30 bold Fraunces` draws in `assets/Fraunces.ttf` (or `.otf`), the `assets` folder beside the app's `.twl` files. `twila check` says when there's no such file (E0132). A file has one face; phones make it bold or slanted when asked.

A token may take a keyword's name, as in `color background = #F6F4F0`. Use tokens as `.primary`, `.title`, `.card`. Unset tokens fall back to platform defaults. A `space` or `radius` token works wherever a number does (`padding: .gutter`, `.gutter * 2`).

Light or dark follows the device (in the web preview, the browser, or its Dark switch) and switches while the app runs, keeping its state. Colors with these names also restyle the built-in controls: `primary`, `danger`, `success`, `warning`, `muted`, `text`, `background`, `surface`, `line`.

The person's own look (ADR-060): `Appearance.setColor(.primary, light: Color.rgb(180, green: 60, blue: 30), dark: ...)` puts another color in place of a theme color everywhere, and `Appearance.setMode(.dark)` (`.light`, `.system`) is for this app only. Both are kept for the next launch, until `Appearance.reset()`.

Token kinds: `color` (one value, or light / dark), `text` (size, then optionally `regular`, `medium`, `semibold` or `bold`, then optionally `italic`), `radius`, `space`.

### Languages

Text written in a view is already translatable (ADR-024). The words of the built-in views (`Text`, a `Button`'s label, a `Screen`'s title, a field's placeholder and `error:`, `says:` and `hint:`, ...) are looked up in the app's translation for the phone's language, keyed by the text as written, holes and all:

```twl
Text("Welcome back, {app.customer}")      // key: Welcome back, {app.customer}
Text(plural(count, one: "{count} account", other: "{count} accounts"))
```

```json
// locales/fr.json, in the project folder
{
  "Welcome back, {app.customer}": "Bon retour, {app.customer}",
  "{count} accounts": {"one": "{count} compte", "other": "{count} comptes"}
}
```

- A translation may move the holes; it names them as the key does. Text with no translation (or an empty one) shows as written.
- Text that reaches a view from elsewhere (a `state`, a component's argument, a function) is looked up as it is when shown; with holes, by the template it fits (`"{total} this week"`).
- `plural(n, one:, other:, zero:)` picks the form for `n`; a translation gives the forms its language has (CLDR: `zero one two few many other`). `zero:` is for none.
- `twila i18n extract app.twl --locale fr` writes every string the views show into `locales/fr.json`, keeping what's translated and adding new ones empty. Run it again after changing the app.
- `x.format()`, `money.format()` and `date.format()` follow the language: "1 295,50 GHS" and "4 déc. 2026" in French. `"{x}"` stays the same everywhere, for code to read.
- In Arabic, Hebrew, Persian and Urdu the screen lays out from the right: rows run the other way, `leading` is on the right, and back is a swipe from the right edge.
- `device.locale()` gives `code` ("fr-FR"), `language` ("fr") and `rightToLeft`. The app follows the phone's language, and changes with it.
- Tests start in a language with `launch(Main(), locale: "fr")`; `app.rightToLeft()` says the screen runs from the right. `twila drive locale ar` switches a running app.

### Reactivity: the rules you never have to think about

- Reading a `state` inside a `view` subscribes **that exact spot**. Changing it updates only that spot: no whole-screen re-render, no virtual DOM diff. The compiler works out these updates ahead of time.
- Views describe; they never change state. `count += 1` inside `view` is error E0411 ("views can't change state while drawing").
- Changes happen in handlers (`Button { }`, `on …`) and are applied together at the end of the event.

---

## 13. Games

```twl
game Dodge {
  canvas(width: 360, height: 640, fit: .contain)
  state ship = Sprite("ship.png", at: (180, 560))
  state rocks: List<Sprite> = []
  state score = 0.0

  on tick(dt) {
    ship.x = (ship.x + input.tilt.x * 400 * dt).clamp(20..340)
    for rock in rocks { rock.y += 260 * dt }
    score += dt
    if rocks.any { it.hits(ship) } { replace GameOver(score: score.floor()) }
  }

  view {
    Background("space.png")
    draw ship
    draw rocks
  }
}
```

- Fixed-step `tick` (60 Hz default; `canvas(..., tick: 120)` to change); rendering is interpolated. `dt` is seconds, a `Float`
- `Sprite` and other scene objects are `entity`s, so `for rock in rocks { rock.y += … }` moves the real rock
- `Sprite`, `Shape`, `Text`, `Particles`, `Timer`, `Sound`, `input.touches`, `input.tilt`, `hits` (AABB/circle)
- A `game` can be a whole screen or embedded in UI with `Canvas(Dodge())`
- `go`, `state` and `stored state` work exactly as in apps (high scores are just `stored state`)

## 14. Native escape hatch (Phase 6+)

When you need a platform API Twila doesn't wrap yet, declare it and write it in Swift and Kotlin (ADR-017):

```twl
extern module Wallet {
  fn balance(account: String) -> Int
  fn pay(to: String, amount: Int) async -> Bool    // answers later; `await` it
}

extern component Chart {                           // a SwiftUI or Compose view
  fn init(points: List<Float>, onPick: fn(Int))
}

Chart(points: spending, onPick: { i in picked = i }, height: 200)
```

- Values cross as JSON: arguments as an object keyed by parameter name, the reply fitted to the return type like `json.decode`. A `Duration` is a number of seconds. A component's list and record arguments arrive as JSON too, whether written out or computed (`values: spending()`), and again whenever they change.
- `twila build` generates `WalletModule` / `ChartComponent` (Swift protocols, Kotlin interfaces in package `twila.app`). The app implements them in `native/ios/*.swift` and `native/android/*.kt`, which are compiled into the release app. A Swift component is a SwiftUI `View` with `init(props: TwilaProps)`; on Android, `[android] compose = true` in `twila.toml` builds Compose in, and the generated `MainActivity` provides the lifecycle a `ComposeView` needs.
- Built in, answered by the phone: `Sound.play`, `Haptics.impact` / `notify` / `selection`, `Share.text` / `file` / `image`, `Camera.takePhoto` / `recordVideo`, `Photos.pick`, `files.pick`, `Scanner.scan`, `Audio.play` / `pause` / `resume` / `stop` / `seek` / `position` / `duration` / `record` / `stopRecording`, `Location.current` (and `on location`), `Notifications.ask` / `schedule` / `cancel`, `Permissions.status` / `ask` / `openSettings`, `Clipboard.copy` / `text`, `Link.open`, `Phone.call` / `text`, `Store.askForReview`, `Biometrics.kind` / `check`, `Auth.signIn`'s browser and Apple's sheet, `Browser.open` / `checkout`, `Pay.available` / `request`, `Store.products` / `buy` / `entitlements` / `restore`, `Contacts.pick`, `Calendar.add`, `ESim.available` / `install` / `openSettings`, `Location.watchVisits` (and `on visit`) (§12, ADR-025, ADR-032, ADR-033, ADR-036, ADR-043, ADR-044).
- Headless runs, tests, the web preview and dev hosts have no native code: each call is logged and answered from mocks (`{"native": "Wallet.balance", "result": 120}`), or with the type's empty value. A component shows a placeholder. Permissions, the clipboard, hand-offs, location, the camera, pickers, scanner, audio, the store, the contact picker and the calendar are answered by the runtime's stand-in for the phone there, and in tests on a phone too (ADR-025, ADR-032, ADR-036).

---

## 15. Keywords (complete v0 list)

`app test type enum entity interface theme fn let var state stored derived view on use pub extern if else match for in while break continue return try catch async await background go replace back fail true false none it self`, plus `_` (matches anything in a pattern)

A field may take a keyword's name: `type Card { type: String }`, given as `Card(type: "news")`, read as `card.type` (`self.type` in its methods), the key `"type"` in JSON. A parameter takes a `_` after it (`type_`), still given as `type:`.

**Contextual words** mean something only in one position, so they stay usable as names: `screen`, `component` and `game` (outside braces they begin a declaration, ADR-065; `let game = launch(Dodge())` is fine), `start` (in `app`), `secure` (before `stored state`), `indexed` (before a field of a `stored entity`), `was` (after a field's type: its old name), `throw`, `bind` (before a parameter), `canvas` (in `game`), `draw` (in a game `view`), `widget` (an item: a component the phone shows outside the app, ADR-045), `to` (`back to`), `module` (`extern module`), theme kinds (`color`, `text`, `radius`, `space`) and event names after `on`.

## 16. Deliberately left out

Classes and inheritance · null · exceptions · implicit conversions · operator overloading (except numeric, `Money`, vectors) · macros · reflection · global variables · semicolons · formatter options

## 17. Open questions (settle in Phase 0)

- [x] Final name and file extension: Twila, `.twl` (ADR-053)
- [x] Int overflow: traps everywhere, both backends, debug and release (ADR-052)
- [x] Localization syntax: none; text in views is keyed by how it's written, with `twila i18n extract` (ADR-024)
- [x] Bindings into nested collections: `.field` and `[index]` steps from a state; a map key binds an optional; not through `?.` (ADR-052)
- [x] `Money` literal syntax: `GHS(12.50)` (ADR-052)
- [x] Minimum OS: Android API 24, iOS 17 (ADR-052)
- [x] Presentation, transitions, screen results, animation and gestures: settled 7 Dec 2026 in ADR-020
