---
title: "Using Kente with an agent"
description: "kente new with an AGENTS.md, kente docs --llm, check and fix, driving the app, and the MCP server."
lastUpdated: 1796774400000
prev: {"text":"Error index","link":"/docs/error-index"}
next: {"text":"The MCP server","link":"/docs/mcp"}
---

# Using Kente with an agent

Kente is built so an AI agent can write it, check it and use the result. The reference fits in one file, diagnostics come as JSON with their fixes, and the agent can use the running app without a screen. This page goes through it in the order an agent works.

## 1. Start the app with `kente new`

```sh
kente new market-list
```

```text
Created market-list/ with 11 files.

  cd market-list
  kente check       # no errors
  kente test        # its tests pass
  kente dev --web   # see it in the browser

README.md says how it's laid out; AGENTS.md is for AI agents.
```

You get a two-screen app that checks and passes its tests, with its code in `app/`, plus the files an agent reads first beside it:

| File | Is |
| --- | --- |
| `app/app.kn` | The app: the state every screen shares, and the first screen |
| `app/model.kn` | The `Item` type |
| `app/screens/home.kn` | The list and adding to it, with a test |
| `app/screens/detail.kn` | One item: mark it done or delete it, with a test |
| `app/components/item-row.kn` | One row of the list; tapping it opens the item |
| `kente.toml` | The app's name, ID and version, with `icon` and `[ios] team` commented out |
| `README.md` | How to run, test and build it, and how it's laid out |
| `AGENTS.md` | The rules and commands for an agent, where things are, and the layout to keep to |
| `CLAUDE.md` | One line, `@AGENTS.md`, so Claude Code reads the same file |
| `.mcp.json` | Registers `kente mcp`, so an agent that speaks MCP finds the tools |
| `.gitignore` | `.kente/`, `target/` and `.env` files |

