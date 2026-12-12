---
title: "Driving an app"
description: "Use a running app from the terminal, as a person or an agent would."
lastUpdated: 1796774400000
prev: {"text":"Dev mode and hot reload","link":"/docs/dev-mode"}
next: {"text":"Crash reports and logs","link":"/docs/crashes"}
---

# Driving an app

`twila drive` uses a running app from the terminal: it reads the screen, taps, types and waits, so you or an AI agent can check behaviour without touching a phone.

An agent connected to [`twila mcp`](/docs/mcp) gets each command as a tool, such as `drive_tap` and `drive_tree`, that reaches the same session.

```sh
twila drive launch examples/notes.twl
twila drive tree
twila drive type "Write a note" "Buy kenkey"
twila drive tap "Save"
twila drive wait "All synced"
twila drive stop
```

`launch` starts the app headless. `tree` prints the screen as a tree of views. `type` finds the field by its placeholder, `tap` finds what shows that text, and `wait` waits for text to appear. Notes answers its upload from `notes.mocks.json`, so this works without a server.

## Drive a dev session

With `twila dev --web`, `--android` or `--ios` running, run `twila drive` commands from another terminal in the same folder. They go to the app that session started: the browser preview, the phone or the simulator. Starting a new session, or `launch`, replaces the one that folder had.

A command run where no app is running says how to start one:

```text
Error: no app is running here: start one with `twila drive launch` in the project folder
```

On a phone, a command waits up to 60 seconds for a dev host that hasn't connected yet, and 10 seconds for one that was connected and went quiet. `twila drive` refuses a dev host built from other Twila sources than your `twila`, and prints the command that rebuilds it; see [Android](/docs/android#a-dev-host-that-matches-your-twila) and [iOS](/docs/ios#keep-the-dev-host-current).

## Commands

