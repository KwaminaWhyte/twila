# Dispatch: a delivery tracker

Your orders, the courier riding to your door on a map, the time left, a notification when they're nearly there, and the order once it's handed over. No `extern`: the map, location, push, the live feed and the phone hand-offs are all built in. It runs with no server: `mocks/delivery.json` answers every request and plays a courier's ride.

| File | What it holds |
|---|---|
| `app/app.twl` | The app: its theme, links (`dispatch://order/A-1042`) and pushes |
| `app/model.twl` | Orders and places, and how far and how long (`etaText`, `distanceText`) |
| `app/components.twl` | The order row, and the card under the map you drag up for the details |
| `app/screens/orders.twl` | The order list: on its way first, cached for offline, an error state with Try again |
| `app/screens/track.twl` | The live map: the courier's pin moves as the server says, the time left, call or text the courier, "Show me", the rating once it's delivered |
| `mocks/delivery.json` | The orders, and a ride as server-sent events: three moves, then `delivered` |

## Run it

From the repository root, with a locally built `twila` on PATH:

```sh
twila check examples/delivery
twila test examples/delivery
twila dev --web examples/delivery
```

Open "Mama's Kitchen". The courier moves every three seconds; at 300 m the app says Kofi is nearly there (a toast, and `Notifications.schedule` for when the app is behind), and a few seconds later the order is delivered and asks for a rating.

## How it works

- **The live feed.** `api.events("/orders/{id}/live", receive:)` is a server-sent event stream. Each `move` puts the courier's pin somewhere new inside `animate(.smooth)`, and the map follows until the person taps a pin ("Follow Kofi" brings it back). The stream reconnects by itself, and when the phone is back online.
- **Time left.** `metres / 250` minutes, rounded up: about 15 km/h, a motorbike in city traffic. "Arriving now" under a minute.
- **Nearly there.** Once, under 300 m: a toast while the app shows, and a local notification. The server can push the same (`on push`); a tapped push opens `dispatch://order/A-1042` through `on open(link)`.
- **Offline.** The order list is `get(..., cache: 60)`: seen once, it shows offline too. The map says the courier's spot waits. A rating made offline is `post(..., queue: true)` and goes when the phone is back.
- **The bottom card.** `on drag` moves it with the finger, `on dragEnd` snaps it open or closed by how far it went or how fast it was moving (`d.velocity.y`), inside `animate(.spring)`.

## Tests

`app/screens/orders.twl` and `app/screens/track.twl` hold 19 UI tests: the ride and its time left, the nearly-there notification (`handedOff()` has `notified: Kofi is nearly there`), delivery and the rating, offline and error states, the dragged card, a preparing order that turns into a ride (`receive(...)` plays the server), calls and texts, the person's own spot (`setLocation`, a denied permission), a tapped push and a link. Run them on a phone with `twila test --ios examples/delivery` or `--android`.
