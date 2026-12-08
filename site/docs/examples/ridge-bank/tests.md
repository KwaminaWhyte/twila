---
title: "Ridge Bank: tests and snapshots"
description: How Ridge Bank's 98 tests are organised and what they can do. Tapping and typing, faking the phone, checking hand-offs and what a screen reader hears, and saving screens as snapshots.
---

# Tests and snapshots

Ridge Bank has 98 tests. Each screen file ends with the tests for its screens, and `model.twl` tests its helpers. They run headless, with no phone and no server, in well under a second on a laptop: the mock file answers requests, and the tests play the person and the phone.

**Files:** the `test` blocks at the end of [`model.twl`](%GITHUB%/blob/main/examples/bank/app/model.twl) and of each file in [`screens/`](%GITHUB%/tree/main/examples/bank/app/screens), and the saved screens in [`screens/snapshots/`](%GITHUB%/tree/main/examples/bank/app/screens/snapshots)

## Run them

```sh
twila test examples/bank
```

That runs every test, grouped by file, and ends with `✓ 98 passed`. Run one file's tests by naming it, or pick tests by name with `--filter`:

```sh
twila test examples/bank --filter "Face ID"
```

```text
examples/bank/app/app.twl
  screens/signin.twl
    ✓ Face ID unlocks the app after it locks (4 ms)
    ✓ a failed Face ID falls back to the PIN (1 ms)
    ✓ Face ID isn't offered without a session or without Face ID (2 ms)
✓ 3 passed
```

