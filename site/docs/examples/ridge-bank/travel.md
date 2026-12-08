---
title: "Ridge Bank: travel"
description: Ridge Bank's Travel screen. The countries a trip reaches, noted by the phone as it arrives with the app closed, a trips card shared as a picture, and travel data installed as an eSIM, with a message for every outcome.
---

# Travel

Profile's **Travel** opens a screen for trips abroad. **Follow my trips** has the phone note each country it arrives in, even with the app closed, and welcome the person with a notification. The countries show on a card, and **Share my trips** sends that card as a picture. **Get travel data** buys a 5 GB eSIM from the bank and installs it on the phone.

**Files:** [`screens/travel.twl`](%GITHUB%/blob/main/examples/bank/app/screens/travel.twl), `on visit` and `visited` in [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl), the `/esims` answer in [`mocks/bank.json`](%GITHUB%/blob/main/examples/bank/mocks/bank.json)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-travel.webp" alt="Travel: Your trips with a dark card reading Ridge trips, 2 countries, Ghana · Portugal; Share my trips; Stop following my trips; Travel data with This phone can't take an eSIM; and Mobile data settings." width="390" height="848" loading="lazy"><figcaption>After arriving in Lisbon. The simulator can't take an eSIM, and says so.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-share.webp" alt="The iOS share sheet over the Travel screen, headed by a picture of the trips card and the words My trips with Ridge, with Save Image among the actions." width="390" height="848" loading="lazy"><figcaption>Share my trips: the card as a picture.</figcaption></figure>
</div>

## Getting there

<<< @/snippets/examples/bank-travel/profile-row.twl

A row on Profile, like the others there, opens `Travel`.

## The screen

<<< @/snippets/examples/bank-travel/screen.twl

The screen has two halves:

- **Your trips.** `Location.watchingVisits()` says whether the phone is following trips. If it is, the card shows the countries so far, with **Share my trips** and a button to stop. If not, a line says what following does and **Follow my trips** starts it.
- **Travel data.** `ESim.available()` says whether this phone can take an eSIM. While installing, a spinner shows; afterwards, `said` holds what happened.

**Mobile data settings** opens the phone's settings, where the person turns the new line and roaming on when they land.

## Following trips

<<< @/snippets/examples/bank-travel/follow.twl

Visits need location all the time, as the bank's [branch reminders](/examples/ridge-bank/branches) do, so the button asks for `.locationAlways` first. If the person says no, the screen says where to change it.

The app keeps the countries in `stored state`, so they survive restarts:

<<< @/snippets/examples/bank-travel/visited.twl

The phone wakes the app each time it arrives somewhere new, open, behind or closed:

<<< @/snippets/examples/bank-travel/on-visit.twl

Only the country is kept, once. Outside Ghana (`countryCode` `"GH"`), a notification and a toast welcome the person. See [Follow trips](/docs/geofencing#follow-trips-visits).

## Sharing the trips card

<<< @/snippets/examples/bank-travel/trips-card.twl

`TripsCard` is an ordinary component, shown on the screen. **Share my trips** passes the same component to `Share.image`, which lays it out off the screen, has the phone draw it into a PNG and opens the share sheet with it and the text "My trips with Ridge". The picture is what the phone draws, in the app's theme. See [Share](/docs/device-apis#share).

Receipts share the same way; see [Sending money](/examples/ridge-bank/send-money#share-a-receipt-as-a-picture).

## Travel data as an eSIM

<<< @/snippets/examples/bank-travel/get-data.twl

The bank's server sells the eSIM and answers with its activation code. In dev and tests, the mock answers:

<<< @/snippets/examples/bank-travel/mock.json

`ESim.install(code.code)` installs it and says how it went, and `match` gives each outcome its own message. On Android it usually installs in the app, after Android's consent screen. On an iPhone, the code usually goes to Apple's eSIM setup (`.handedOff`), and the person finishes there. See [Travel eSIMs](/docs/esim).

## The tests

<<< @/snippets/examples/bank-travel/test-trips.twl

`visit(city:, country:, countryCode:)` says the phone arrived somewhere. Lisbon is welcomed; Porto is in the same country, so nothing new is added, though the person is welcomed again. `handedOff()` shows the permission asks, `watching visits`, each welcome as `notified: Welcome to Portugal`, and the shared picture with the card's words: "Ridge trips, 1 country, Portugal". Without location all the time, a visit does nothing.

<<< @/snippets/examples/bank-travel/test-esim.twl

`willInstallESim(outcome:)` says how installs turn out: `.handedOff` for Apple's setup, `.unsupported` for a phone without an eSIM, which hides the button.

```sh
twila test examples/bank/app/screens/travel.twl
```

```text
examples/bank/app/app.twl
  screens/travel.twl
    ✓ a trip abroad is noted and shared as a picture (0 ms)
    ✓ without location all the time, trips aren't followed (0 ms)
    ✓ travel data installs an eSIM (0 ms)
    ✓ an eSIM the phone's setup takes over says where to finish (0 ms)
    ✓ a phone without an eSIM isn't offered travel data (0 ms)
✓ 5 passed
```

## Drive it

From `examples/bank`, signed in:

```sh
twila drive tap Profile
twila drive tap Travel
twila drive tap "Follow my trips"
twila drive permission locationAlways granted
twila drive visit Lisbon Portugal PT
twila drive wait "Welcome to Portugal"
twila drive willInstallESim handedOff
twila drive tap "Get travel data"
twila drive wait "Finish installing"
```

`visit` answers `at Lisbon, Portugal`. In a headless `twila drive launch` session, grant `locationAlways` with `permission` as above, or the visit isn't heard. `handedOff` then ends with `watching visits` and `opened the eSIM setup`. See [Driving an app](/docs/drive).

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Location.watchVisits`, `on visit` | Following trips | [Watching places](/docs/geofencing#follow-trips-visits) |
| `Permissions.ask(.locationAlways)` | Follow my trips | [Permissions and hand-offs](/docs/permissions) |
| `stored state` | `visited` | [State and stored state](/docs/state) |
| `Share.image` | Share my trips | [Device APIs](/docs/device-apis#share) |
| `ESim.available`, `install`, `openSettings` | Travel data | [Travel eSIMs](/docs/esim) |
| `match` on an enum | Each install's message | [Match](/docs/match) |
| `Notifications.schedule`, `toast` | The welcome | [Device APIs](/docs/device-apis#notifications) |
| `visit`, `willInstallESim`, `handedOff` | Tests | [Tests](/docs/tests#payments-esims-and-visits) |

## Things to try

1. **Keep cities too.** Change `visited.append(place.country)` to keep `"{place.city ?? ""}, {place.country}"`. The trips test fails, because the card now says "Lisbon, Portugal" and Porto is a second place.
2. **Fail the install.** Add `bank.willInstallESim(outcome: .failed)` before the tap in "travel data installs an eSIM". It fails, since the message now says the phone couldn't install it.

## Full source

::: details screens/travel.twl
<<< @/snippets/examples/full/bank/app/screens/travel.twl
:::
