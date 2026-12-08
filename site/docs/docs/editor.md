---
title: "Editor support"
description: "kente lsp, the language server, and the VS Code extension: errors as you type, quick fixes, completion, hover, rename and Run, Test and Check buttons."
lastUpdated: 1796688000000
prev: {"text":"The MCP server","link":"/docs/mcp"}
next: {"text":"Contributing","link":"/docs/contributing"}
---

# Editor support

Kente has a language server, `kente lsp`, and a VS Code extension that uses it (ADR-038). You get the same errors `kente check` prints, as you type, with their fixes one click away.

The server is part of the `kente` command, so there's nothing else to install. Any editor that speaks the Language Server Protocol can start it.

## What you get

| Feature | What it does |
| --- | --- |
| Errors as you type | Exactly what `kente check` prints, with the same codes. Hover an error for its note |
| Quick fixes | Every fix `kente check` suggests is a lightbulb action |
| Completion | Names in scope, members after `.`, enum cases after a leading `.`, a view's named arguments (`gap:`, `padding:`) and the standard modules after `use` |
| Hover | The declaration, its type and its comment, built-ins included |
| Go to definition and references | Across `use "./file"` imports and packages |
| Rename | A name in every file of the app |
| Formatting | `kente fmt`, on save by default |
| Outline | The types, screens, components and functions in each file |

The server checks the same programs `kente check` does. A workspace is the nearest folder with a `kente.toml`, or the file's own folder, and it reads kente.toml, kente.lock, packages, fonts and translations as the CLI does. Completion still works on a line that doesn't parse yet.

## Install the VS Code extension

The extension isn't on the Marketplace yet, so you build it from the repository. You need Node.js and the `kente` command (see [Install and run](/docs/quick-start)).

```sh
cd editors/vscode
npm ci
npm run compile
npm test
npx @vscode/vsce package --skip-license
code --install-extension kente-0.1.0.vsix
```

`npm test` loads the grammar and tokenizes every example:

```text
grammar ok: 25 files tokenized, scopes as expected
```

and packaging ends with:

```text
 DONE  Packaged: editors/vscode/kente-0.1.0.vsix (323 files, 472.99 KB)
```

To try it without installing, open `editors/vscode` in VS Code and press F5.

## Run, Test and Check

A `.kn` file gets three buttons in the editor's title bar:

| Button | Runs |
| --- | --- |
| Play (Kente: Run) | `kente dev` on the file: the browser preview unless you change `kente.run.target` |
| Beaker (Kente: Test) | `kente test` |
| Check mark (Kente: Check) | `kente check` |

Run and Test are in the command palette too. "Kente: Restart Language Server" starts the server again, for example after you rebuild `kente`.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `kente.path` | `kente` | The `kente` command: a name on your `PATH`, or a full path |
| `kente.run.target` | `web` | Where Kente: Run shows the app: `web`, `ios` or `android` |
| `kente.formatOnSave` | `true` | Format `.kn` files with `kente fmt` when you save |

The extension looks for `kente` in this order: `kente.path`, your `PATH`, `~/.cargo/bin` (where `cargo install --path crates/kente-cli` puts it), `/opt/homebrew/bin`, `/usr/local/bin`, then a checkout of Kente you have open (`target/release/kente`). VS Code opened from the Dock doesn't see your shell's `PATH`, which is why it looks in those folders too. If it finds none, it says so and offers to set `kente.path`; the server restarts as soon as you change it.

If you built `kente` but didn't install it, point the extension at it:

```json
{
  "kente.path": "/path/to/kente/target/release/kente"
}
```

## Other editors

Start `kente lsp` as the language server for `.kn` files. It speaks JSON-RPC over stdin and stdout, with positions in UTF-16, as VS Code uses. Zed and JetBrains plugins are planned; until then, any LSP client works with that one command.

## How fast it is

`kente lsp --bench` makes a 10,000-line project and times the errors after each keystroke, through real pipes:

```sh
kente lsp --bench
```

```text
10314 lines in 33 files
open: 28.2 ms to the first diagnostics
keystroke to diagnostics over 40 edits: median 15.7 ms, p95 17.1 ms, max 21.9 ms (budget 100 ms)
```

That run used a release build on a Mac. The budget is 100 ms. A burst of keystrokes costs one check, since the server waits until no edit is waiting.

## Not yet

- There's no debugger. The extension's buttons run, test and check.
- Go to definition stops at built-ins, because the standard library isn't a file on disk. Hover still shows their declaration and comment.
- Rename refuses built-ins and keywords.
- Theme tokens in completion, and color and image previews, come later.

**Next:** help build Kente: [Contributing](/docs/contributing).
