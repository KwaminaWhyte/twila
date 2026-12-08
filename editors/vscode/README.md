# Twila for VS Code

Errors as you type, quick fixes, completion, hover, go to definition,
rename and formatting for Twila (`.twl` files), from the `twila lsp`
language server, plus buttons to run, test and check an app.

## What you get

- **Syntax highlighting** for `.twl` files: keywords, strings with
  `{interpolation}`, comments, colours, numbers, `.cases` and named arguments.
- **Errors as you type**: exactly what `twila check` prints, with the same
  codes. Hover an error for its note; `twila explain E0102` explains a code.
- **Quick fixes**: every fix-it `twila check` suggests is a lightbulb action.
- **Completion**: names in scope, members after `.`, enum cases after a
  leading `.`, a view's named arguments (`gap:`, `padding:`, ...), and the
  standard modules after `use`.
- **Hover**: the declaration, its type and its comment.
- **Go to definition** and **find references**, across `use "./file"`
  imports and packages.
- **Rename** a name in every file of the app.
- **Format** with `twila fmt` (on save by default) and an outline of each file.
- **Run, Test, Check**: the play button runs the app with `twila dev`
  (the web preview by default; set `twila.run.target` to `ios` or
  `android`), the beaker runs `twila test`, the check mark `twila check`.
  They're in the editor's title bar and the command palette ("Twila: Run").

## Setup

The extension runs the `twila` command. Install it once from a checkout
of the repository:

```
cargo install --path crates/twila-cli
```

That puts `twila` in `~/.cargo/bin`. The extension finds it there even
when VS Code was opened from the Dock and doesn't see your shell's PATH.
It also looks on the PATH, in `/opt/homebrew/bin` and `/usr/local/bin`,
and in a checkout of Twila you have open (`target/release/twila`). To use
another one, set `twila.path` to its full path; the server restarts with
it at once. If no `twila` is found, a message says so, with a button to
set the path.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `twila.path` | `twila` | The `twila` command |
| `twila.run.target` | `web` | Where Twila: Run shows the app: `web`, `ios` or `android` |
| `twila.formatOnSave` | `true` | Format `.twl` files on save |

## Building the extension

```
npm install
npm run compile
npm test                      # loads the grammar and tokenizes examples/*.twl
npx @vscode/vsce package --skip-license
code --install-extension twila-0.1.0.vsix
```

To try it without installing, open this folder in VS Code and press F5.
