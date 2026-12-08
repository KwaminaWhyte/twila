---
title: "Push and background refresh"
description: "Push notifications with on pushToken and on push, a tap that opens a screen through on open, and on backgroundRefresh."
lastUpdated: 1796688000000
prev: {"text":"Watching places","link":"/docs/geofencing"}
next: {"text":"Widgets and Live Activities","link":"/docs/widgets"}
---

# Push and background refresh

Push notifications and background refresh are three handlers on the `app`, beside `on open` and `on crash`, and two twila.toml sections (ADR-034). There's no new syntax and no native code of your own.

| Handler | Runs |
| --- | --- |
| `on pushToken(token)` | At launch, and again whenever the phone's push token changes. `token` is a `String` |
| `on push(message)` | When a message comes while the app is open. `message` is a `PushMessage` |
| `on open(link)` | When the person taps a message whose data has a `link`, the app closed or not |
| `on backgroundRefresh` | When the phone gives the app a moment in the background |

Screens don't declare these; `on push` on a `screen` is E0107. Tests stand in for the phone, so every handler runs headless.

## A whole example

A courier app sends its token to its server, shows news that comes while it's open, opens a parcel from a tapped message, and fetches the parcels in the background so they show offline:

<<< @/snippets/standalone/courier/courier.twl

Its twila.toml:

<<< @/snippets/standalone/courier/twila.toml

The tests answer requests from `courier.mocks.json` beside it:

<<< @/snippets/standalone/courier/courier.mocks.json

## The push token

`on pushToken(token)` gets the phone's push token: from APNs on an iPhone, from Firebase Cloud Messaging (FCM) on Android. Send it to your server, which sends messages to it. The handler runs at launch and again whenever the token changes, so FCM's token refreshes reach the server from the same place.

The app asks the phone for a token at launch, by itself, when it has `on pushToken`. A token doesn't need the person's permission. Showing a notification does: ask with `Notifications.ask()` or `Permissions.ask(.notifications)`, at a moment the person can see why. See [Permissions and hand-offs](/docs/permissions).

Ridge Bank sends its token, with the phone's OS, to the bank's server:

<<< @/snippets/bank-push-token.twl

## A message while the app is open

`on push(message)` runs for a message that comes while the app is open. `message` is a `PushMessage`:

| Field | Is |
| --- | --- |
| `title` | The message's title |
| `body` | Its text |
| `data` | `Map<String, String>`: what the server put in the message's data, such as `message.data["amount"]` |
| `link` | `data["link"]` as a [`Link`](/docs/links), or `none` |

A message with a title shows as a banner even while the app is open, as it does when the app is closed, and `on push` runs as well. A message with no title shows nothing. On Android it still reaches `on push`; iOS needs a title, since silent pushes aren't handled yet. So the server that sends the message decides whether a banner shows.

Ridge Bank's payment alerts carry the amount in their data, so the balance goes up at once:

<<< @/snippets/bank-on-push.twl

## A tap opens a link

When the person taps a notification, its `data["link"]` opens through the app's [`on open(link)`](/docs/links), whether the app was open or closed. A push that opens a screen needs no second routing table. A message without a link just brings the app forward.

Ridge Bank's alert links to its receipt, `ridge://receipt/TX-900002`. Before sign-in, the link waits:

<<< @/snippets/bank-open-receipt.twl

Then `follow` routes it. A receipt the app hasn't seen, because it was closed when the money came, is fetched from the bank's server:

<<< @/snippets/bank-follow-receipt.twl

## Background refresh

`on backgroundRefresh` runs when the phone gives the app a moment after it has left the screen. Use it to fetch what the next launch should show at once: the day's rates, new messages, a feed. Answers cached with `cache:` are there offline too; see [Realtime and offline](/docs/realtime).

The phone decides when a refresh runs, not the app. It isn't a timer, so don't rely on one coming. `[background] refresh` sets the least number of minutes between two; Android won't go below 15.

When the app isn't running, the phone starts the program with no screen: the `app` only, its stored state and records, `http` and the cache, queued writes sent, nothing drawn and no `on appear`. A link that comes then waits until the app shows. If the person opens the app meanwhile, it starts afresh and the refresh ends.

A refresh can also draw the app's [widgets](/docs/widgets#with-the-app-closed) again with `Widgets.update`, so the home screen shows fresh data.

Ridge Bank fetches the day's exchange rates:

<<< @/snippets/bank-background-refresh.twl

## twila.toml

<<< @/snippets/bank-push.toml

| Section | Key | Sets |
| --- | --- | --- |
| `[push]` | `android` | The app's `google-services.json` from the Firebase console, relative to twila.toml. iOS needs nothing here |
| `[background]` | `refresh` | The least minutes between refreshes, 15 or more. 30 unless you say |

Ridge Bank's `[push]` is commented out until the bank adds its own Firebase file. Any other key in either section is an error that names the line.

What the release builds add:

| Build | For push | For background refresh |
| --- | --- | --- |
| `twila build ios` | The `aps-environment` entitlement (production for the App Store) | A `BGAppRefreshTask` with the id `<bundle id>.refresh`, the `fetch` background mode and the minutes |
| `twila build android` | Firebase Messaging, the google-services Gradle plugin and Twila's push service, for an app with `on push` or `on pushToken` | A JobScheduler job that needs a network, and `RECEIVE_BOOT_COMPLETED` so it survives a restart |

An Android app that takes push without `[push] android`, or whose file isn't there, still builds, with a warning: it gets no push token.

## Test it

| Call | Does |
| --- | --- |
| `launch(...)` | The app gets the token `"twila-test-push-token"`, so `on pushToken` runs |
| `app.push(title, body:, data:)` | A message comes while the app is open: `on push(message)` runs |
| `app.push(title, body:, data:, tap: true)` | The person taps the message: its `data["link"]` opens through `on open(link)` |
| `app.backgroundRefresh()` | `on backgroundRefresh` runs to the end, on the test's clock (30 seconds at most) |

Name the driver after your app, as `app` is a keyword. Ridge Bank's alert, tapped while the app was closed, then one that comes while it's open:

<<< @/snippets/bank-push-test.twl

A refresh before going offline leaves the rates ready:

<<< @/snippets/bank-refresh-test.twl

## Drive it

```sh
twila drive push open '{"title": "On its way", "body": "Your parcel left Kumasi"}'
twila drive push tap '{"title": "Delivered", "data": {"link": "courier://parcel/P-31"}}'
twila drive backgroundRefresh
```

`push open` delivers a message to the open app; `push tap` taps it. Data values that aren't text, such as `2`, become text. With `twila dev --android` or `--ios` running, these go to the app on the phone. See [Driving an app](/docs/drive).

## What tests don't prove

A test shows the app's handlers do the right thing, not that a message reaches the phone. Real delivery needs real credentials:

- **iOS:** an APNs key or certificate on your server, and a paid Apple team. Personal teams can't use push, so the iOS dev host gets no token.
- **Android:** a Firebase project and its `google-services.json`. The dev hosts carry no FCM, so try push in a release build.

Check a real message, a tap with the app closed, and a refresh on both phones before you ship. Silent pushes, notification actions, images in notifications and long background tasks are not built yet.

**Next:** sell a subscription, pick a contact and add to the calendar in [In-app purchases, contacts and calendar](/docs/purchases).
