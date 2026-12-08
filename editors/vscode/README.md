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

The extension runs the `kente` command. Put it on your PATH, or set
`kente.path` to its full path, for example in a checkout of the repo:

```
cargo build --release -p kente-cli
```

then `"kente.path": "/path/to/kente/target/release/kente"`.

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
