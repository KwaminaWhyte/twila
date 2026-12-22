# AGENTS.md: working on {{Name}}

{{Name}} is a Twila app: `.twl` files that compile to native iOS and Android views.

## Learn Twila first

Twila is new, so it isn't in your training data. Before writing any Twila:

- Read the whole reference: `twila docs --llm` prints it (the language, every view and its
  arguments, the standard library, the CLI and every error). It matches the installed `twila`.
- Or, with the Twila MCP server (`.mcp.json` here registers `twila mcp`), search it with the
  `docs_search` tool, and use `check`, `test`, `run`, `explain`, `fix` and the `drive_*` tools.
- Copy the patterns in this app before inventing new ones.

## Rules

- Always run `twila check --json` after edits; fix all errors before continuing.
  `twila fix` applies the safe fixes; `twila explain <code>` explains an error code.
- Run `twila test` before you finish. Add a `test "..." { }` block for each behaviour you add,
  in the file of the screen it tests.
- Run `twila fmt` before you finish. There are no options.
- Only use syntax from the Twila reference (`twila docs --llm`) and code that already checks.
  Don't invent views, arguments or keywords.
- The starter's screens are samples. Making something else? Delete the ones you don't keep first,
  then write yours, so nothing still uses a type you changed.
- Give the app and its screens different names: `app QuizApp { start Quiz() }`.

## Commands

```sh
twila check --json             # errors and warnings, with fixes
twila test                     # every test block, headless
twila run --headless           # print the first screen as a tree of views
twila drive launch             # start it headless, then use it like a person:
twila drive tap "Add"          #   tree, tap, type, wait, back, state
twila dev --web                # the browser preview; edits show on save
twila dev --ios --simulator    # or --android: on a phone, with hot reload
twila mcp                      # the same tools as an MCP server
```

## Where things are

{{where}}
- `twila.toml`: the app's name, id and version; later its icon, signing team, permissions,
  environments and packages.

## How Twila apps are laid out

Keep to this, so every Twila app reads the same:

- All Twila code is in `app/`, and `app/app.twl` is the entry. Every command run in this folder finds it.
- `app/screens/`: one `screen` per file, named for it (`app/screens/checkout.twl`), its tests at the bottom.
- `app/components/`: a `component` used by more than one screen. One used by one screen stays in its file.
- `app/model.twl` for types; split into `app/model/` when it passes a few hundred lines.
- `app/api.twl` for calls to the server; screens call its functions, not `http` directly.
- Beside `app/`, never in it: `twila.toml`, these docs, and the folders below.
- `assets/` for pictures, fonts and sounds (`icon = "assets/icon.png"` in twila.toml).
- `mocks/` for canned server answers, one `.json` file per area (`mocks/articles.json`).
- `locales/` for translations.

State the screens show lives on the screen (`state`) when only that screen needs it, and on the app when
several do. `stored state` keeps it on the phone between launches.
