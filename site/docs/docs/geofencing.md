---
title: "Watching places"
description: "Geofencing with Location.watch, Region and on region, the cities and countries a trip reaches with Location.watchVisits and on visit, location all the time, location with the app behind, and how to test both."
lastUpdated: 1796688000000
prev: {"text":"Location, photos, scanning and audio","link":"/docs/location-media"}
next: {"text":"Push and background refresh","link":"/docs/push"}
---

# Watching places

An app can ask the phone to watch a place, such as a circle around a bank branch. When the person walks in or out, the app's `on region` runs, with the app open, behind or closed. This is geofencing. It's a call, a handler and a reason in twila.toml, with no native code of your own (ADR-037).

| Call | Does |
| --- | --- |
| `Location.watch(Region("osu", center: osu, radius: 150))` | The phone watches a circle 150 m around `osu` |
| `Location.stopWatching("osu")` | It stops watching that region |
| `Location.watching()` | The regions watched now, oldest first |
| `on region(crossing)` | Runs on the `app` each time the phone goes in or out of one |
| `Location.watchStops()` | The phone notices when it stays somewhere; see [Notice a stop](#notice-a-stop) |
| `Location.watchVisits()` | The phone notes each city and country it arrives in; see [Follow trips](#follow-trips-visits) |
| `on visit(place)` | Runs on the `app` each time it arrives somewhere new |
| `Permissions.ask(.locationAlways)` | Asks for location all the time, which both need |

For where the phone is right now, and `on location` while a screen shows, see [Where the phone is](/docs/location-media#where-the-phone-is).

## Watch a place

A `Region` is a circle: an id, a centre and a radius in metres (150 unless you say). `Location.watch` hands it to the phone:

<<< @/snippets/location-watch/watch-api.twl

<<< @/snippets/location-watch/region-api.twl

A few things to know:

- **The phone keeps watching** after the app closes and after a restart, until `stopWatching`. Twila keeps the list in storage and gives it to the phone at each launch.
- **The id is the region's name.** Watching another region with the same id moves it. Use something the person would recognise, such as the branch's name: `on region` gets it back as `crossing.id`.
- **Already inside counts as going in.** Watching a branch the person is standing in runs `on region` at once, so "remind me near the branch" works when they're there already.
- **20 at most.** iOS watches 20 regions per app, so Twila keeps that limit on Android too. A 21st `watch` is an error that says so.
- **100 m or more.** Below that, the phone may notice late or not at all. Neither phone promises a crossing on time: iOS can take minutes.

## Hear a crossing

`on region(crossing)` goes on the `app`, beside `on push` and `on backgroundRefresh`. No screen may be showing when it runs: if the app was closed, the phone starts it with no screen, runs the handler, and puts it back to sleep. A `RegionCrossing` has `id`, `entered` (`true` going in, `false` coming out) and the `region` itself.

The handler should be short. Schedule a notification, save something, send something. It gets 25 seconds at most when the app was closed.

## Location all the time

Watching needs `.locationAlways`: location with the app behind or closed, not only while it's in use. Give the reason in twila.toml, beside `location`:

<<< @/snippets/examples/bank-branches/permissions.toml

`Permissions.ask(.locationAlways)` asks for `.location` first, then for "always":

- **iOS** shows its own prompt. iOS asks only once, and if the person keeps "while using the app", it says nothing. Twila notes that it asked and reads the answer when the person comes back.
- **Android 11 and later** has no "always" prompt: the app's location page in Settings opens, and the person picks "Allow all the time".

Ask from a button, right when the person can see why. Without it the phone watches nothing; once it's allowed later (from Settings), the watched regions start working.

## Ridge Bank's branch reminder

On Ridge Bank's [Branches screen](/examples/ridge-bank/branches), once the nearest branch is known, **Remind me near Osu branch** watches 150 m around it:

<<< @/snippets/examples/bank-branches/remind-near.twl

The screen reads `Location.watching()` to show the right button. Since the list lives on the phone, the button is right after a restart too:

<<< @/snippets/location-watch/reminding.twl

<<< @/snippets/location-watch/stop-button.twl

The app's `on region` turns a crossing into a notification and a toast:

<<< @/snippets/examples/bank-branches/on-region.twl

The notification is what the person sees with the app closed. The toast is for when it's open.

## Follow trips: visits

For a travel journal, or a welcome when someone lands abroad, the phone can note the city and country it arrives in, with the app open, behind or closed (ADR-044). This is the same machinery as regions, so it also needs `.locationAlways`.

<<< @/snippets/visits-api.twl

Each new place runs the app's `on visit(place)`. A place the same as the last one doesn't run it again, so the handler hears arrivals, not every fix. The place is a `Visit`:

<<< @/snippets/visit-type.twl

Ridge Bank keeps the countries in `stored state` and welcomes the person abroad:

<<< @/snippets/examples/bank-travel/on-visit.twl

Its Travel screen asks for location all the time from a button, then starts watching:

<<< @/snippets/examples/bank-travel/follow.twl

A few things to know:

- **It's rough and late.** The phone notices a move of a kilometre or so, a few times an hour at most. It's for a journal or a welcome message, not directions.
- **The place is named on the phone,** by Apple's and Android's geocoders, so nothing goes to a server of yours. Naming needs a connection; a fix the phone can't name is dropped.
- **It keeps on** after the app closes and after a restart, until `stopWatchingVisits()`.
- **Keep what you need.** The phone keeps no history of visits for you. Store the city or country in `stored state`, and leave out `location` if you don't need it.

On iOS it uses significant location changes, which wake a closed app as region crossings do. On Android it asks for a rough fix every 15 minutes and 1 km, with no Play services, and starts again after the phone restarts.

## Notice a stop

To ask about a purchase after a stop at a shop, or to log time at a customer's, the phone can notice when it stays somewhere and when it leaves (ADR-059). It needs `.locationAlways`, as regions and visits do.

`Location.watchStops()` turns it on, from a button that says why; `Location.stopWatchingStops()` turns it off, and `Location.watchingStops()` says which it is. About 5 minutes counts as a stop; `after:` says otherwise. Each stop runs the app's `on stop(stop)` twice, when the phone has stopped and when it leaves:

```twl
use time

app Wallet {
  state waiting: Map<String, String> = [:]

  on stop(stop) {
    if stop.left == none {
      let place = await Location.name(of: stop.location)
      waiting[stop.id] = Notifications.schedule(
        title: "Did you buy something at {place?.name ?? "this stop"}?",
        body: "Note it in two taps.",
        after: time.seconds(1.0)
      )
    }
  }

  view { Text("Wallet") }
}
```

| `Stop` | Is |
| --- | --- |
| `id` | The same when it stops and when it leaves |
| `location` | Where, within a hundred metres or so |
| `arrived`, `left` | When; `left` is `none` while it's still there |
| `stayed` | How long so far, or in all once it has left |

A few things to know:

- **iPhones decide for themselves** how long counts as a stop, often more than 5 minutes. `after:` is Android's to keep to.
- **It can be late, or miss a short stop.** Android gives an app that's behind only a few places an hour, to save the battery.
- **Nothing leaves the phone.** The app gets each stop once; store what you need, and let the person delete it.

On iOS it's the system's own visits, which cost almost no battery. On Android the phone asks for a rough fix every 2 minutes, with no Play services, and starts again after a restart.

## Location with the app behind

`on location(at)` hears the phone only while the screen or app that has it shows. To keep hearing it with the app behind, as a run tracker or a delivery app would, add one line to twila.toml:

```toml
[background]
location = true
```

iOS gets the `location` background mode and shows its blue indicator while the app uses location from behind. Android gets a location foreground service, with its own notification, started when the app goes behind and stopped when it comes back. Both store reviews ask why an app needs this, so add it only when the app really does. Watching regions doesn't need it.

## Test it

Tests stand in for the phone. Move it with `setLocation`: crossing a watched region's edge runs `on region`, once `.locationAlways` is allowed. A test reads as the person walking:

<<< @/snippets/examples/bank-branches/test-reminders.twl

| In a test | Does |
| --- | --- |
| `setLocation(Location(latitude:, longitude:))` | Puts the phone there. Into or out of a watched region runs `on region` |
| `setPermission(.locationAlways, to: .denied)` | The person says no to "always" |
| `handedOff()` | Has `asked for locationAlways`, `watching Osu branch` and `stopped watching Osu branch` |
| `visit(city: "Lisbon", country: "Portugal", countryCode: "PT")` | The phone arrives there: `on visit` runs, once the app watches visits and `.locationAlways` is allowed. `handedOff()` has `watching visits` |
| `stopHere(minutes: 10)`, `leaveHere()` | The phone has been where `setLocation` put it for that long, then goes: `on stop` runs each time, once the app watches stops. `handedOff()` has `watching stops` |

<<< @/snippets/visit-test-api.twl

Ridge Bank's trip test arrives in Lisbon, then Porto, and shares the trips card:

<<< @/snippets/examples/bank-travel/test-trips.twl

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

## Drive it

With `twila drive`, `location` moves the phone the same way, and `region enter|leave <id>` says the phone crossed a watched region, as it does when the app is closed. From `examples/bank`:

```sh
twila drive launch
twila drive type PIN 1234
twila drive tap "Sign in"
twila drive tap Profile
twila drive tap "Branches and agents"
twila drive location 5.5571 -0.1835
twila drive tap "Find the nearest branch"
twila drive tap "Remind me near Osu branch"
twila drive location 5.5562 -0.1822
twila drive wait "You're near Osu branch"
twila drive handedOff
twila drive region leave "Osu branch"
```

The last two print:

```text
asked for location
asked for locationAlways
watching Osu branch
asked for notifications
leave Osu branch
```

A region the app doesn't watch is an error:

```text
error: the app watches no region `Nowhere`: it watches Osu branch
```

`twila drive visit Lisbon Portugal PT` says the phone arrived there, and answers `at Lisbon, Portugal`. In a headless session, allow location all the time first with `twila drive permission locationAlways granted`, or the visit isn't heard.

See [Driving an app](/docs/drive).

## On a phone

On a simulator or emulator, move the phone across the edge yourself. Start Ridge Bank with `twila dev`, tap **Find the nearest branch**, then **Remind me near Osu branch**, and allow location all the time. The phone starts 206 m from the Osu branch; the second point is 31 m from it, inside the 150 m circle.

**iOS simulator.** Run `twila dev --ios --simulator examples/bank` in one terminal, and in another:

```sh
xcrun simctl location booted set 5.5571,-0.1835
xcrun simctl location booted set 5.5562,-0.1822
```

The simulator reports the crossing and the "You're near Osu branch" toast shows. To skip the prompt in dev, `xcrun simctl privacy booted grant location-always dev.twila.devhost` allows it ahead of time for the dev app.

**Android emulator.** Add test location providers, then set them all to the same point (Android's proximity alerts follow its providers). Run `twila dev --android examples/bank` in one terminal, and in another (latitude comes first here):

```sh
adb shell appops set com.android.shell android:mock_location allow
for p in gps fused network; do
  adb shell cmd location providers add-test-provider $p
  adb shell cmd location providers set-test-provider-enabled $p true
done
for p in gps fused network; do
  adb shell cmd location providers set-test-provider-location $p --location 5.5571,-0.1835 --accuracy 5
done
for p in gps fused network; do
  adb shell cmd location providers set-test-provider-location $p --location 5.5562,-0.1822 --accuracy 5
done
```

The "You're near Osu branch" notification appears. If it doesn't after a few seconds, set the point again. To skip the prompts in dev, grant the dev app the permissions ahead of time:

```sh
adb shell pm grant dev.twila.devhost android.permission.ACCESS_FINE_LOCATION
adb shell pm grant dev.twila.devhost android.permission.ACCESS_COARSE_LOCATION
adb shell pm grant dev.twila.devhost android.permission.ACCESS_BACKGROUND_LOCATION
adb shell pm grant dev.twila.devhost android.permission.POST_NOTIFICATIONS
```

In dev, a crossing reaches the app only while it runs (behind is fine). A built app is woken by the phone when it's closed too. The web preview plays regions with the browser's location.

## What tests don't prove

A test shows the app watched a region and handled a crossing, not that the phone noticed in time. Walk (or drive) a real phone across a real edge on both platforms before you ship, and try it with the app closed and after a restart.

**Next:** hear from your server with [Push and background refresh](/docs/push).
