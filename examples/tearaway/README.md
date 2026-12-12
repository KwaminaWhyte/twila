# Tearaway example

A tear-off calendar whose pages are yours to decorate: pull a page up and it comes off, stick stickers and tape on it, write on it, draw on it, and keep your plans under it. It was written to find what Twila couldn't do yet; what it needed is in ADR-057 and ADR-058.

| File | What it holds |
|---|---|
| `app/app.twl` | The app: theme, saved state, weather, the phone's calendar, each page's picture |
| `app/model.twl` | Decorated pages (`Page`) and plans (`Event`), both `stored entity`, and what's on a page |
| `app/dates.twl` | Days as numbers, months, sunrise and sunset worked out on the phone |
| `app/style.twl` | Paper, inks and lettering |
| `app/weather.twl` | The forecast and town search, from Open-Meteo (no key, no account) |
| `app/components/` | The page, drawn big, small or into a picture (`page`), and buttons and pickers (`controls`) |
| `app/screens/main.twl` | First run, then Month, Week and Day |
| `app/screens/decorate.twl` | The editor: stickers, tape, words and a pen, with undo and redo |
| `app/screens/makers.twl` | Stickers and tape cut from what the camera sees |
| `app/screens/customize.twl`, `plan.twl`, `settings.twl` | Paper and layout, one plan, the rest |
| `app/widgets.twl` | Today's page and the next plans on the home screen |
| `app/app.test.twl` | Tests that tear, decorate, plan and search |

## Run from the repository root

With a locally built `twila` on PATH:

```sh
twila check examples/tearaway
twila test examples/tearaway
twila dev --ios --simulator examples/tearaway
twila dev --android examples/tearaway
```

`mocks/towns.json` answers the tests' town searches. A running app asks Open-Meteo for real weather.

## What to look at

- **Tearing a page:** `TearPage` in `screens/main.twl`: `on drag`, `on dragEnd` with its velocity, and `animate`.
- **Moving a sticker:** `LayerTouch` in `screens/decorate.twl` hears a drag, a pinch and a turn at once (`on rotate`).
- **Drawing and tape:** `PenPad` keeps a finger's points in a `Path`; `TapePad` measures with `Point.distance` and `Point.angle`.
- **Making a sticker:** `screens/makers.twl`: `CameraView`, `Camera.capture`, `Picture.crop`, `Picture.cutout`.
- **A page as a picture:** `redraw` in `app.twl` draws it once with `Picture.of`, and the month, the week and the widgets show that.
- **Weeks and months:** one `List(rows, at: $first)` that opens at today.

## What to know

- The simulator and most emulators have no camera to cut a sticker from; use a photo instead. The Android emulator has a made-up one.
- Cutting out a subject finds people, animals and things anywhere on an iPhone. Android needs a plain background. "Photo" keeps the whole picture.
- The phone's calendar is only read, and only once it's switched on in Settings.

The pictures in `assets/` are drawn by `tools/art.py`. The fonts are under the SIL Open Font License: see [FONTS.txt](FONTS.txt).
