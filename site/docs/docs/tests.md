---
title: "Tests"
description: "Tests that tap and type, headless or on a phone."
lastUpdated: 1796774400000
prev: {"text":"Time and money","link":"/docs/time-money"}
next: {"text":"Dev mode and hot reload","link":"/docs/dev-mode"}
---

# Tests

A `test` block uses your app the way a person would, by tapping and typing what's on screen, and the same test runs headless or on a phone.

<<< @/snippets/todos-test.twl

`launch(Todos())` starts a fresh copy of the app and returns a driver for it. `enter` types into the field with that placeholder, `tap` taps what shows that text, and `waitFor` waits for text to appear. The test checks the count after adding a task, then again after ticking it off.

## Run tests

```sh
twila test examples/
twila test examples/notes.twl
twila test examples/ --filter "note"
```

Without a platform flag, tests run on the headless host: no window, no phone. `--filter` picks tests whose name contains the text. For an app split into files, `twila test app/app.twl` runs every test of the app and `twila test app/screens/send.twl` only that file's.

On a phone, with its dev host installed:

```sh
twila test --android examples/
twila test --ios examples/
twila test --ios --simulator examples/
```

`--ios` prefers a connected iPhone and falls back to the simulator. The test code runs on your computer and drives the app on the phone; you don't need a `twila dev` session open.

