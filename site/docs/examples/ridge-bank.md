---
title: "Ridge Bank: overview"
description: A full mobile bank written in Twila, split into 18 files. What it does, how the files fit together, and how to run it and its 98 tests.
---

# Ridge Bank

Ridge Bank is a complete mobile banking app. You sign in with a PIN, Face ID, Apple or Google, see balances update live, and send mobile money with a review step and a receipt. You can also freeze a card, buy airtime, find a branch on a map, subscribe to a premium plan, follow a trip abroad and install travel data as an eSIM. Payment alerts come by push, and the balance shows on the home screen and a transfer on the lock screen. The app charts spending with a budget ring, shows a QR code to be paid into and shares receipts as pictures. It's in French and Arabic too, and has 98 tests.

It's a demonstration. The accounts are made up, the PIN is checked on the phone, and a mock file answers every request. No bank, mobile money network or payment provider is connected.

**Level:** complete app. **Folder:** [`examples/bank/`](%GITHUB%/tree/main/examples/bank)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-signin.webp" alt="Ridge Bank's sign-in screen: Welcome back, a phone number, a PIN field, Sign in, Continue with Apple and Continue with Google." width="390" height="848" loading="lazy"><figcaption>Sign-in.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-home.webp" alt="Ridge Bank's Home tab: a dark balance card with GHS 15,740.55, Send, Airtime, Accounts and Forex shortcuts, and a Week and Month spending picker." width="390" height="848" loading="lazy"><figcaption>Home, with a live balance.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-review.webp" alt="The Review screen: GHS 200.00 to Ama Mensah, the account, amount, fee, total and note, and a Send GHS 200.00 button." width="390" height="848" loading="lazy"><figcaption>Reviewing a transfer.</figcaption></figure>
</div>

All screenshots in this guide come from the iOS simulator, with the app running in Twila's dev host. They were taken before the spending chart became the built-in `Chart`, so Home still shows a placeholder where the chart now is.

## Run it

From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila check examples/bank
twila dev --web examples/bank
```

```text
✓ checked 20 files: no errors
```

You give the commands the project folder; they run its entry, `app/app.twl`, which pulls in the rest. The 20 files are the bank's 18 and the 2 of the [ghphone package](/examples/ghphone). In the preview, enter the demo PIN **1234** and tap **Sign in**.

Run every test:

```sh
twila test examples/bank
```

The output lists 98 tests, grouped by file, and ends with `✓ 98 passed`. To run one screen's tests, name its file: `twila test examples/bank/app/screens/cards.twl`. See [Tests and snapshots](/examples/ridge-bank/tests).

To run it on a phone, install the Android or iOS dev host first ([Android](/docs/android), [iOS](/docs/ios)). Everything in it, the chart included, runs in the dev hosts: it has no Swift or Kotlin of its own. The home screen widget and the Live Activity need a `twila build`; see [Widgets and Live Activities](/examples/ridge-bank/widgets).

## The files

The Twila code is in `app/`. The settings, locks, mocks, translations and pictures sit beside that folder, at the top of the project.

| File | What it holds | Guide |
| --- | --- | --- |
| `app/app.twl` | The app: theme, shared state, the handlers for links, push, purchases, visits, crashes and the background, and drawing the balance widget | This page, [Push and background](/examples/ridge-bank/push-background), [Travel](/examples/ridge-bank/travel), [Widgets](/examples/ridge-bank/widgets) |
| `app/model.twl` | Types (accounts, payments, cards, branches) and helpers that format and price them | Throughout |
| `app/sample.twl` | The made-up accounts, recipients, cards, rates and branches it starts with | This page |
| `app/components.twl` | Rows and the card face the screens share | [Cards](/examples/ridge-bank/cards), [Payments](/examples/ridge-bank/payments-activity) |
| `app/screens/signin.twl` | Sign-in | [Sign-in and security](/examples/ridge-bank/sign-in) |
| `app/screens/main.twl` | The four tabs | [Home](/examples/ridge-bank/home) |
| `app/screens/home.twl`, `accounts.twl` | Home, with the spending chart, and the accounts screen with QR codes | [Home](/examples/ridge-bank/home), [Charts](/examples/ridge-bank/charts) |
| `app/screens/send.twl` | Recipients, amount, review and receipt | [Sending money](/examples/ridge-bank/send-money) |
| `app/screens/cards.twl` | Cards and one card | [Cards](/examples/ridge-bank/cards) |
| `app/screens/payments.twl`, `activity.twl` | Payments, airtime, saved recipients, activity | [Payments and activity](/examples/ridge-bank/payments-activity) |
| `app/screens/branches.twl` | The branches map | [Branches](/examples/ridge-bank/branches) |
| `app/screens/premium.twl`, `profile.twl` | Ridge Premium and the Profile tab | [Premium](/examples/ridge-bank/premium) |
| `app/screens/forex.twl` | Exchange rates | [Push and background](/examples/ridge-bank/push-background) |
| `app/screens/travel.twl` | Trips, a shareable trips card and travel data | [Travel](/examples/ridge-bank/travel) |
| `app/widgets.twl` | The Balance widget and the Transfer Live Activity | [Widgets and Live Activities](/examples/ridge-bank/widgets) |
| `twila.toml`, `twila.lock`, `stored.lock` | App settings, the pinned package, the saved record layout | Throughout |
| `mocks/bank.json` | Answers to every request, for dev and tests | Throughout |
| `locales/fr.json`, `ar.json` | French and Arabic | [Localization](/examples/ridge-bank/localization) |
| `assets/success.json` | The tick animation on a fresh receipt | [Sending money](/examples/ridge-bank/send-money) |

Each screen file ends with the tests for its screens.

## How the files connect

Each file brings in what it uses, by path, and only names marked `pub` can be used from outside a file. `app.twl` starts like this:

<<< @/snippets/examples/bank/uses.twl

`use device` and `use time` are standard library modules. `"./model"` is the file `app/model.twl` beside this one, and `{ ... }` lists the names it takes. Screens use `"../model"`, since they're one folder down. See [Modules](/docs/modules).

## The theme

<<< @/snippets/examples/bank/theme.twl

One `theme` block names the app's colors, text styles, corner radius and spacing. `#F6F5F1 / #0E1420` is a light and a dark value: the app follows the phone's dark mode. Views then say `background: .ink`, `style: .amount` or `padding: .gutter` instead of raw values. See [Theming and dark mode](/docs/theming).