[Install and run](/docs/quick-start#what-kente-new-makes) shows it as a tree. Every command the agent runs in `market-list/` finds the app in `app/`, so it never names a file: `kente run --headless`, `kente drive launch`, `kente dev --web`.

Kente is new, so models weren't trained on it. `AGENTS.md` says so first, and sends the agent to the reference before it writes anything:

```md
## Learn Kente first

Kente is new, so it isn't in your training data. Before writing any Kente:

- Read the whole reference: `kente docs --llm` prints it (the language, every view and its
  arguments, the standard library, the CLI and every error). It matches the installed `kente`.
- Or, with the Kente MCP server (`.mcp.json` here registers `kente mcp`), search it with the
  `docs_search` tool, and use `check`, `test`, `run`, `explain`, `fix` and the `drive_*` tools.
- Copy the patterns in this app before inventing new ones.
```

Then the rules that matter most:

```md
## Rules

- Always run `kente check --json` after edits; fix all errors before continuing.
  `kente fix` applies the safe fixes; `kente explain <code>` explains an error code.
- Run `kente test` before you finish. Add a `test "..." { }` block for each behaviour you add,
  in the file of the screen it tests.
- Run `kente fmt` before you finish. There are no options.
- Only use syntax from the Kente reference (`kente docs --llm`) and code that already checks.
  Don't invent views, arguments or keywords.
```

Then it lists the commands, says which file holds which screen and where state lives, and names the layout every Kente app keeps to: all Kente code in `app/` (`app/app.kn`, `app/screens/`, `app/components/`, `app/model.kn`, `app/api.kn`), and beside `app/`, never in it, kente.toml, the docs, `assets/`, `mocks/` and `locales/`. Keep it current as the app grows. `CLAUDE.md` imports it rather than being a symlink, since symlinks break on Windows, in zips and in some git setups.

## 2. Give it the reference

```sh
kente docs --llm > kente.md
```

That's the whole reference in one Markdown file, about 21,000 tokens: how to work and the common mistakes, the language, the standard library, the CLI's help, and the long explanation of every error code. It's generated from those sources when you run it, so it matches your `kente`. A test keeps it under 25,000 tokens.

`--out` writes it for a website, with an index in the [llms.txt](https://llmstxt.org) format:

```sh
kente docs --llm --out public
```

```text
Wrote public/llms-full.txt and public/llms.txt (about 21440 tokens; the budget is 25000).
```

This site has its own [`/llms.txt`](/llms.txt) too. It lists every docs page as plain Markdown, such as `/docs/tutorial.md`, with code samples written out in full. When the site is built next to a `kente` binary, it also serves [`/llms-full.txt`](/llms-full.txt), made by `kente docs --llm`, and its index links to it.

The examples are the final word: when the reference and the repository's `examples/` disagree, the examples win.

## 3. Check, fix, check

```sh
kente check --json
kente fix
kente fix --all
kente explain E0101
```

`check --json` gives each diagnostic's code, place, message and fixes. `kente fix` applies the fixes `check` suggests and checks again, up to 10 rounds, since one fix can uncover the next error. On its own it applies only `high` confidence fixes; `--all` adds the `medium` ones, such as a misspelled name.

Say a row has two mistakes:

```kn
Row(gap: "12", padding: 12) {
  Txt(item.title, strike: item.done)
}
```

`kente fix` removes the quotes, a sure fix, and leaves the guess:

```text
fixed app/components/item-row.kn:7: remove the quotes to use the number 12 (E0201)
error[E0101]: there's no view called `Txt`

   ┌─ app/components/item-row.kn:8:7
   │
 8 │       Txt(item.title, strike: item.done)
   │       ^^^ did you mean `Text`?
   │
help: use `Text`
   │
 8 │       Text(item.title, strike: item.done)
   │
   = more: kente explain E0101

✗ 1 error in 1 file (checked 5 files)
```

`kente fix --all` takes the guess:

```text
fixed app/components/item-row.kn:8: use `Text` (E0101)
  -       Txt(item.title, strike: item.done)
  +       Text(item.title, strike: item.done)
✓ checked 5 files: no errors
```

`--json` gives the fixes applied and the new check:

```json
{"command":"fix","applied":[{"file":"app/components/item-row.kn","line":8,"code":"E0101","title":"use `Text`","confidence":"medium"}],"check":{"command":"check","files":5,"ok":true,"diagnostics":[]}}
```

`kente fix` exits with 1 while errors remain, like `check`. `kente explain` gives the long explanation for the code actually reported; it's better than guessing at a rule.

## 4. Use the running app

Start the app headless, then drive it as a person would. In the project folder, `kente drive launch` finds `app/app.kn`:

```sh
kente drive launch
kente drive type "New item" "Plantain"
kente drive tap "Add"
kente drive wait "1 to do"
kente drive tree
kente drive state
```

After the tap, `tree` prints:

```text
App #1
  Home #2 depth=1
    Screen #3 subtitle="1 to do" title="Market List"
      Row #4 gap=8 padding=16
        TextField #5 grow=1 placeholder="New item" text=""
        Button #6 enabled=false label="Add"
      List #8
        Cell #9
          ItemRow #10 gestures="tap"
            Row #11 gap=12 padding=12
              Text #12 strike=false value="Plantain"
```

and `state`:

```text
Home
  draft = ""
  left = 1
```

`kente drive stop` ends the session. `tree` shows every control and its text, so the agent doesn't need screenshots. `state` shows the screen's state, which tells an input problem from a display problem. The same commands reach a phone during `kente dev --android` or `--ios`. See [Driving an app](/docs/drive).

## 5. Or connect it over MCP

An agent that speaks MCP can do all of the above as tool calls. In a folder `kente new` made, `.mcp.json` already registers the server, so Claude Code and other clients that read that file find it. Anywhere else, for Claude Code:

```sh
claude mcp add kente -- kente mcp
```

The server has 48 tools: `check`, `fix`, `build`, `run`, one `drive_` tool per `kente drive` command, `docs_search`, `explain`, `screenshot` and `bench`. See [The MCP server](/docs/mcp).

## 6. Check on the phone

`kente test --android` and `kente test --ios` run the tests on the phones, with their dev hosts installed. Automated checks don't replace looking at the app on a real phone.

<!-- TODO: Publish the release versioning policy for kente docs --llm and the site's llms-full.txt. -->

**Next:** [The MCP server](/docs/mcp).
