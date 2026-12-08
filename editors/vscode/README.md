# Kente for VS Code

Errors as you type, quick fixes, completion, hover, go to definition,
rename and formatting for Kente (`.kn` files), from the `kente lsp`
language server, plus buttons to run, test and check an app.

## What you get

- **Syntax highlighting** for `.kn` files: keywords, strings with
  `{interpolation}`, comments, colours, numbers, `.cases` and named arguments.
- **Errors as you type**: exactly what `kente check` prints, with the same
  codes. Hover an error for its note; `kente explain E0102` explains a code.
- **Quick fixes**: every fix-it `kente check` suggests is a lightbulb action.
- **Completion**: names in scope, members after `.`, enum cases after a
  leading `.`, a view's named arguments (`gap:`, `padding:`, ...), and the
  standard modules after `use`.
- **Hover**: the declaration, its type and its comment.
- **Go to definition** and **find references**, across `use "./file"`
  imports and packages.
- **Rename** a name in every file of the app.
- **Format** with `kente fmt` (on save by default) and an outline of each file.
- **Run, Test, Check**: the play button runs the app with `kente dev`
  (the web preview by default; set `kente.run.target` to `ios` or
  `android`), the beaker runs `kente test`, the check mark `kente check`.
  They're in the editor's title bar and the command palette ("Kente: Run").

## Setup

The extension runs the `kente` command. Install it once from a checkout
of the repository:

```
cargo install --path crates/kente-cli
```

That puts `kente` in `~/.cargo/bin`. The extension finds it there even
when VS Code was opened from the Dock and doesn't see your shell's PATH.
It also looks on the PATH, in `/opt/homebrew/bin` and `/usr/local/bin`,
and in a checkout of Kente you have open (`target/release/kente`). To use
another one, set `kente.path` to its full path; the server restarts with
it at once. If no `kente` is found, a message says so, with a button to
set the path.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `kente.path` | `kente` | The `kente` command |
| `kente.run.target` | `web` | Where Kente: Run shows the app: `web`, `ios` or `android` |
| `kente.formatOnSave` | `true` | Format `.kn` files on save |

## Building the extension

```
npm install
npm run compile
npm test                      # loads the grammar and tokenizes examples/*.kn
npx @vscode/vsce package --skip-license
code --install-extension kente-0.1.0.vsix
```

To try it without installing, open this folder in VS Code and press F5.