A cold emulator or simulator can take a while, so the runner waits up to 3 minutes for the dev host to connect, saying `waiting for the dev host to start and connect` every 10 seconds. A dev host built from other Twila sources than your `twila` (an older checkout, another branch) can run code its own way, so the runner refuses it and prints the command that rebuilds it: see [Android](/docs/android#a-dev-host-that-matches-your-twila) and [iOS](/docs/ios#keep-the-dev-host-current).

## What a test can do

| Call | Does |
| --- | --- |
| `launch(Main())` | Starts the app at that app or screen, with empty storage |
| `launch(Main(), locale: "fr")` | The same, in that language; see [Languages](#languages) |
| `launch(Main(), offline: true)` | The same, with no connection from the first request: test what a first launch in airplane mode shows, then `goOnline()` |
| `tap("Save")` | Taps the button, row, checkbox, tab, [segmented `Picker`](/docs/platform-interactions#segments-and-menus) option or [map pin](/docs/views#maps) showing that text, or the view whose [`says:`](/docs/accessibility) is that text |
| `enter("Ama", into: "Name")` | Types into the field with that placeholder; `"Search"` is a screen's search field |
| `submit("PIN")` | Presses return on the field with that placeholder: on the last field it runs its [`submit:`](/docs/platform-interactions#forms) |
| `enter("5", into: "Guests")` | Sets the [stepper](/docs/views#steppers-and-sliders) whose label starts with that text to 5 |
| `waitFor(text: "Saved")` | Waits until the text shows; 5 seconds unless you pass `timeout:`. An [`Image`](/docs/views#images) shows its `description:` |
| `sees("Saved")` | `true` if the text shows right now |
| `spoken()` | What a screen reader says on the screen showing, one item per swipe: `["Home, heading", "Send, button", "Home, tab, selected"]`. See [Accessibility](/docs/accessibility#check-it-in-a-test) |
| `snapshot("short PIN")` | Compares the screen with the one saved under that name; the first run saves it. See [Snapshots](#snapshots) |
| `refresh()` | Pulls the list showing down |
| `scrollToEnd()` | Scrolls the list showing to its end, so its [`more:`](/docs/lists#load-more-at-the-end) loads the next page; fails if no list showing has one |
| `scrollTo(row: 100)` | Scrolls the list showing, one with [`at:`](/docs/lists#open-at-an-item-or-go-to-one), until that item is at its top |
| `swipe("Kofi", action: "Star")` | Taps one of a row's swipe actions |
| `menu("Mobile money", action: "Send again")` | Opens the [`menu:`](/docs/platform-interactions#context-menus) of what shows that text and taps one of its buttons |
| `doubleTap("Pull me")`, `longPress("Pull me")` | Runs the component's `on doubleTap` or `on longPress` |
| `drag("Pull me", by: (0, 120))` | Runs its `on drag`, then `on dragEnd`, as if dragged 120 points down |
| `pinch("Pull me", scale: 2)` | Runs its `on pinch` with that scale, then `on pinchEnd` |
| `rotate("Pull me", by: 15)` | Runs its `on rotate`, then `on rotateEnd`, as if turned 15 degrees clockwise |
| `swipe("Pull me", to: .right)` | Runs its `on swipe` |
| `goBack()` | Goes back like the back button; a `confirmLeave` screen asks first |
| `dismiss()` | Closes the modal or sheet showing, like its close mark |
| `open("ridge://card/9967")` | Opens the app with a link, running its `on open(link)` |
| `resize(width: 1024, height: 768)` | Makes the window that size, like a tablet or a turned phone; see [A wider window](#a-wider-window) |
| `goOffline()`, `goOnline()` | Cuts the app's connection, then brings it back; see [Offline](#offline) |
| `wait(30)` | Lets 30 seconds pass at once: sleeps end, retries and reconnects go, cached answers age and the time moves on; see [Time, sockets and events](#time-sockets-and-events) |
| `receive(text, from: url, event: "credit")` | The server sends `text` on the open socket or event stream whose address starts with `url`; `event:` names an event stream's event, "message" unless given |
| `tracked()` | The names the app gave `track(...)` since launch, oldest first; see [Analytics and flags](#analytics-and-flags) |
| `flags(["newHome": true])` | Sets feature flags as the app's `flags.set(...)` would |
| `rightToLeft()` | `true` when the screen runs from the right, as in Arabic |
| `biometrics(.pass)` | Face ID or the fingerprint reader answers as told: `.pass`, `.reject` or `.unavailable`; see [Face ID and fingerprints](#face-id-and-fingerprints) |
| `willSignIn("google", outcome: .cancel)` | How sign-ins with that provider turn out, without a browser: `.pass` (the default, as `email:` and `name:`), `.cancel`, `.reject` or `.unavailable`; see [Sign-in](#sign-in) |
| `setPermission(.camera, to: .denied)` | Sets a permission as if changed in Settings; the app's `on resume` runs |
| `handedOff()` | What the app handed to the phone, oldest first: `["called 0302000000"]`; see [Permissions and hand-offs](#permissions-and-hand-offs) |
| `setLocation(Location(latitude: 5.556, longitude: -0.182))` | Puts the phone there: `Location.current()` gives it and `on location` hears it; see [Location, pickers and the scanner](#location-pickers-and-the-scanner) |
| `willPick(["/tmp/invoice.jpg"])` | What the next photo or document picker, camera or recorder gives; `[]` cancels |
| `willScan("ridge://pay?to=0244123456")` | The code the scanner reads; without it, the scanner is closed unread |
| `push("Delivered", body: "At your door", data: ["link": "courier://parcel/P-31"])` | A push message comes while the app is open: its `on push(message)` runs. With `tap: true` the person taps it instead, and `data["link"]` opens through `on open(link)`; see [Push and background refresh](#push-and-background-refresh) |
| `backgroundRefresh()` | The app's `on backgroundRefresh` runs to the end |
| `products(["ridge.premium.monthly"])` | The store sells only these ids; without it, any id at `"$0.99"`. See [Purchases, contacts and calendar](#purchases-contacts-and-calendar) |
| `willBuy(.pending)` | How each `Store.buy` turns out: `.purchased` (the default), `.pending`, `.cancelled` or `.failed` |
| `completePurchase("ridge.premium.monthly")` | Bought outside `Store.buy`, as when a parent approves it: the app's `on purchase(t)` runs |
| `willPickContact("Akua Sarpong", phone: "+233 24 498 7654")` | Who the next contact picker gives; without it, the person closes the picker |
| `addEvent("Dentist", starts: nine, ends: ten)` | An event in the phone's calendar, for `Calendar.events`; `allDay:` and `place:` too |
| `setPlace(city: "Accra", country: "Ghana")` | What `Location.name(of:)` answers from now on |
| `willPay(.decline)` | How each Apple Pay or Google Pay sheet turns out: `.pass` (with `token:`), `.cancel`, `.decline` or `.unavailable`. See [Payments, eSIMs and visits](#payments-esims-and-visits) |
| `willCheckout(returning: "shop://payment/success?ref=r-1")` | Where each checkout page comes back to; `none` (as without it) closes it |
| `willInstallESim(outcome: .handedOff)` | How each `ESim.install` turns out: `.installed` (the default), `.handedOff`, `.cancelled`, `.failed` or `.unsupported` |
| `visit(city: "Lisbon", country: "Portugal", countryCode: "PT")` | The phone arrives there: the app's `on visit(place)` runs, once it watches visits and `.locationAlways` is allowed |
| `stopHere(minutes: 10)`, `leaveHere()` | The phone has stopped where `setLocation` put it, and goes: the app's `on stop(stop)` runs each time, once it watches stops and `.locationAlways` is allowed |

The gesture calls find the [component](/docs/animation#gestures) showing that text, and fail if it has no handler for that gesture. A view's `says:` counts as its text for `tap`, `waitFor` and `sees`, so a tappable icon with no words is found by what a screen reader says: `tap("Saved stories")` taps a component whose `Column(says: "Saved stories")` holds only an icon and a count. Where several buttons show the same word, tap one by its `says:`, as Ridge Bank taps `"Copy the Savings account number"` rather than `"Copy"`. A test fails when a `tap` or `enter` finds nothing, a `waitFor` times out, the app crashes, an `expect` doesn't hold, or the test calls `fail("reason")`.

Check what you expect with `expect(condition)`. When it doesn't hold, the test fails with the condition and, for a comparison, the value of each side, so there's no message to write:

```twl
expect(bank.sees("Paid"))
expect(shop.handedOff().count == 2)
```

```txt
expected `shop.handedOff().count == 2`, but `shop.handedOff().count` is 1
```

`none`, `[]` and an enum case work on either side of `==` and `!=`: `expect(payees.first != none)`, `expect(cart.items == [])`, `expect(status == .paid)`.

`expect` is only available inside a `test`, like `launch`. Wait for what the person would see rather than sleeping for a fixed time. `launch` is only available inside a `test`, and `app` is a keyword, so name the driver after your app: `let bank = launch(Main())`.

## Examples from Ridge Bank

Leave a half-filled screen, and answer the question it asks:

<<< @/snippets/bank-leave-test.twl

Tap a button in the screen's bar by its label, like any other button:

<<< @/snippets/bank-bar-test.twl

Open the app with a link before sign-in:

<<< @/snippets/bank-link-test.twl

Switch tabs by tapping their labels; a bound `Tabs(selection:)` sees the taps:

<<< @/snippets/bank-badge-test.twl

The tab bar's items are in `spoken()`, so a test can check a pushed screen covers the bar and that going back brings it back:

<<< @/snippets/bank-tab-cover-test.twl

With [a stack per tab](/docs/tabs-icons#a-stack-per-tab), the same taps switch stacks, and tapping the tab showing goes back to its first screen.

Check a [toast](/docs/views#toasts) like any other text. After a pull to refresh, Activity says how many payments came in:

<<< @/snippets/bank-toast-test.twl

Set a [stepper](/docs/views#steppers-and-sliders) with `enter`, by the start of its label. Here a card's daily limit goes from 1000 to 1100:

<<< @/snippets/bank-limit-test.twl

A screen opened with `await go` hands back `none` when a test leaves it with `goBack()` or `dismiss()`. Tap the choice to hand a value back.

## Try many values

`expect` checks the values you thought of. `forAll` makes up others: it runs its block 100 times, each with another value of the type you name.

```twl
test "sorting keeps every item" {
  forAll<List<Int>>() { xs in
    expect(xs.sorted(by: { it }).count == xs.count)
  }
}
```

When a value fails, `forAll` looks for simpler ones that fail too, and the test says the simplest. Here `total` was written to skip 13 by mistake:

```
✗ total adds them all
    fail: expected `total(xs) == xs.sum { it }`, but `total(xs)` is 0 and `xs.sum { it }` is 13
      for [13], the simplest found that fails (run 13 of 2000)
```

- It works with `Int`, `Float`, `Bool`, `String`, `Id`, `Date`, `Duration`, `Money`, `Location`, lists, sets, maps, optionals, and your own `type`, `entity` and `enum`. For several values at once, name a `type` that has them.
- Values start small. Numbers go up to a million, texts include spaces, quotes, accents and emoji, and all `Money` is in GHS.
- The values are the same on every run, so a test that passes keeps passing. `forAll<Int>(runs: 2000)` tries more.
- Ask for what always holds: decoding what you encoded gives it back, a discount is never more than the price, an order doesn't change a total.

## A wider window

A headless test starts in a phone-sized window, 390 by 844 points. `resize` makes it any size, so you can test the layout a tablet or a turned phone gets from [`device.window()`](/docs/views#fit-the-screen-tablets-and-turned-phones):

<<< @/snippets/bank-resize-test.twl

Views that read the window show again at once, so the next `waitFor` sees the new layout.

On a phone (`twila test --ios` or `--android`) the window is the phone's screen, so a test that calls `resize` is skipped, not failed. The runner marks it with `○` and adds the skips to its last line:

```text
✓ 21 passed, 1 skipped
```

Check the wide layout on a real tablet, or a phone on its side, before you ship.

## Snapshots

`snapshot("name")` saves the screen as text, so a test can catch a change to any view without a `sees` for each one:

<<< @/snippets/standalone/snapshots.twl

The first run saves the screen beside the test file, in `snapshots/<file>/<test> - <name>.txt`, and says so:

```text
snapshots.twl
    saved snapshot snapshots/snapshots/a short PIN shows its error - short PIN.txt
  ✓ a short PIN shows its error (1 ms)
✓ 1 passed
```

The file lists each view on the screen with its arguments, one per line and indented under its parent, with no node ids, so it reads like the screen and stays the same from run to run:

```text
App
  SignIn depth=1
    Screen title="Welcome back"
      Column gap=16 padding=20
        TextField error="Your PIN has 4 digits." keyboard=.number mask="####" placeholder="PIN" secure=true submits=true text="12"
        Button enabled=false label="Sign in" style=.primary
```

Later runs compare the screen with the file and fail the test if it differs. The failure shows the first line that changed, `-` as saved and `+` as it is now. Here the error message was reworded:

```text
snapshots.twl
  ✗ a short PIN shows its error
    the screen isn't the snapshot "short PIN" (snapshots/snapshots/a short PIN shows its error - short PIN.txt):
      line 5:
      - TextField error="Your PIN has 4 digits." keyboard=.number mask="####" placeholder="PIN" secure=true submits=true text="12"
      + TextField error="A PIN has 4 digits." keyboard=.number mask="####" placeholder="PIN" secure=true submits=true text="12"
      (if this change is meant: `twila test --update`)
✗ 1 failed, 0 passed
```

If you meant the change, save the snapshots again and look at the new files in your diff:

```sh
twila test --update examples/
```

A test can take more than one snapshot. Ridge Bank's sign-in screen saves the empty form and then its short-PIN error:

<<< @/snippets/bank-snapshot-test.twl

On a phone (`twila test --ios` or `--android`) the files end `.ios.txt` and `.android.txt`, since a phone's lists hold only the rows on screen. Each platform keeps its own snapshots. Commit the `snapshots` folder with the tests, so everyone compares with the same screens.

## Mock requests and native calls

A `.mocks.json` file beside the app's entry file answers its HTTP requests in tests and dev mode, so a test doesn't need a server. It has the app's name: `notes.mocks.json` for `notes.twl`, `app.mocks.json` for `app.twl` (in `app/` in a project `twila new` made). For a new project, prefer the `mocks/` folder below. The Notes example's mock:

```json
[
  {
    "method": "POST",
    "url": "https://api.example.com/notes",
    "status": 200,
    "body": { "ok": true },
    "delay": 0.5
  }
]
```

A request is answered by the entry whose `url` starts its address; when several do, the longest wins, so `https://api.example.com/recipes/2` answers that recipe even below `https://api.example.com/recipes`. Each entry can also give `headers` for its answer, `times` to answer only that many requests, `"offline": true` to give no answer at all, and `"request": {"email": "alex@example.com"}` to answer only requests whose JSON body has those fields with those values (it wins over an entry for the same address without them, which answers the rest), so a wrong password and a right one get different answers. An entry with `"socket"` or `"events"` for the address scripts a socket or an event stream: its `messages` are sent once it's connected, each after its `delay`; see [Mock a socket or an event stream](/docs/realtime#mock-a-socket-or-an-event-stream). A 503 for `"times": 1` followed by a 200 tests a retry; a `delay` over the call's `timeout` tests a timeout. Retries, backoff and timeouts run on the same clock as on a phone, so a test sees what the phone would. See [HTTP and JSON](/docs/http-json#work-without-a-real-server).

A big app can split its mocks by area into a `mocks/` folder in its [project folder](/docs/glossary#project-folder), such as `mocks/articles.json` and `mocks/profile.json`. `twila test` and `twila dev` read the `.mocks.json` beside the entry file first, then every `.json` file in `mocks/`, sorted by name, as one list. Other files in the folder are skipped.

`--mocks other.json` picks one file in place of all of these. The same list can answer [native calls](/docs/native-modules#mock-native-calls): `{"native": "Wallet.balance", "result": 120}`. A matching mock wins over a real implementation, so a test can choose the reply. Without one, a native call gets its type's empty value and a warning, so add mocks when a zero or `none` would hide a missing integration.

## Offline

`goOffline()` makes the app's requests get no answer, as with no connection: each fails with status 0. Requests already out fail too. `goOnline()` ends it. Ridge Bank's Forex screen shows the rates it shipped with when offline:

<<< @/snippets/bank-offline-test.twl

`twila drive offline on` and `off` do the same for a [driven app](/docs/drive). Offline, sockets drop and wait, writes made with `queue: true` are kept, and `device.online()` is `false`.

## Time, sockets and events

`wait(seconds)` moves the app's clock on at once, so a test needn't sleep for a reconnect, a retry or a cache to age. `receive(text, from:, event:)` sends a message as the server would. Ridge Bank hears a credit on its live feed:

<<< @/snippets/bank-live-test.twl

And a transfer made offline waits, then goes once the phone is back online:

<<< @/snippets/bank-queued-test.twl

`twila drive pass` and `twila drive receive` do the same for a driven app. See [Realtime and offline](/docs/realtime#test-it).

## Analytics and flags

`tracked()` lists the names given to `track(...)` since launch, so a test can check an event was sent. `flags([...])` turns features on or off, and every view draws again:

<<< @/snippets/bank-flag-test.twl

See [Analytics and flags](/docs/analytics-flags#test-it).

## Stored records

Each `launch` starts with no [stored entity](/docs/local-database) records, as just installed. Add them through the screens, as a person would, then check what shows.

## Face ID and fingerprints

A test can't show a face, so it says how the check turns out. Without it, as in a preview, the phone has nothing set up: `Biometrics.kind()` is `none`.

| Call | From then on |
| --- | --- |
| `biometrics(.pass)` | `Biometrics.check` gives `true`, with Face ID |
| `biometrics(.reject, kind: .fingerprint)` | It gives `false`, with a fingerprint reader |
| `biometrics(.unavailable)` | Nothing is set up |

Views that ask `Biometrics` draw again at once. Ridge Bank locks and unlocks with Face ID:

<<< @/snippets/bank-unlock-test.twl

Each `launch` starts without any `secure stored state`, on a phone too, so the phone's own Keychain is left alone. See [Secure storage and biometrics](/docs/secure-storage#test-it).

## Sign-in

A test never opens a sign-in page. `willSignIn(provider, ...)` says how sign-ins with that provider turn out from then on; a sign-in the test didn't answer is cancelled, on a phone too. Each adds a `handedOff()` line, `sign in with google`. Ridge Bank signs in with Google:

<<< @/snippets/bank-auth-test.twl

See [Sign-in](/docs/sign-in#test-it) for every outcome.

## Permissions and hand-offs

Tests stand in for the phone, on a phone too: nothing is dialled, opened or asked for real. Each permission starts `.notAsked`, and when the app asks, the person allows it. `setPermission(.notifications, to: .denied)` changes one as if in Settings, and runs the app's `on resume`. `handedOff()` lists what the app handed to the phone, one line each: `asked for camera`, `opened settings`, `copied 1020 4471 0063`, `opened https://...` (a `Link` tapped too), `called 0302000000`, `texted 1515: BAL`, `shared text: Paid https://ridge.example/r/1` (a `Share.text`, its text then its link), `notified: Water`, `cancelled notification: Water` and `cancelled all notifications` (see [Notifications](/docs/device-apis#notifications)), `asked for a review`, `sign in with google`, `bought ridge.premium.monthly` and `restored purchases`.

<<< @/snippets/bank-call-test.twl

See [Permissions and hand-offs](/docs/permissions#test-it).

## Location, pickers and the scanner

A test never waits on a GPS fix, a camera or a picker. The phone is nowhere until `setLocation(...)` puts it somewhere; calling it again moves it, and each `on location` showing hears the move. The camera and pickers give small sample files (`photo-1.png`, `document-2.pdf`) unless `willPick([...])` says what the person picks, and `willPick([])` cancels. The scanner reads what `willScan(...)` says, and is closed without it. Each adds `handedOff()` lines, such as `picked 1 image` and `scanned ridge://pay?...`.

Ridge Bank's QR code payment:

<<< @/snippets/bank-scan-test.twl

See [Location, photos, scanning and audio](/docs/location-media#test-it) for every line.

## Push and background refresh

A launched app gets the push token `"twila-test-push-token"`, so its `on pushToken` runs as on a phone. `push(...)` delivers a message, or taps it with `tap: true`. `backgroundRefresh()` runs `on backgroundRefresh` to the end on the test's clock, 30 seconds at most. Ridge Bank's payment alert, tapped before sign-in, then one that comes while it's open:

<<< @/snippets/bank-push-test.twl

See [Push and background refresh](/docs/push#test-it).

## Purchases, contacts and calendar

A test never shows the store's sheet, the contact picker or the calendar editor. The store sells any product at `"$0.99"` and each buy goes through, the contact picker is closed and each event is saved, until the test says otherwise with `products`, `willBuy`, `completePurchase` or `willPickContact`. Each adds a `handedOff()` line, such as `bought ridge.premium.monthly`, `picked Akua Sarpong` or `added Pay Electricity: Prepaid meter 0417 to the calendar`. Ridge Bank picks a recipient from the contacts:

<<< @/snippets/bank-contacts-test.twl

See [In-app purchases, contacts and calendar](/docs/purchases#test-it) for every outcome.

## Payments, eSIMs and visits

A test never shows a wallet's sheet or a checkout page, and never installs an eSIM. A sheet or page the test didn't answer is closed; each eSIM install goes through. `willPay`, `willCheckout` and `willInstallESim` change that, and `visit` moves the phone to a new city. Each adds a `handedOff()` line, such as `paid GHS 295.00 for Twila shop`, `checkout https://pay.example.com/c/abc`, `browsed https://...`, `installed an eSIM` or `watching visits`. Sharing adds `shared statement.csv`, or `shared a picture: ` and the picture's words. The Checkout example pays with a wallet:

<<< @/snippets/examples/checkout/test-wallet.twl

See [Card payments](/docs/payments#test-it), [Travel eSIMs](/docs/esim#test-it), [Watching places](/docs/geofencing#test-it) and [Share](/docs/device-apis#share).

## Widgets and Live Activities

A test never sends a widget to the phone. `widget(name, size:)` gives a widget's words as the app last drew it, and `liveActivities()` the Live Activities showing, as `Name: words`. A widget planned with `at:` counts once its time has come, so move the clock on with `wait(seconds:)`. Ridge Bank's transfer shows on the lock screen until it goes:

<<< @/snippets/examples/bank-widgets/test-transfer.twl

See [Widgets and Live Activities](/docs/widgets#test-it).

## Languages

`launch(Main(), locale: "fr")` starts the app in French, with its `locales/fr.json`; without `locale:` it is English. Tap and wait for the French words. The test's own `date.format()` and `amount.format()` write as the app does; on a phone, in the phone's region. `rightToLeft()` says whether the screen runs from the right:

<<< @/snippets/bank-locale-test.twl

See [Localization](/docs/localization#test-it).

## What tests don't prove

Each `launch` starts with empty storage, so tests are repeatable, but they don't show that yesterday's data loads or that an old saved format still works. Mocks show how the app reacts to known replies, not that the server behaves. Snapshots catch a changed view or argument, not how the screen looks in pixels. Headless tests don't measure scrolling, accessibility or launch time, and the platform interactions they trigger, such as a swipe, a drag or a context menu, run the handler rather than the physical gesture. Permission prompts, Face ID, sign-in pages, the store's sheet, payment sheets and checkout pages, eSIM installs, share sheets, home screen widgets, Live Activities, the contact picker, the calendar editor, location, the camera, the pickers, the scanner, visits, push delivery, background scheduling and the apps a hand-off opens are stood in for, so a test shows the app asked, not what the phone did. A [shared view's](/docs/animation#fly-a-view-between-screens) flight and a `Lottie` only play on a phone and in the web preview; a snapshot shows the `shared=` name. Check those on a phone.

**Next:** see your changes as you type with [Dev mode and hot reload](/docs/dev-mode).
