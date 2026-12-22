---
title: "Editor support"
description: "The VS Code and Zed extensions, the language server and the debugger: errors as you type, quick fixes, completion, rename, breakpoints and a Testing view."
lastUpdated: 1796688000000
prev: {"text":"Agent evals","link":"/docs/agent-evals"}
next: {"text":"Contributing","link":"/docs/contributing"}
---

# Editor support

Twila has a language server, `twila lsp` (ADR-038), a debugger, `twila dap` (ADR-066), and extensions for VS Code and Zed that use them. You get the same errors `twila check` prints, as you type, with their fixes one click away.

Both are part of the `twila` command, so there's nothing else to install. Any editor that speaks the Language Server Protocol or the Debug Adapter Protocol can start them.

## What you get

| Feature | What it does |
| --- | --- |
| Errors as you type | Exactly what `twila check` prints, with the same codes. Hover an error for its note |
| Quick fixes | Every fix `twila check` suggests is a lightbulb action |
| Completion | Names in scope, members after `.`, enum cases after a leading `.`, a view's named arguments (`gap:`, `padding:`) and the standard modules after `use` |
| Hover | The declaration, its type and its comment, built-ins included. Hovering the name where it's declared shows the same as hovering a use of it |
| Go to definition and references | Across `use "./file"` imports and packages |
| Rename | A name in every file of the app |
| Formatting | `twila fmt`, on save by default |
| Outline | The types, screens, components and functions in each file |

The server checks the same programs `twila check` does. A workspace is the nearest folder with a `twila.toml`, or the file's own folder, and it reads twila.toml, twila.lock, packages, fonts and translations as the CLI does. Completion still works on a line that doesn't parse yet.

## Install the VS Code extension

The extension isn't on the Marketplace yet, so you build it from the repository. You need Node.js and the `twila` command (see [Install and run](/docs/quick-start)).

```sh
cd editors/vscode
npm ci
npm run compile
npm test
npx @vscode/vsce package --skip-license
code --install-extension twila-0.2.0.vsix
```

`npm test` loads the grammar and tokenizes every example, and checks how test results are read:

```text
grammar ok: 59 files tokenized, scopes as expected
results ok
```

and packaging ends with:

```text
 DONE  Packaged: editors/vscode/twila-0.2.0.vsix (327 files, 480.35 KB)
```

To try it without installing, open `editors/vscode` in VS Code and press F5.

## Run, Debug, Test and Check

A `.twl` file gets four buttons in the editor's title bar:

| Button | Runs |
| --- | --- |
| Play (Twila: Run) | `twila dev` on the file: the browser preview unless you change `twila.run.target` |
| Bug (Twila: Debug) | The file's tests in the debugger; a file with none starts the app in the browser |
| Beaker (Twila: Test) | `twila test` |
| Check mark (Twila: Check) | `twila check` |

Every `test` is in the Testing view as well, with a button beside it in the file to run or debug that one. A failure shows at its line.

Run, Debug and Test are in the command palette too. "Twila: Restart Language Server" starts the server again, for example after you rebuild `twila`.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `twila.path` | `twila` | The `twila` command: a name on your `PATH`, or a full path |
| `twila.run.target` | `web` | Where Twila: Run shows the app: `web`, `ios`, `android` or `mac` |
| `twila.formatOnSave` | `true` | Format `.twl` files with `twila fmt` when you save |

The extension looks for `twila` in this order: `twila.path`, your `PATH`, `~/.cargo/bin` (where `cargo install --path crates/twila-cli` puts it), `/opt/homebrew/bin`, `/usr/local/bin`, then a checkout of Twila you have open (`target/release/twila`). VS Code opened from the Dock doesn't see your shell's `PATH`, which is why it looks in those folders too. If it finds none, it says so and offers to set `twila.path`; the server restarts as soon as you change it.

If you built `twila` but didn't install it, point the extension at it:

```json
{
  "twila.path": "/path/to/twila/target/release/twila"
}
```

## Debugging

Click beside a line number to set a breakpoint, then press F5 or the bug button. When the app gets there it pauses, and you can:

- read the call stack, the locals, and the `state` and `derived` values of the screen and the app
- step over, into and out of functions. A step over an `await` ends on the next line, once the answer is in
- watch or hover a name or a path: `task.title`, `items[0].name`, `app.cart.count`
- write a log line instead of pausing: right-click beside the line number, Add Logpoint, `price {item.price}`

It also pauses where a crash or a failed `expect` happens, with everything still there to look at. Turn that off under Breakpoints.

A `launch.json` gives you more control:

```json
{
  "type": "twila",
  "request": "launch",
  "name": "Debug the sign in tests",
  "program": "${file}",
  "mode": "test",
  "filter": "sign in"
}
```

| Setting | Default | What it is |
| --- | --- | --- |
| `program` | the open file | The `.twl` file: the app, or a file of tests |
| `mode` | `test` | `test`, or `web` for the app in the browser preview |
| `filter` | every test | Only tests whose name contains this |
| `cwd` | the project folder | Where it runs |

## Zed

The Zed extension has highlighting, all of the language server, a run button beside each test and app, and the debugger. It isn't in Zed's extension list yet, so install it from the repository. You need Rust from rustup:

```sh
editors/zed/dev.sh
```

Then run "zed: install dev extension" in Zed and pick `editors/zed/.dev/twila`. Its [README](https://github.com/KwaminaWhyte/twila/tree/main/editors/zed) has the settings.

## Other editors

Start `twila lsp` as the language server for `.twl` files. It speaks JSON-RPC over stdin and stdout, with positions in UTF-16, as VS Code uses. For debugging, start `twila dap`: its `launch` takes the settings above. A JetBrains plugin is planned.

## How fast it is

`twila lsp --bench` makes a 10,000-line project and times the errors after each keystroke, through real pipes:

```sh
twila lsp --bench
```

```text
10314 lines in 33 files
open: 28.2 ms to the first diagnostics
keystroke to diagnostics over 40 edits: median 15.7 ms, p95 17.1 ms, max 21.9 ms (budget 100 ms)
```

That run used a release build on a Mac. The budget is 100 ms. A burst of keystrokes costs one check, since the server waits until no edit is waiting.

## Not yet

- Code on a phone or in the simulator can't be paused yet. Debug its tests, or the app in the browser preview.
- Breakpoints have no conditions, and a value can't be changed while paused.
- Go to definition stops at built-ins, because the standard library isn't a file on disk. Hover still shows their declaration and comment.
- Rename refuses built-ins and keywords.
- Theme tokens in completion, and color and image previews, come later.

**Next:** help build Twila: [Contributing](/docs/contributing).