| File | Tests | Covers | Guide |
| --- | --- | --- | --- |
| `model.twl` | 5 | Helpers, `with`, optionals, the package, `env` | [Packages](/examples/ridge-bank/packages) |
| `screens/signin.twl` | 19 | PIN, Face ID, Apple and Google, French, push, a refresh | [Sign-in](/examples/ridge-bank/sign-in) |
| `screens/main.twl` | 4 | Tabs, the badge, a receipt and a sheet over the tab bar | [Home](/examples/ridge-bank/home) |
| `screens/home.twl` | 12 | Hide, live feed, offline, flag, the chart and ring, screen reader, languages, the balance widget | [Home](/examples/ridge-bank/home), [Charts](/examples/ridge-bank/charts), [Widgets](/examples/ridge-bank/widgets) |
| `screens/accounts.twl` | 4 | Numbers, copying, a QR code, a wide window | [Home](/examples/ridge-bank/home#the-accounts-screen) |
| `screens/send.twl` | 18 | The whole send flow and its outcomes, a receipt shared as a picture, and the transfer's Live Activity | [Sending money](/examples/ridge-bank/send-money), [Widgets](/examples/ridge-bank/widgets) |
| `screens/cards.twl` | 4 | Turning the card over, limit, freeze, the shared card | [Cards](/examples/ridge-bank/cards) |
| `screens/payments.twl` | 5 | Airtime, saved recipients | [Payments and activity](/examples/ridge-bank/payments-activity) |
| `screens/activity.twl` | 2 | Search, filter, refresh, menu | [Payments and activity](/examples/ridge-bank/payments-activity) |
| `screens/branches.twl` | 6 | Map, nearest branch, reminders | [Branches](/examples/ridge-bank/branches) |
| `screens/profile.twl` | 10 | Hand-offs, notifications, Premium | [Premium](/examples/ridge-bank/premium) |
| `screens/forex.twl` | 4 | Rates, cache, background refresh | [Push and background](/examples/ridge-bank/push-background) |
| `screens/travel.twl` | 5 | Visits, a shared trips card, eSIM outcomes | [Travel](/examples/ridge-bank/travel) |

To run them on a phone, see [Run tests](/docs/tests#run-tests).

## The shape of a test

Every UI test does the same three things: launch a screen, act like the person, then wait for what they'd see.

<<< @/snippets/examples/bank-signin/test-pin.twl

- `launch(SignIn())` starts at any screen or component, not only the first. `launch(Main())` starts signed in on the tabs.
- `enter`, `tap`, `submit`, `swipe`, `menu`, `refresh`, `goBack` and `dismiss` act as the person would. They find things by the text a person sees.
- `waitFor(text:)` waits until that text shows, and fails with the whole screen printed if it doesn't. `sees(...)` checks without waiting.
- `fail(...)` stops the test with your message.

A test for plain code needs no `launch`:

<<< @/snippets/examples/bank-tests/model-test.twl

## Playing the phone

Tests answer for the phone and the outside world, so each outcome can be tested on purpose:

| In a test | Plays | Used in |
| --- | --- | --- |
| `goOffline()`, `goOnline()` | The connection | Home, Send, Forex |
| `receive(...)`, `push(...)`, `backgroundRefresh()`, `open(...)` | The server and the phone | Home, Sign-in, Forex |
| `biometrics(.pass)` | Face ID or a fingerprint | Sign-in |
| `willSignIn(...)` | Apple or Google | Sign-in |
| `setPermission(...)`, `setLocation(...)`, `visit(...)` | Settings, GPS and arriving abroad | Profile, Branches, Travel |
| `willPick(...)`, `willPickContact(...)`, `willScan(...)` | Pickers and the scanner | Send |
| `willBuy(...)`, `completePurchase(...)` | The store | Premium |
| `willInstallESim(...)` | Installing an eSIM | Travel |
| `flags([...])` | The flag server | Home |
| `resize(...)`, `locale:` | A tablet, a language | Accounts, Home, Sign-in |
| `wait(3)` | Time passing, at once | Send |

See [Tests](/docs/tests) for the full list.

## Hand-offs

When the app hands something to the phone (a call, a link, the clipboard, a permission prompt), nothing really happens in a test. Instead `handedOff()` lists it, one line each:

<<< @/snippets/examples/bank-tests/handed-off.twl

**Chat with us** opens WhatsApp with a message already typed, `Link.open("https://wa.me/233500000000?text={...urlEncoded()}")`, so it shows as `opened https://wa.me/...` with the message percent-encoded. Other tests check `"copied 1020 4471 0063"`, `"asked for camera"`, `"scanned ..."`, `"bought ridge.premium.monthly"`, `"shared a picture: ..."`, `"installed an eSIM"` and more. See [Permissions and hand-offs](/docs/tests#permissions-and-hand-offs).

## What a screen reader hears

`spoken()` lists what a screen reader would say for the screen, in order:

<<< @/snippets/examples/bank-tests/spoken.twl

Main's tests use it to check the tab bar is covered by a pushed screen and by a sheet:

<<< @/snippets/examples/bank-tests/sheet.twl

See [Accessibility](/docs/accessibility).

## Snapshots

A snapshot saves the whole screen as text, and later runs fail if it changes:

<<< @/snippets/examples/bank-tests/snapshot-test.twl

The first run writes `screens/snapshots/signin/the sign-in screen and its PIN error look as saved - short PIN.txt`:

<<< @/snippets/examples/bank-tests/snapshot.txt

Each view with its arguments, indented under its parent. A change to any of them fails the test and prints the changed line, `-` as saved and `+` as now. If the change is meant, `twila test --update` saves the screens again; check the new files in your diff. Runs on a phone save `.ios.txt` and `.android.txt` files beside these, since each platform keeps its own. The [Cards page](/examples/ridge-bank/cards#things-to-try) shows a real failure. See [Snapshots](/docs/tests#snapshots).

## Twila features it uses

| Feature | Read more |
| --- | --- |
| `test`, `launch`, `tap`, `enter`, `waitFor` | [Tests](/docs/tests) |
| Mocks for requests and native calls | [Mock requests and native calls](/docs/tests#mock-requests-and-native-calls) |
| `handedOff()` | [Permissions and hand-offs](/docs/tests#permissions-and-hand-offs) |
| `spoken()` | [Accessibility](/docs/accessibility) |
| `snapshot`, `--update` | [Snapshots](/docs/tests#snapshots) |
| `twila drive`, for the same actions on a running app | [Driving an app](/docs/drive) |

## Things to try

1. **Break something and read the failure.** Change a label in any screen and run that file's tests. The failure prints what the screen showed instead.
2. **Write a test.** Add one to `screens/accounts.twl` that taps Home's **Hide** and checks Accounts shows `GHS ••••••`.
3. **Run one test** with `--filter` and a few words of its name.
