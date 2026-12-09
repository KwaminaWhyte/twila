---
title: "Example: Dispatch, a delivery tracker"
description: A delivery tracker in six Twila files. An order list that works offline, the courier riding to the door on a map from a live feed, the time left, a notification when they're nearly there, the delivered state and a rating, with 21 tests and no server.
---

# Dispatch

A delivery tracker. **Your orders** lists what's on its way first, then earlier orders. Tap one and the courier rides to your door on a map, live from the server, with the time left. When they're under 300 m the app says so once, with a toast and a notification. Once the order is handed over it asks for a rating. Drag the card under the map up for the order's details.

**Level:** complete app. **Files:** [`examples/delivery/`](%GITHUB%/tree/main/examples/delivery)

There is no `extern` in it: the map, location, notifications, push, the live feed and calling the courier are all built in. The delivery service is made up. `mocks/delivery.json` answers every request and plays a ride, so it runs with no server.

## What you'll learn

- `api.events(path, receive:)` to follow a server-sent event stream, with `match` on each event's name.
- `Map(center:, pins:, pick:)` with a pin that moves inside `animate(.smooth)`.
- `Notifications.schedule` for "nearly there", once, and `on push` / `on open(link)` for the server's own pushes.
- `get(..., cache: 60)` so the list shows offline, and `post(..., queue: true)` so a rating made offline goes later.
- A card that follows the finger with `on drag` and snaps by distance or speed with `on dragEnd`.
- Tests that play the server with `receive(...)`, drag with `drag(..., by:)`, and check hand-offs with `handedOff()`.

## Run it

```sh
twila check examples/delivery
twila test examples/delivery
twila dev --web examples/delivery
```

```text
examples/delivery/app/app.twl
  model.twl
    ✓ the time left follows the distance (0 ms)
    ✓ a spot is a place on the map (0 ms)
  screens/orders.twl
    ✓ orders on their way come first, then earlier ones (0 ms)
    ✓ while orders load, grey lines stand in for them (0 ms)
    ✓ no connection says so and tries again (0 ms)
    ✓ orders seen before show offline too (0 ms)
    ✓ an order opens its map (0 ms)
  screens/track.twl
    ✓ the courier rides to the door, with the time left (3 ms)
    ✓ nearly there, the app says so once (2 ms)
    ✓ the order arrives, and the person rates the courier (49 ms)
    ✓ a rating made offline waits, and the order still says thanks (3 ms)
    ✓ the card drags up for the order, and a flick sends it back down (4 ms)
    ✓ an order being prepared shows the shop, then the courier (2 ms)
    ✓ calling or texting the courier hands off to the phone (5 ms)
    ✓ show me puts the person on the map (0 ms)
    ✓ without location, the map still follows the courier (1 ms)
    ✓ picking a pin stops following until asked (51 ms)
    ✓ offline, the map says the courier waits (24 ms)
    ✓ a tapped push about an order opens its map (3 ms)
    ✓ a push while the app is open shows a note (0 ms)
    ✓ a link opens its order (0 ms)
✓ 21 passed
```

In the preview, open **Mama's Kitchen**. The courier moves every three seconds; near the door the app says Kofi is nearly there, and a few seconds later the order is delivered.

## Walk through the code

### An order

<<< @/snippets/examples/delivery/order.twl

The fields follow the server's JSON. `courier` and `at` are optional: an order still being prepared has no courier yet. See [Types](/docs/types).

### The time left

<<< @/snippets/examples/delivery/eta.twl

A motorbike in city traffic covers about 250 m a minute, so the time left is the distance over that, rounded up. Under a minute it's "Arriving now".

### The order list

<<< @/snippets/examples/delivery/load.twl