## The app and its shared state

<<< @/snippets/examples/bank/app-state.twl

State on the `app` is shared by every screen, read and written as `app.accounts`, `app.tab` and so on. Four kinds are in use:

- `state`: kept in memory while the app runs (the accounts, which tab shows).
- `stored state`: saved on the phone (hide balances, alerts on, whether the sample recipients were saved, the countries visited).
- `secure stored state`: saved in the Keychain or Keystore (the session, the linked account). See [Sign-in and security](/examples/ridge-bank/sign-in).
- Records in a local database: saved recipients are a `stored entity`, `Payee`. See [Sending money](/examples/ridge-bank/send-money#saved-recipients-are-records).

`start SignIn()` opens sign-in first.

## When the app starts

<<< @/snippets/examples/bank/on-appear.twl

<<< @/snippets/examples/bank/check-alerts.twl

On the first launch only, `on appear` saves four sample recipients. Each launch it checks whether the phone allows notifications, and asks the store whether the user has Premium. `on resume` checks notifications again when the app comes back, for example from Settings, where the user may have just turned them on.

## Talking to the server

<<< @/snippets/examples/bank/api.twl

Every request goes through one `http.client`, so the base URL and timeout are set in one place. `env.apiBase` comes from `twila.toml`:

<<< @/snippets/examples/bank/env.toml

`[env]` gives every environment's value and `[env.staging]` overrides it for staging. `twila dev`, `run` and `test` use the `dev` environment and `twila build` uses `production`, so both get `https://api.example.com`; `twila build ... --env staging` gets the staging server. See [Environments and secrets](/docs/environments) and [A client for one server](/docs/http-json#a-client-for-one-server).

Requests then look like `api.get("/rates")` or `api.post("/transfers", json: payment)`, and `mocks/bank.json` answers them during dev and tests.

## Crash reports and analytics

<<< @/snippets/examples/bank/on-crash.twl

`on crash(report)` sends a crash, with the app's last log lines, to the bank's server. `on track(event)` receives every `track(...)` call; here it only logs it. See [Crash reports and logs](/docs/crashes) and [Analytics and flags](/docs/analytics-flags).

## The app's identity

<<< @/snippets/examples/bank/app.toml

The `[app]` section names the app, its ID and version, the `ridge://` link scheme, the home-screen icon and the splash color. See [App configuration](/docs/app-configuration).

## Guides by area

<ExampleCards group="Ridge Bank" />

<ExampleCards group="Under the hood" />

## Full source of app.twl

The other files are at the end of each area's guide.

<<< @/snippets/examples/full/bank/app/app.twl

::: details sample.twl: the made-up data
<<< @/snippets/examples/full/bank/app/sample.twl
:::

::: details model.twl: types and helpers
<<< @/snippets/examples/full/bank/app/model.twl
:::

::: details components.twl: shared rows and the card face
<<< @/snippets/examples/full/bank/app/components.twl
:::

::: details twila.toml
<<< @/snippets/examples/full/bank/twila.toml
:::

::: details mocks/bank.json
<<< @/snippets/examples/full/bank/mocks/bank.json
:::