| Command | Does |
| --- | --- |
| `launch [app.twl] [--mocks m.json]` | Start the app headless, stopping any running one. In a project folder it finds `app/app.twl` |
| `tree [--frames]` | Print the screen as a tree of views, with positions if asked |
| `tap <text or #id>` | Tap what shows this text: a button, a row, a checkbox, a tab, or a view whose `says:` is this text |
| `type <text or #id> <value>` | Type into the field with this placeholder |
| `submit <text or #id>` | Press return on the field with this placeholder, running its `submit:` |
| `wait <text> [seconds]` | Wait until this text shows; 5 seconds by default |
| `back` | Go back as the person would; a `confirmLeave` screen asks first |
| `dismiss` | Close the modal or sheet showing |
| `open <url>` | Open the app with a link, running its `on open(link)` |
| `refresh` | Pull the list showing down |
| `scrollToEnd` | Scroll the list showing to its end, so its [`more:`](/docs/lists#load-more-at-the-end) loads the next page. On a phone, the real list scrolls to its last row |
| `scrollTo <n>` | Scroll the list showing (one with [`at:`](/docs/lists#open-at-an-item-or-go-to-one)) to item `n`, from 0 |
| `swipe <row> <action>` | Tap one of a row's swipe actions |
| `swipe <text> <left\|right\|up\|down>` | Swipe what shows this text that way, running its `on swipe` |
| `longPress <text>` | Press and hold, running its `on longPress` |
| `doubleTap <text>` | Tap twice, running its `on doubleTap` |
| `drag <text> <dx> <dy>` | Drag by `dx`, `dy` points and let go, running `on drag` then `on dragEnd` |
| `pinch <text> <scale>` | Pinch to this scale, running its `on pinch`, then `on pinchEnd` |
| `rotate <text> <degrees>` | Turn it with two fingers, running its `on rotate`, then `on rotateEnd` |
| `menu <text> <action>` | Press and hold what shows this text and tap `action` in its [`menu:`](/docs/platform-interactions#context-menus) |
| `spoken` | Print what a screen reader says on the screen, one item per line; see [Accessibility](/docs/accessibility#check-it-in-a-test) |
| `state` | Print the current screen's state |
| `offline <on\|off>` | Give the app's requests no answer, as with no connection, or end that; see [Offline](/docs/tests#offline) |
| `pass <seconds>` | Move the clock on: sleeps end, retries and reconnects go, cached answers age |
| `receive <url> <text> [event]` | The server sends `text` on the open socket or event stream whose address starts with `url`; see [Realtime and offline](/docs/realtime#test-it) |
| `locale [code]` | Show the app in another language, as if the phone's changed (`fr`, `ar-EG`); without a code, print the current one. See [Localization](/docs/localization#try-it-in-a-running-app) |
| `permission <kind> <status>` | Set a permission as if changed in Settings, such as `permission camera denied`; the app's `on resume` runs |
| `handedOff` | Print what the app handed to the phone, one per line: `called 0302000000` |
| `willSignIn <provider> [outcome] [email] [name]` | How sign-ins with a provider turn out from now on, without a browser: `pass`, `cancel`, `reject` or `unavailable`; see [Sign-in](/docs/sign-in#drive-it) |
| `products <id>...` | The store sells only these products, as a test's `products([...])` does; see [In-app purchases](/docs/purchases#drive-it) |
| `willBuy <purchased\|pending\|cancelled\|failed>` | How each `Store.buy` turns out from now on |
| `completePurchase <id>` | Bought outside `Store.buy`, as when a parent approves it: the app's `on purchase(t)` runs |
| `willPickContact <name> <phone>` | Who the person picks the next time the app shows the contact picker |
| `addEvent <title> <starts> <ends>` | An event in the phone's calendar, with times in seconds since 1970; see [Read the calendar](/docs/purchases#read-the-calendar) |
| `setPlace <city> <country> [code] [name]` | What `Location.name(of:)` answers from now on |
| `willPay <pass\|cancel\|decline\|unavailable> [token]` | How Apple Pay and Google Pay sheets turn out from now on, without a wallet; see [Card payments](/docs/payments#drive-it) |
| `willCheckout [url]` | Where checkout pages come back to from now on; no address closes them |
| `willInstallESim <installed\|handedOff\|cancelled\|failed\|unsupported>` | How each `ESim.install` turns out from now on; see [Travel eSIMs](/docs/esim#test-it) |
| `visit <city> <country> [code]` | The phone arrives there: the app's `on visit` runs; see [Follow trips](/docs/geofencing#follow-trips-visits) |
| `stopHere [minutes]`, `leaveHere` | The phone has stopped where `setLocation` put it, and goes: the app's `on stop` runs; see [Notice a stop](/docs/geofencing#notice-a-stop) |
| `willFind <id> [name] [rssi] [services...]` | A Bluetooth device nearby, found when the app scans: `willFind hr-1 "Polar H10" -60 180D`; see [Bluetooth](/docs/device-apis#bluetooth) |
| `setCharacteristic <id> <service> <characteristic> [bytes...]` | The device holds these bytes: `read` gives them, and a subscription's `on reading` hears them now |
| `setBluetooth <on\|off>` | Bluetooth turned on or off: off, calls fail with `.off` |
| `loseDevice <id>` | The device goes out of range and drops |
| `tracked` | Print the names the app gave `track(...)`, one per line; see [Analytics and flags](/docs/analytics-flags#test-it) |
| `flags <name=on\|off>...` | Set feature flags as the app's server would: `flags newHome=on beta=off` |
| `location <lat> <lng> [metres]` | Put the phone there, with that accuracy: `Location.current()` gives it, `on location` hears it, and `on region` runs for each watched region it goes into or out of |
| `region <enter\|leave> <id>` | The phone crossed a watched region: the app's `on region` runs; see [Watching places](/docs/geofencing#drive-it) |
| `pick [file ...]` | What the camera and pickers give from now on; no files cancels |
| `scan [code]` | The code the scanner reads from now on; no code closes it |
| `push <open\|tap> <json>` | A push message, as `{"title": ..., "body": ..., "data": {"link": ...}}`: `open` delivers it to the open app (its `on push`), `tap` taps it (its link opens through `on open`) |
| `backgroundRefresh` | Run the app's `on backgroundRefresh` to the end |
| `biometrics <pass\|reject\|unavailable> [face\|fingerprint]` | On a phone, how Face ID or the fingerprint reader answers; see [Secure storage and biometrics](/docs/secure-storage#unlock-with-face-id-or-a-fingerprint) |
| `widget <name> [size]` | Print a widget's words as the app last drew it, at `small` unless named: `widget Balance medium`; see [Widgets](/docs/widgets#drive-it) |
| `liveActivities` | Print the Live Activities showing, one per line: `Transfer: Sending to Ama Mensah, GHS 50.00` |
| `logs` | Print requests, `log(...)` lines, native calls, crashes and reloads since the last call |
| `stop` | Stop the app |

`twila drive help` prints the list for your build.

## How matching works

Commands match views on the current screen, by the text they show or by their [`says:`](/docs/accessibility), what a screen reader calls them. A component that shows only an icon and a count, with `Column(says: "Saved stories")` and `on tap`, is tapped by that label:

```sh
twila drive tap "Saved stories"
```

```text
tapped @Saved #4
```

When nothing matches, the error lists what on the screen can take that action, up to eight, so a typo is quick to spot. In the counter example:

```text
error: nothing to tap shows "Tap you"
    on screen: Button #5 "Tap me"
```

Controls in hidden tabs are ignored, so a button with the same label on another tab can't take a tap. Tapping a tab's label switches to it, and sets a bound `Tabs(selection:)`. In a `twila dev --web` session, the browser preview switches to that tab too. A screen's search field is called `Search`: `twila drive type "Search" "es"`.

`swipe "Kofi" "Star"` runs the row's declared action rather than faking a finger. After an action changes a row's text, use the new text; in the [Payees fixture](/docs/platform-interactions#test-it), starred Kofi reads `★ Kofi`.

## Gestures and menus

The gesture commands find the component showing that text and run its [gesture handlers](/docs/animation#gestures); `menu` runs a button from a view's context menu. With the [gestures sample](/docs/animation#gestures) launched:

```sh
twila drive drag "Pull me" 0 120
twila drive wait "Last pull: 120"
twila drive doubleTap "Pull me"
twila drive longPress "Pull me"
```

The last command fails with ``nothing with `on longPress` shows "Pull me"``: the card has no `on longPress`. `menu` lists the buttons a menu has when the one you name isn't there. `swipe` with a direction runs `on swipe` when a component showing that text has one; otherwise it is a list row's swipe action.

## Leave screens and answer questions

`back` goes back like the back button and fails on the first screen. `dismiss` closes a modal, full-screen modal or sheet, and fails on a pushed screen. Both ask first on a screen with [`confirmLeave`](/docs/navigation#ask-before-leaving). On Ridge Bank's Send screen:

```sh
twila drive type "Amount in GHS" "50"
twila drive back
twila drive wait "Discard this payment?"
twila drive tap "Keep editing"
twila drive back
twila drive tap "Discard"
```

A screen closed this way hands `none` to the `await go` that opened it.

## Open a link

```sh
twila drive launch examples/bank
twila drive open "ridge://card/9967"
twila drive type "PIN" "1234"
twila drive tap "Sign in"
twila drive wait "Freeze card"
```

Before sign-in, Ridge Bank keeps the card link and opens it once the PIN is in. An app without `on open(link)` fails the command with a message.

## Read what happened

`twila drive offline on` cuts the connection: requests already out fail, sockets drop, and new requests get no answer until `twila drive offline off`. Use it to check what a screen shows offline, then that it recovers. `twila drive pass 30` lets 30 seconds go by at once, so a socket connects again or a cached answer ages without waiting. `twila drive receive` sends a message on an open socket or event stream, as the server would:

```sh
twila drive receive wss://chat.example.com/room "Kofi: on my way"
```

`twila drive locale ar` shows the app in Arabic, from the right; `twila drive locale` prints the language, with `(right to left)` when it is:

```sh
twila drive locale ar
twila drive locale
```

```text
now in ar
ar (right to left)
```

`permission` and `handedOff` check [permissions and hand-offs](/docs/permissions) without a phone. A driven app stands in for the phone, so a call or a link is recorded, not made:

```sh
twila drive permission notifications denied
twila drive tap "Turn on"
twila drive handedOff
```

`handedOff` prints what has been handed off so far; an `async` handler may still be waiting when `tap` returns, so `wait` for what the screen shows next before you read it.

`location`, `pick` and `scan` stand in for the GPS, the camera, the pickers and the scanner, as `setLocation`, `willPick` and `willScan` do in a test. On Ridge Bank's Send screen:

```sh
twila drive scan "ridge://pay?to=0244987654&network=mtn"
twila drive tap "Scan a merchant's QR code"
twila drive wait "Send to Akua Sarpong"
```

See [Location, photos, scanning and audio](/docs/location-media#drive-it).

`push` and `backgroundRefresh` stand in for the phone's push service and scheduler, as `push(...)` and `backgroundRefresh()` do in a test. On Ridge Bank, signed in:

```sh
twila drive push open '{"title": "You received GHS 50.00", "data": {"kind": "credit", "from": "Kwame Asante", "amount": "50", "reference": "TX-900002"}}'
twila drive wait "GHS 15,790.55"
twila drive push tap '{"title": "You received GHS 50.00", "data": {"link": "ridge://receipt/TX-900002"}}'
twila drive wait "TX-900002"
twila drive backgroundRefresh
```

`logs` then shows `push: "You received GHS 50.00" tapped` and the refresh's requests. See [Push and background refresh](/docs/push#drive-it).

`willSignIn` answers sign-ins as `willSignIn(...)` does in a test. Answer before you tap; a sign-in you didn't answer starts for real. On the club sample from [Sign-in](/docs/sign-in):

```sh
twila drive willSignIn google pass kofi@example.com "Kofi Boateng"
twila drive tap "Continue with Google"
twila drive handedOff
```

`handedOff` then prints `sign in with google`.

The store and the contact picker answer as in a test. On the cookbook sample from [In-app purchases, contacts and calendar](/docs/purchases):

```sh
twila drive willBuy pending
twila drive wait 'Get Pro for $4.99 a year'
twila drive tap 'Get Pro for $4.99 a year'
twila drive completePurchase cookbook.pro.yearly
twila drive handedOff
```

`handedOff` then prints `tried to buy cookbook.pro.yearly: pending` and `bought cookbook.pro.yearly`, and the app's `on purchase(t)` has turned Pro on. `willPickContact "Kate Bell" "(555) 564-8583"` answers the next contact picker.

`tracked` prints what the app gave `track(...)`, and `flags newHome=on` turns a feature flag on, in a `launch`ed app and in a `twila dev` session alike. A value other than `on` or `off` is an error.

`state` shows the screen's state, which helps tell an input problem from a display problem. `logs` shows requests, the app's `log(...)` lines, crashes, reloads and [native calls](/docs/native-modules) with their arguments; see [Crash reports and logs](/docs/crashes). A logged native call shows the call reached the bridge, not that the phone finished the action.

Tests use the same operations through `TestApp`: see [Tests](/docs/tests).

**Next:** read the log and crash reports in [Crash reports and logs](/docs/crashes).
