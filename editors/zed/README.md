# Twila for Zed

Highlighting, errors as you type, quick fixes, completion, hover, go to
definition, rename and formatting for `.twl` files, plus run buttons beside
tests and apps.

## Setup

Install `twila` so it's on your PATH. For another copy, set it in Zed's
settings. Zed then uses only the arguments given here, so keep `lsp`:

```json
{
  "lsp": {
    "twila": {
      "binary": { "path": "/full/path/to/twila", "arguments": ["lsp"] }
    }
  }
}
```

## Install from this checkout

You need Rust from rustup; Zed fetches the rest itself.

```
editors/zed/dev.sh
```

Then run "zed: install dev extension" in Zed and pick `editors/zed/.dev/twila`.
Zed takes a grammar from a git commit, not a folder, so the script puts the
grammar as it is now in a small repository in `.dev/` and points a copy of the
extension at it with a `file://` address. Run it again after a change, then
press Rebuild on Zed's Extensions page.

## Tests and running

- The button beside `test "..."` runs that test; the one beside `app` runs the
  app in the browser preview.
- "task: spawn" also has `twila test`, `twila dev --web` and `twila check`.
  They run in the folder open in Zed, so open the project's folder.

## Debugging

The extension starts `twila dap`, so it needs a `twila` newer than
0.1.0-alpha.6. It works on tests and the browser preview, not on phones.
The run buttons offer to debug too. Or write `.zed/debug.json`:

```json
[
  {
    "label": "Debug the sign in tests",
    "adapter": "Twila",
    "request": "launch",
    "program": "$ZED_FILE",
    "mode": "test",
    "filter": "sign in"
  }
]
```

| Setting | Default | What it is |
| --- | --- | --- |
| `program` | required | The `.twl` file: the app, or a file of tests |
| `mode` | `test` | `test`, or `web` for the browser preview |
| `filter` | every test | Only tests whose name contains this |
| `cwd` | the open folder | The project folder |

## Working on it

The grammar is in `editors/tree-sitter-twila`. After changing `grammar.js` or
`src/scanner.c`, run its check. It makes `src/` again, parses every `.twl` file
in the repository and tries the queries in `languages/twila/`:

```
editors/tree-sitter-twila/test.sh
```

## Publishing

1. Push the grammar, then set `rev` under `[grammars.twila]` in
   `extension.toml` to that commit. It's all zeros until then, and Zed can't
   install this folder directly while it is.
2. The repository has to be public.
3. Open a pull request on `zed-industries/extensions` that adds this
   repository as a submodule, with `path = "editors/zed"` and the same
   `version` as `extension.toml`.
