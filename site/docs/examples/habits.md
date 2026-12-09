---
title: "Example: Habits"
description: A daily habit tracker. Dates and durations, streaks worked out from the days you ticked, a progress ring, a week bar chart, an evening reminder, haptics and a theme colour, all kept on the phone.
---

# Habits

A daily habit tracker. Add a habit, like "Read 10 pages", and tap it when you've done it today. A ring shows how many are done today, each habit shows its streak of days in a row, and a bar chart shows the last seven days. A switch turns on a reminder notification every evening. Everything is kept on the phone: no server.

**Level:** next. **File:** [`examples/habits.twl`](%GITHUB%/blob/main/examples/habits.twl)

## What you'll learn

- `Date.now()`, a date's `year`, `month`, `day`, `weekday` and `hour`, and `time.hours` to step back by days.
- Working out a streak from a `Set` of day keys.
- `Progress(style: .ring)` and a bar `Chart`.
- `on change` to schedule or cancel a week of reminders when a `Toggle` flips, with `Notifications.ask`, `schedule` and `cancel`.
- `on resume`, and a loop in `on appear`, to notice a new day and schedule the week again from today.
- A `theme` colour with a light and a dark value.
- A component that edits one item of a stored list through `bind`.
- Tests that move the clock on a whole day.

## Run it

From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila dev --web examples/habits.twl
twila test examples/habits.twl
```

```text
examples/habits.twl
  ✓ a habit ticked today fills the ring (0 ms)
  ✓ tapping again unticks it (0 ms)
  ✓ the streak grows day by day, and a new day starts at zero done (0 ms)
  ✓ the evening reminder asks first, and can be turned off (0 ms)
  ✓ nothing yet says how to start (0 ms)
