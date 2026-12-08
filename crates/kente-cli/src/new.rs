//! `kente new <name>`: a new app in its own folder: two screens, shared
//! state on the app, tests, and an `AGENTS.md` that tells AI agents how to
//! work on it (docs/05 §6), with a `CLAUDE.md` that points to it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub fn run(args: &[&str]) -> ExitCode {
    let name = match args {
        [name] if !name.starts_with('-') => *name,
        _ => {
            eprintln!("error: `kente new` needs the app's name");
            eprintln!();
            eprintln!("help: for example");
            eprintln!("  │ kente new market-list");
            return ExitCode::FAILURE;
        }
    };
    match create(Path::new(name)) {
        Ok(files) => {
            println!("Created {name}/ with {} files.", files.len());
            println!();
            println!("  cd {name}");
            println!("  kente check            # no errors");
            println!("  kente test             # its tests pass");
            println!("  kente dev --web app.kn # see it in the browser");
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
    let files: [(&str, &str); 7] = [
        ("kente.toml", KENTE_TOML),
        ("app.kn", APP),
        ("model.kn", MODEL),
        ("screens/home.kn", HOME),
        ("screens/detail.kn", DETAIL),
        ("AGENTS.md", AGENTS),
        ("CLAUDE.md", CLAUDE),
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
    let ignore = dir.join(".gitignore");
    std::fs::write(&ignore, ".kente/\ntarget/\n.env\n.env.*\n")
        .map_err(|e| format!("can't write `{}`: {e}", ignore.display()))?;
    out.push(ignore);
    Ok(out)
}

const KENTE_TOML: &str = r#"[app]
name = "{{Name}}"
id = "com.example.{{id}}"
version = "0.1.0"
"#;

const APP: &str = r#"// The app: the state every screen shares, and the first screen.
//   model.kn          the types
//   screens/home.kn   the list, and adding to it
//   screens/detail.kn one item: done, or deleted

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
use "./detail" { Detail }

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

component ItemRow(item: Item) {
  view {
    Row(gap: 12, padding: 12) {
      Text(item.title, strike: item.done)
    }
  }

  on tap { go Detail(itemId: item.id) }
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

const AGENTS: &str = r#"# AGENTS.md: working on {{Name}}

{{Name}} is a Kente app: `.kn` files that compile to native iOS and Android views.

## Rules

- Always run `kente check --json` after edits; fix all errors before continuing.
  `kente fix` applies the safe fixes; `kente explain <code>` explains an error code.
- Run `kente test` before you finish. Add a `test "..." { }` block for each behaviour you add,
  in the file of the screen it tests.
- Run `kente fmt` before you finish. There are no options.
- Only use syntax from the Kente reference (`kente docs --llm`) and code that already checks.
  Don't invent views, arguments or keywords.

## Commands

```sh
kente check --json             # errors and warnings, with fixes
kente test                     # every test block, headless
kente run --headless app.kn    # print the first screen as a tree of views
kente drive launch app.kn      # start it headless, then use it like a person:
kente drive tap "Add"          #   tree, tap, type, wait, back, state
kente dev --web app.kn         # the browser preview; edits show on save
kente dev --ios --simulator app.kn   # or --android: on a phone, with hot reload
kente mcp                      # the same tools as an MCP server
```

## Where things are

- `app.kn`: the app. Its `state items` is shared by every screen as `app.items`. `start Home()` is the first screen.
- `model.kn`: the `Item` type.
- `screens/home.kn`: `Home`, the list. Its own `state draft` is the text being typed; `derived left` counts what's not done.
  Tapping a row (`ItemRow`) goes to `Detail`.
- `screens/detail.kn`: `Detail(itemId:)`, one item: mark it done, or delete it and go back.
- `kente.toml`: the app's name, id and version; later its permissions, environments and packages.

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
