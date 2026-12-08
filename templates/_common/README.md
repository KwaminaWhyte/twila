# {{Name}}

{{about}}

## Run it

```sh
twila dev --web                  # in the browser; edits show on save
twila dev --ios --simulator      # on the iOS simulator
twila dev --android              # on an Android phone or emulator
```

Run these in this folder: they find the app in `app/`.

## Check and test

```sh
twila check     # errors and warnings, with fixes
twila test      # every `test` block, headless and fast
twila fmt       # one style, no options
twila test --ios --simulator   # the same tests on a phone (or --android)
```

## Build for the stores

```sh
twila build ios --store    # needs `team` under [ios] in twila.toml
twila build android
```

## How it's laid out

| Path | What goes there |
|---|---|
| `app/` | All the Twila code |
| `app/app.twl` | The app: its theme, state every screen shares (`app.x`), app events, `start` |
| `app/screens/` | One screen per file, with its tests at the bottom |
| `app/components/` | Views more than one screen uses |
| `app/model.twl` | The types (a `model/` folder once it grows) |
| `app/api.twl` | Calls to your server, when the app has one |
| `assets/` | The icon, pictures, fonts and sounds |
| `mocks/` | Canned server answers for `twila dev` and `twila test`: every `.json` file in it is read |
| `locales/` | Translations, one JSON file per language |
| `twila.toml` | Name, id, version, icon, signing team, permissions |

New folders only when you need them. `twila docs` says where the docs are.
