# Starter templates

`twila new NAME --template T` copies one of these. They're embedded in the `twila` binary
(`crates/twila-cli/build.rs`), so an installed `twila` needs no copy of this repository.
`twila new --list` lists them, from `TEMPLATES` in `crates/twila-cli/src/new.rs`.

| Template | What it is |
|---|---|
| `app` | A list with a detail screen: the smallest whole app (the default) |
| `tabs` | A tab bar with three tabs, a list that opens a detail screen, and settings |
| `game` | A canvas game with touch controls, a score, a best score and restart |
| `offline-first` | Saved on the phone first, queued while offline, synced when back online |
| `auth` | Sign up, sign in and sign out, with a session kept in the keychain |
| `chat` | Conversations and a live chat, with sending states and retry for failed sends |

## How a template is put together

- `_common/` goes into every project: `README.md`, `AGENTS.md`, `CLAUDE.md`, `.mcp.json`,
  `gitignore` (written as `.gitignore`) and `twila.toml`. A template's own file of the same
  name wins.
- A template's `ABOUT.md` fills `{{about}}` in the README (what it does, how to change it),
  and its `WHERE.md` fills `{{where}}` in AGENTS.md (where things are). Neither is written out.
- In every file, `{{Type}}` is the app's type name (`MarketList`), `{{Name}}` its display
  name (`Market List`) and `{{id}}` its id (`marketlist`).
- `snapshots/`, `.twila/` and `stored.lock` are never embedded.

## Rules

- Every template passes `twila check`, `twila fmt --check` and `twila test` as written out:
  `crates/twila-cli/tests/cli.rs` (`every_template_checks_formats_and_passes_its_tests`)
  runs them all.
- Each runs with no server: canned answers go in `mocks/`.
- Copy is plain and fits anywhere: no place, currency or names tied to one country.
- Add a template: make its folder, add it to `TEMPLATES`, and to the docs
  (`site/docs/docs/templates.md`).
