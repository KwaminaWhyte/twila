//! `twila new <name>`: a new app in its own folder, laid out the way every
//! Twila app is (its code in `app/`, everything else beside it): two screens, a shared component, the app's state, tests, a
//! `README.md` for people, an `AGENTS.md` that tells AI agents where the
//! language reference is and how to work (docs/05 §6), a `CLAUDE.md` that
//! points to it, and a `.mcp.json` that gives agents Twila's tools.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub fn run(args: &[&str]) -> ExitCode {
    let name = match args {
        [name] if !name.starts_with('-') => *name,
        _ => {
            eprintln!("error: `twila new` needs the app's name");
            eprintln!();
            eprintln!("help: for example");
            eprintln!("  │ twila new market-list");
            return ExitCode::FAILURE;
        }
    };
    match create(Path::new(name)) {
        Ok(files) => {
            println!("Created {name}/ with {} files.", files.len());
            println!();
            println!("  cd {name}");
            println!("  twila check       # no errors");
            println!("  twila test        # its tests pass");
            println!("  twila dev --web   # see it in the browser");
            println!();
            println!("README.md says how it's laid out; AGENTS.md is for AI agents.");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `market-list` → `MarketList`, the app's type name.
fn type_name(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            cs.next()
                .map(|c| c.to_uppercase().chain(cs).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// `market-list` → `Market List`, what the phone shows under the icon.
fn display_name(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            cs.next()
                .map(|c| c.to_uppercase().chain(cs).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Write the new app into `dir`, which mustn't exist yet (or be empty).
/// Gives the files written.
pub fn create(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let folder = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let ty = type_name(&folder);
    if ty.is_empty() || !ty.starts_with(|c: char| c.is_alphabetic()) {
        return Err(format!(
            "`{folder}` can't name an app: start it with a letter, like `market-list`"
        ));
    }
    if dir.exists()
        && std::fs::read_dir(dir)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        return Err(format!(
            "`{}` already exists and isn't empty",
            dir.display()
        ));
    }
    let shown = display_name(&folder);
    let id: String = folder
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let fill = |t: &str| {
        t.replace("{{Type}}", &ty)
            .replace("{{Name}}", &shown)
            .replace("{{id}}", &id)
    };
    let files: [(&str, &str); 11] = [
        ("README.md", README),
        ("AGENTS.md", AGENTS),
        ("CLAUDE.md", CLAUDE),
        (".mcp.json", MCP),
        (".gitignore", IGNORE),
        ("twila.toml", TWILA_TOML),
        ("app/app.twl", APP),
        ("app/model.twl", MODEL),
        ("app/screens/home.twl", HOME),
        ("app/screens/detail.twl", DETAIL),
        ("app/components/item-row.twl", ITEM_ROW),
    ];
    let mut out = Vec::new();
    for (path, text) in files {
        let p = dir.join(path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("can't make `{}`: {e}", parent.display()))?;
        }
        std::fs::write(&p, fill(text))
            .map_err(|e| format!("can't write `{}`: {e}", p.display()))?;
        out.push(p);
    }
    Ok(out)
}

const TWILA_TOML: &str = r#"[app]
name = "{{Name}}"
id = "com.example.{{id}}"
version = "0.1.0"
# icon = "assets/icon.png"    # square PNG, 1024 x 1024

# [ios]
# team = "ABCDE12345"         # your Apple Developer team, for iPhone builds
"#;

const IGNORE: &str = ".twila/\ntarget/\n.env\n.env.*\n";

const MCP: &str = r#"{
  "mcpServers": {
    "twila": { "command": "twila", "args": ["mcp"] }
  }
}
"#;

const APP: &str = r#"// The app: the state every screen shares, and the first screen.
//   model.twl                the types
//   screens/home.twl         the list, and adding to it
//   screens/detail.twl       one item: done, or deleted
//   components/item-row.twl  one item in the list

use "./model" { Item }
use "./screens/home" { Home }

app {{Type}} {
  state items: List<Item> = []
  start Home()
}
"#;

const MODEL: &str = r#"pub type Item {
  id: Id = Id.new()
  title: String
  done: Bool = false
}
"#;

const HOME: &str = r#"use "../model" { Item }
use "../components/item-row" { ItemRow }

pub screen Home {
  state draft = ""

  derived left = app.items.count { !it.done }

  view {
    Screen(title: "{{Name}}", subtitle: "{left} to do") {
      Row(gap: 8, padding: 16) {
        TextField("New item", text: $draft, grow: 1)
        Button("Add", enabled: !draft.trim().isEmpty) { add() }
      }
      if app.items.isEmpty {
        Text("Nothing yet. Add your first item above.", padding: 32)
      } else {
        List(app.items) { item in
          ItemRow(item: item)
        }
      }
    }
  }

  fn add() {
    app.items.append(Item(title: draft.trim()))
    draft = ""
  }
}

test "adding an item shows it, and counts it" {
  let list = launch(Home())
  list.enter("Plantain", into: "New item")
  list.tap("Add")
  list.waitFor(text: "Plantain")
  list.waitFor(text: "1 to do")
}
"#;

const DETAIL: &str = r#"use "./home" { Home }

pub screen Detail(itemId: Id) {
  view {
    Screen(title: "Item") {
      for i in 0..<app.items.count {
        if app.items[i].id == itemId {
          Column(gap: 12, padding: 16) {
            Text(app.items[i].title, style: .title)
            Toggle("Done", on: $app.items[i].done)
            Button("Delete") { remove() }
          }
        }
      }
    }
  }

  fn remove() {
    app.items.removeWhere { it.id == itemId }
    back
  }
}

test "an item can be done, then deleted" {
  let list = launch(Home())
  list.enter("Kenkey", into: "New item")
  list.tap("Add")
  list.tap("Kenkey")
  list.tap("Done")
  list.goBack()
  list.waitFor(text: "0 to do")
  list.tap("Kenkey")
  list.tap("Delete")
  list.waitFor(text: "Nothing yet. Add your first item above.")
}
"#;

const ITEM_ROW: &str = r#"use "../model" { Item }
use "../screens/detail" { Detail }

// One item in the list: tapping it opens it.
pub component ItemRow(item: Item) {
  view {
    Row(gap: 12, padding: 12) {
      Text(item.title, strike: item.done)
    }
  }

  on tap { go Detail(itemId: item.id) }
}
"#;

const README: &str = r#"# {{Name}}

A Twila app: one codebase, native on iPhone and Android.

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
| `app/app.twl` | The app: state every screen shares (`app.items`), app events, `start` |
| `app/screens/` | One screen per file, with its tests at the bottom |
| `app/components/` | Views more than one screen uses |
| `app/model.twl` | The types (a `model/` folder once it grows) |
| `app/api.twl` | Calls to your server, when the app has one |
| `assets/` | The icon, pictures, fonts and sounds |
| `mocks/` | Canned server answers for `twila dev` and `twila test`: every `.json` file in it is read |
| `locales/` | Translations, one JSON file per language |
| `twila.toml` | Name, id, version, icon, signing team, permissions |

New folders only when you need them. `twila docs` says where the docs are.
"#;

const AGENTS: &str = r#"# AGENTS.md: working on {{Name}}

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

- `app/app.twl`: the app. Its `state items` is shared by every screen as `app.items`. `start Home()` is the first screen.
- `app/model.twl`: the `Item` type.
- `app/screens/home.twl`: `Home`, the list. Its own `state draft` is the text being typed; `derived left` counts what's not done.
  Tapping a row (`ItemRow`) goes to `Detail`.
- `app/screens/detail.twl`: `Detail(itemId:)`, one item: mark it done, or delete it and go back.
- `app/components/item-row.twl`: `ItemRow`, one item in the list; tapping it goes to `Detail`.
- The list of items is a sample. Building something else? Delete the files you don't keep, so none
  still uses `Item` after you change `model.twl`.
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
"#;

const CLAUDE: &str = "@AGENTS.md\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(type_name("market-list"), "MarketList");
        assert_eq!(type_name("shop"), "Shop");
        assert_eq!(display_name("market_list"), "Market List");
    }
}
