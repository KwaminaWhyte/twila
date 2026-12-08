---
title: "Travel eSIMs"
description: "Install an eSIM the app sold with ESim.install, and hear honestly how it went: installed, handed to the phone's own setup, cancelled, failed or not possible here. Tested with willInstallESim."
lastUpdated: 1796688000000
prev: {"text":"Card payments and the in-app browser","link":"/docs/payments"}
next: {"text":"Built-in views","link":"/docs/built-in-views"}
---

# Travel eSIMs

An app that sells mobile data for travel can install the eSIM on the phone itself, from the activation code its server gives (ADR-044). `ESim` is built in: no import and no native code of your own.

| Call | Does |
| --- | --- |
| `ESim.available()` | `true` when the phone has an eSIM and an app can start installing one |
| `await ESim.install(code)` | Installs the eSIM with this activation code (`LPA:1$smdp.example.com$...`) and says how it went |
| `ESim.openSettings()` | Opens the phone's mobile data settings, where the person turns the line and roaming on |

## How it went

The phones don't always install in the app, and don't always say how it ended. `ESim.install` gives an `ESimInstall` that says what really happened:

<<< @/snippets/esim-api.twl

| Case | What to tell the person |
| --- | --- |
| `.installed` | It's on the phone. Say how to turn it on when they land |
| `.handedOff` | The phone's own eSIM setup took over. They finish there, and the app can't tell how it ended |
| `.cancelled` | They said no on the phone's screen. Nothing changed |
| `.failed` | The phone tried and couldn't: a used or wrong code, no connection, or a phone locked to a carrier |
| `.unsupported` | This phone can't take an eSIM from an app |

## On each phone

- **Android** installs in the app, after Android's own consent screen. When Android won't, the code goes to Android's install link or the SIM settings, and the result is `.handedOff`. An error after consent with no detail is taken as `.cancelled`, since Android doesn't always tell a refusal from a failure. An app named in the eSIM profile's carrier privileges installs with no consent screen.
- **iOS 17.4 and later** hand the code to Apple's eSIM setup (`.handedOff`), unless Apple gave the app its carrier eSIM entitlement, which only carriers and their partners get. With it, the eSIM installs in the app. Earlier iOS versions give `.unsupported`.

`ESim.openSettings()` opens mobile data settings on Android. On iOS there's no public address for them, so it opens the app's own settings when the phone won't take the private one.

## Ridge Bank's travel data

Ridge Bank's Travel screen buys a 5 GB travel eSIM from the bank's server and installs it, with a message for each outcome:

<<< @/snippets/examples/bank-travel/get-data.twl

The button shows only when `ESim.available()` is true; otherwise the screen says the phone can't take one. See [the Travel guide](/examples/ridge-bank/travel).

## Test it

Tests never touch a SIM. Each install is `.installed` until the test says otherwise:

<<< @/snippets/esim-test-api.twl

`willInstallESim(outcome: .unsupported)` also makes `ESim.available()` false. `handedOff()` adds a line for each install: `installed an eSIM`, `opened the eSIM setup`, `cancelled the eSIM install`, `couldn't install the eSIM` or `can't install an eSIM here`. `ESim.openSettings()` adds `opened mobile data settings`.

<<< @/snippets/examples/bank-travel/test-esim.twl

In a [driven app](/docs/drive), `twila drive willInstallESim handedOff` does the same, and answers `eSIM installs are handedOff`.

## What tests don't prove

Try a real activation code from your eSIM provider on both phones before you ship. Check what Apple's setup and Android's consent screen show, a code that was already used, and a phone locked to a carrier.

**Next:** look up every view and argument in [Built-in views](/docs/built-in-views).
