---
title: "Ridge Bank: branches"
description: A map of branches with pins, the nearest branch from the phone's location as the person walks, and a reminder when they walk up to a branch they picked, with the app open or closed.
---

# Branches

Profile's **Branches and agents** opens a map of Accra with a pin for each branch. Tap a pin for its address and hours. **Find the nearest branch** asks for the phone's location once, then keeps "nearest" up to date as the person walks. **Remind me near ...** watches that branch, and walking up to it later gives a notification, even with the app closed.

**Files:** [`screens/branches.twl`](%GITHUB%/blob/main/examples/bank/app/screens/branches.twl), `on region` in [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl), `sampleBranches` in [`sample.twl`](%GITHUB%/blob/main/examples/bank/app/sample.twl), `[permissions]` in [`twila.toml`](%GITHUB%/blob/main/examples/bank/twila.toml)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-branches.webp" alt="Branches and agents, Accra: a street map with pins at Osu, Airport City, Makola and East Legon, Nearest: Osu branch, 31 m away, and buttons to show it or be reminded near it." width="390" height="848" loading="lazy"><figcaption>The map on the iOS simulator, drawn by Apple Maps.</figcaption></figure>
</div>

## The branches

<<< @/snippets/examples/bank-branches/sample.twl

Made-up branches at real places. Each has a `Location` with a latitude and longitude.

## The screen's state

<<< @/snippets/examples/bank-branches/state.twl

- `center` is where the map looks; it's bound to the map, so panning changes it and code can move it.
- `here` is the phone's location, or `none` until the person shares it.
- `derived nearest` follows `here`. `derived reminding` lists the branches the phone is watching, by name.
- `on location(at)` runs whenever the phone reports a new location while this screen shows. It only listens: it never asks for permission by itself.

## The map

<<< @/snippets/examples/bank-branches/map.twl

`Map(center: $center, zoom: 12, pins: [...], pick: ...)` shows the phone's own map: Apple's maps with MapKit on iOS, MapLibre with OpenFreeMap's tiles on Android and in the preview. Each `Pin` has a title, a location and a subtitle. Tapping one runs `pick` with that pin, which shows its details and centres the map on it. See [Maps](/docs/views#maps).

## Find the nearest branch

<<< @/snippets/examples/bank-branches/nearest-view.twl

Three states, in order: a nearest branch is known; the app is looking; or neither, with a button to start. After a failed look, a short message says what to check.

<<< @/snippets/examples/bank-branches/find-nearest.twl

<<< @/snippets/examples/bank-branches/nearest-to.twl

`Location.current(precise: false)` asks for permission if needed, then gives the location or `none`. An approximate location is enough to pick a branch, so the app doesn't ask for more. `distance(to:)` gives metres, and the branches are sorted by it. See [Where the phone is](/docs/location-media#where-the-phone-is).

The camera and location messages the phone shows come from `twila.toml`:

<<< @/snippets/examples/bank-branches/permissions.toml

## Remind me near a branch

<<< @/snippets/examples/bank-branches/remind-near.twl

Watching a place while the app is closed needs "location all the time", so the app asks for `.locationAlways` here, right after the person taps the button and can see why. Then `Location.watch(Region(name, center:, radius: 150))` asks the phone to watch a 150 m circle around the branch, and the app asks to show notifications. **Stop reminders** calls `Location.stopWatching(name)`.

The phone tells the app when the person crosses into or out of a watched region, in `app.twl`:

<<< @/snippets/examples/bank-branches/on-region.twl

`crossing.id` is the region's name and `crossing.entered` says which way they crossed. The app schedules a local notification and shows a toast. It works with the app open, in the background or closed (ADR-037). See [Watching places](/docs/geofencing) for how watching works and how to try a crossing on the iOS simulator and the Android emulator.

## The tests

<<< @/snippets/examples/bank-branches/test-nearest.twl

`setLocation(...)` moves the test's phone. The first call to `Location.current` is the only "asked for location": after that, walking only fires `on location`. `setPermission(.location, to: .denied)` makes the person say no.

<<< @/snippets/examples/bank-branches/test-reminders.twl

Moving 206 m from the Osu branch to inside its 150 m circle is a crossing, so the reminder's toast shows. `handedOff()` lists each ask and each watch, in order.

```sh
twila test examples/bank/app/screens/branches.twl
```

```text
examples/bank/app/app.twl
  screens/branches.twl
    ✓ branches show on the map, and a pin shows its hours (0 ms)
    ✓ a screen reader hears each pin (0 ms)
    ✓ the nearest branch follows the person (0 ms)
    ✓ without location, the map still works (0 ms)
    ✓ near a branch the person picked, the app reminds them (0 ms)
    ✓ without location all the time, there are no reminders (0 ms)
✓ 6 passed
```

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Map`, `Pin`, `pick:` | The map | [Views and layout](/docs/views#maps) |
| `Location.current`, `on location`, `distance(to:)` | Nearest branch | [Location, photos, scanning and audio](/docs/location-media#where-the-phone-is) |
| `Permissions.ask(.locationAlways)` | Before watching | [Watching places](/docs/geofencing#location-all-the-time) |
| `Location.watch(Region(...))`, `on region` | Reminders | [Watching places](/docs/geofencing) |
| `Notifications.schedule`, `Notifications.ask` | The reminder | [Device APIs](/docs/device-apis) |
| `[permissions]` | Why the app asks | [Permissions and hand-offs](/docs/permissions#say-why-in-twila-toml) |
| `setLocation`, `setPermission`, `spoken` | Tests | [Tests](/docs/tests#location-pickers-and-the-scanner) |

## Things to try

1. **Say goodbye too.** In `app.twl`'s `on region`, add an `else` to the `if crossing.entered` that shows a toast when the person leaves.
2. **Add a branch** to `sampleBranches` with a real place's latitude and longitude. It shows on the map with no other change.
3. **Show the distance on every pin.** Use `distance(b)` in the pin's subtitle once `here` is known.

## Full source

::: details screens/branches.twl
<<< @/snippets/examples/full/bank/app/screens/branches.twl
:::