✓ 5 passed
```

Haptics and the reminder do nothing you can feel or see in the browser; run it on a phone for those ([Dev mode](/docs/dev-mode)).

## Walk through the code

### Habits, days and streaks

<<< @/snippets/examples/habits/days.twl

- `use time` brings in durations and `time.sleep`.
- A `Habit` keeps the days it was done as a `Set<String>` of day keys. A set holds each day at most once, and checking for one is quick. See [Set](/docs/standard-library#set).
- `dayKey` turns a `Date` into one key per calendar day, from its `year`, `month` and `day` in the phone's time zone, such as `"2026-12-9"`.
- `daysBefore` steps back `n` days by taking away `24 * n` hours. See [Date arithmetic](/docs/time-money#date-arithmetic).
- `streak` counts the days in a row that are in the set. If today is done, it counts from today; if not, it counts from yesterday, so a streak isn't broken until the day is over.

### The theme and the app

<<< @/snippets/examples/habits/app.twl

`theme` adds a colour named `ticked`: a light green in light mode and a dark green in dark mode, written `light / dark`. Rows use it as `.ticked` once they're done. See [Theming](/docs/theming#token-kinds).

The app keeps three things on the phone: the habits, whether the reminder is on, and the ids of the reminders waiting on the phone, a week ahead, so they can be cancelled later.

### Today's numbers

<<< @/snippets/examples/habits/state.twl

`today` is state, set to `Date.now()`, so everything that reads it is worked out again when it changes.

- `doneToday` counts the habits whose days include today, and `share` turns that into a number from 0 to 1 for the ring.
- `week` has seven numbers, oldest first: how many habits were done on each of the last seven days.
- `weekLabels` gives each of those days a letter. `weekday` is 1 for Monday to 7 for Sunday, so `weekday - 1` indexes `weekdayLetters`. See [Dates](/docs/time-money#dates).

### The view

<<< @/snippets/examples/habits/view.twl

- The subtitle is today's date written out with `format(style: .long)`.
- With no habits yet, one line says how to start. Otherwise a `Progress` ring shows "2 of 3" in the middle, beside how many are left, then a row per habit, then the week as a bar `Chart`. `says:` is what a screen reader hears for the chart. See [Charts](/docs/charts#rings).
- `HabitRow(habit: $app.habits[i], ...)` hands each row a binding to its own habit in the stored list. See [Edit an item in a list](/docs/bindings#edit-an-item-in-a-list).
- The field adds a habit with the **Add** button or the return key (`submit:`). **Add** is off while the field is blank.
- The `Toggle` binds straight to `app.reminding`.

### A new day, and the reminders

<<< @/snippets/examples/habits/events.twl

- The day can change while the app is open, at midnight. `on appear` schedules the reminders, if they're on, then starts a loop that sets `today` again every minute; the loop stops when the screen goes. See [Durations and waiting](/docs/time-money#durations-and-waiting).
- The day can also change while the app is away. `on resume` runs when it comes back to the front: it sets `today` at once, and schedules the week of reminders again from today. See [Check again when the person comes back](/docs/permissions#check-again-when-the-person-comes-back).
- `on change(app.reminding)` runs after the switch flips, and calls `remind` with its new value. See [React to a change](/docs/state#react-to-a-change).

### Adding a habit and the reminder

<<< @/snippets/examples/habits/actions.twl

- `add()` trims the name, ignores a blank one, and appends the habit inside `animate(.smooth)`, so the new row slides in. See [Animation](/docs/animation).
- `remind` first cancels every reminder it scheduled before, and empties `app.reminders`. Turned off, that's all.
- Turned on, it asks to show notifications. If the person says no, it turns the switch back off and a toast says where to turn them on.
- Otherwise it schedules seven notifications, one for each of the next seven evenings, and keeps their ids in `app.reminders`. The first is some whole hours from now, so it lands in the 8 o'clock hour, today or tomorrow; each of the others is 24 hours after the one before. The phone keeps them even with the app closed.
- A notification fires once, so a week is scheduled ahead, and opening the app starts the week again from today. See [Notifications](/docs/device-apis#notifications).

### A habit's row

<<< @/snippets/examples/habits/row.twl

`HabitRow` takes `bind habit`, so ticking a row changes the habit in `app.habits`, and the change is saved.

- `done` and `days` are `derived` from the habit and today.
- `on tap` adds or removes today's key inside `animate(.bouncy)`, and plays a success haptic when it ticks. See [Haptics](/docs/device-apis#haptics).
- A done row gets the `ticked` background, a filled tick and a line through its name. The caption shows the streak: "1 day", "5 days", or nothing.

### The tests

<<< @/snippets/examples/habits/test.twl

- The first two add a habit, with the **Add** button and with the return key, then tick and untick it, watching the ring's label.
- The third ticks a habit, then `wait(24 * 3600)` moves the app's clock on a whole day at once. The ring is back to "0 of 1", the streak still says "1 day" because yesterday counts until today is done, and ticking it again makes "2 days". See [Time, sockets and events](/docs/tests#time-sockets-and-events).
- The fourth turns the reminder on and checks `handedOff()` says the app asked for notifications and scheduled seven reminders, then turns it off. See [Permissions and hand-offs](/docs/tests#permissions-and-hand-offs).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `Date`, `format`, `weekday` | Day keys, the subtitle, the chart's letters | [Dates](/docs/time-money#dates) |
| `use time`, `time.hours`, `time.sleep` | Stepping back days, the minute loop | [Durations and waiting](/docs/time-money#durations-and-waiting) |
| `Set` | The days a habit was done | [Set](/docs/standard-library#set) |
| `Progress(style: .ring)`, `Chart(style: .bar)` | Today's ring, the week | [Charts](/docs/charts) |
| `Notifications.ask`, `schedule`, `cancel` | A week of evening reminders | [Notifications](/docs/device-apis#notifications) |
| `on change`, `on resume`, `on appear` | The switch, a new day, rescheduling the week | [State and stored state](/docs/state#react-to-a-change) |
| `theme` colour, light and dark | `ticked` | [Theming](/docs/theming#token-kinds) |
| `bind` parameter | `HabitRow` | [Bindings](/docs/bindings#edit-an-item-in-a-list) |
| `animate`, `Haptics.notify` | Adding and ticking | [Animation](/docs/animation), [Haptics](/docs/device-apis#haptics) |
| `stored state` | Habits and the reminders | [State and stored state](/docs/state) |
| `wait`, `submit`, `handedOff()` | Tests | [Tests](/docs/tests#what-a-test-can-do) |

## Things to try

1. **Make a missed today break the streak.** In `streak`, start `step` at `0` always. The third test now fails: after a day goes by, the row no longer says "1 day" before today is ticked.
2. **Move the reminder.** Change the `20` in `remind` to `8` for a morning reminder, and the Toggle's label to match.
3. **Remind for longer.** Change `0..<7` in `remind` to `0..<14` for two weeks ahead. The reminder test now fails: it expects 7.
4. **See the dark colour.** In the web preview, the **Dark** button above the phone frame flips the theme; a ticked row uses the dark half of `ticked`. See [Light and dark](/docs/theming#light-and-dark).

## Full source

<<< @/snippets/examples/full/habits.twl