`cache: 60` keeps the answer: an order list seen once shows at once next time, and offline too. A failed request or an answer in another shape shows **Try again**. Orders still on their way go first. The screen also shows grey stand-in rows while it loads, and an empty state. See [Cached answers](/docs/realtime#cached-answers).

### The live feed

<<< @/snippets/examples/delivery/live.twl

`api.events(...)` opens a server-sent event stream on the order's live address, and calls `heard` for each message. It connects again by itself after a drop, and when the phone is back online. See [Server-sent events](/docs/realtime#server-sent-events).

<<< @/snippets/examples/delivery/heard.twl

Each message has a name: `move`, `stage` or `delivered`. `m.json<Spot>()` decodes its body. A delivered order closes the stream and schedules a notification for when the app is behind.

### Nearly there

<<< @/snippets/examples/delivery/moved.twl

The courier's pin moves inside `animate(.smooth)`, so it glides to its new spot, and the map follows unless the person tapped a pin. Under 300 m, and only once, the app shows a toast and schedules a local notification. See [Notifications](/docs/device-apis#notifications).

The mock plays the ride: three moves three seconds apart, then `delivered`.

<<< @/snippets/examples/delivery/live-mock.json

### The map

<<< @/snippets/examples/delivery/map.twl

`Map(center: $center, pins:, pick:)` is the phone's own map. Picking a pin stops following the courier; **Follow Kofi** starts again. **Show me** asks for location and adds the person's own pin. **Call** and **Text** hand off to the phone. See [Where the phone is](/docs/location-media#where-the-phone-is) and [Hand off to the phone](/docs/permissions#hand-off-to-the-phone).

### The card under the map

<<< @/snippets/examples/delivery/card.twl

`on drag` moves the card with the finger through `offset:`. `on dragEnd` decides: a quick flick (`d.velocity.y` past 500 points a second) goes all the way, whichever way it was going, and a slow drag needs 60 points. Both inside `animate(.spring)`, so the card settles on the phone's own spring. The details come in with `transition: .slideUp`. See [Gestures](/docs/animation#gestures).

### Pushes and links

<<< @/snippets/examples/delivery/links.twl

A push from the server carries the link `dispatch://order/A-1042`; tapping it lands in `on open(link)`, which opens that order's map. See [Push](/docs/push) and [Links](/docs/links).

## The tests

<<< @/snippets/examples/delivery/test-ride.twl

The tests run on a virtual clock, so a ride that takes 14 seconds takes milliseconds. `handedOff()` shows the notification as `notified: Kofi is nearly there`.

<<< @/snippets/examples/delivery/test-card.twl

`drag(label, by:)` drags over a quarter of a second, so a 120-point drag is fast enough to be a flick.

<<< @/snippets/examples/delivery/test-receive.twl

`receive(text, from:, event:)` plays the server: here the shop hands the order to a courier, and the courier moves.

<<< @/snippets/examples/delivery/test-offline.twl

`launch(Orders(), offline: true)` starts the app with no connection, so its very first request fails, as in airplane mode. `goOffline()` and `goOnline()` turn the network off and on later. See [Tests](/docs/tests#offline).

## On a phone

```sh
twila test --ios examples/delivery
twila test --android examples/delivery
```

The same tests run on each phone with the real map and notifications. A real push needs your own APNs key and Firebase project; see [Push](/docs/push).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `api.events(receive:)` | The live feed | [Realtime](/docs/realtime#server-sent-events) |
| `Map(center:, pins:, pick:)` | The ride | [Built-in views](/docs/built-in-views) |
| `Location.current()`, permissions | Show me | [Location and media](/docs/location-media#where-the-phone-is) |
| `Notifications.schedule` | Nearly there, delivered | [Device APIs](/docs/device-apis#notifications) |
| `on push`, `on pushToken`, `on open(link)` | Pushes and links | [Push](/docs/push) |
| `get(cache:)`, `post(queue:)` | The list, the rating | [Realtime](/docs/realtime#writes-made-offline) |
| `on drag`, `on dragEnd`, `animate(.spring)` | The card | [Animation](/docs/animation#gestures) |
| `Phone.call`, `Phone.text` | Calling the courier | [Permissions](/docs/permissions#hand-off-to-the-phone) |
| `List(sections:)`, `refresh:` | The order list | [Lists](/docs/lists#sections) |
| `receive`, `drag`, `goOffline`, `handedOff` | Tests | [Tests](/docs/tests) |
| Mocks | `mocks/delivery.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |

## Things to try

1. **Warn sooner.** Change `nearMetres` to `1000.0` in `model.twl`. "Nearly there" now shows earlier in the ride, and every test still passes.
2. **A faster courier.** Change `metresPerMinute` to `400.0`. Six tests fail, each at a time left it no longer sees: the screen counts down faster.
3. **Lose the handover.** In `mocks/delivery.json`, delete the `delivered` message. The ride stops at "Arriving now", and only the rating test fails.

## Full source

::: details twila.toml
<<< @/snippets/examples/full/delivery/twila.toml
:::

::: details app/app.twl
<<< @/snippets/examples/full/delivery/app/app.twl
:::

::: details app/model.twl
<<< @/snippets/examples/full/delivery/app/model.twl
:::

::: details app/components.twl
<<< @/snippets/examples/full/delivery/app/components.twl
:::

::: details app/screens/orders.twl
<<< @/snippets/examples/full/delivery/app/screens/orders.twl
:::

::: details app/screens/track.twl
<<< @/snippets/examples/full/delivery/app/screens/track.twl
:::

::: details mocks/delivery.json
<<< @/snippets/examples/full/delivery/mocks/delivery.json
:::
