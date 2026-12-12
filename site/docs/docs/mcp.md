---
title: "The MCP server"
description: "twila mcp: 54 tools over stdio for checking, fixing, building, running, driving and screenshotting an app, searching the docs and explaining errors."
lastUpdated: 1796774400000
prev: {"text":"Using Twila with an agent","link":"/docs/agents"}
next: {"text":"Agent evals","link":"/docs/agent-evals"}
---

# The MCP server

`twila mcp` is an MCP server over stdio (ADR-039). An agent that speaks the Model Context Protocol gets the `twila` CLI as tools: it checks and fixes code, runs the app, uses it like a person, takes screenshots on the simulator and searches these docs. Each tool runs the same code as its command, so it gives what the command prints.

## Add it

A folder `twila new` made already has it. Its `.mcp.json` registers the server for clients that read that file, such as Claude Code:

```json
{
  "mcpServers": {
    "twila": { "command": "twila", "args": ["mcp"] }
  }
}
```

For any other app with Claude Code, in the app's [project folder](/docs/glossary#project-folder):

```sh
claude mcp add twila -- twila mcp
```

For any other client, the command is `twila` with the argument `mcp`, started in the app's project folder. Paths in tool calls are relative to that folder. The server speaks JSON-RPC 2.0, one message per line, MCP version 2025-06-18; a client that asks for 2025-11-25, 2025-03-26 or 2024-11-05 gets that.

When it starts, the server gives the agent short instructions: edit, `check`, `fix` until `check` is ok, then `run` and the `drive_` tools, `docs_search` for language questions and `explain` for an error code.

## The tools

| Tool | Does | Like |
| --- | --- | --- |
| `check` | Diagnostics as JSON, each with its code, place and fixes. `paths` is optional | `twila check --json` |
| `fix` | Applies the `high` fixes (`all`: `medium` too), then checks again | `twila fix --json` |
| `build` | A release build: `platform` (`android` or `ios`), and `file`, `aab`, `simulator` or `env`. Takes minutes | `twila build` |
| `run` | Starts the app and gives its first screen as a view tree. Headless unless `headless: false`. `file` is optional | `twila drive launch`, `twila dev` |
| `drive_*` | Use the running app: one tool per `twila drive` command | `twila drive` |
| `docs_search` | The best few sections of the language reference and these guides for a `query` | |
| `explain` | An error code's long explanation | `twila explain` |
| `screenshot` | A PNG of the Android phone or emulator, or the iOS simulator | |
| `bench` | Times `check`, the build and the headless first screen against Twila's budgets. `file` is optional | |

`file` is the app's entry `.twl` file, relative to the server's folder. Leave it out when the server runs in a project folder: `run`, `build` and `bench` then use `app/app.twl`, then `<folder>.twl`, then `app.twl`, as the CLI does. In a folder of several apps, name the file.

Tool names use `_`, not `.`, because model APIs only take letters, digits, `_` and `-` in tool names.

### The drive tools

Each has its own arguments, so a wrong one is caught before it reaches the app. `target` is the text a view shows, or its `#id`.

| Tool | Arguments | Does |
| --- | --- | --- |
| `drive_tree` | `frames` | The screen as a tree of views. Prefer it to screenshots |
| `drive_tap` | `target` | Taps a button, row, checkbox, tab or link |
| `drive_type` | `target`, `text` | Types into a text field, by placeholder or `#id` |
| `drive_wait` | `text`, `seconds` | Waits until the text shows; on a timeout, gives the tree |
| `drive_sees` | `text` | Whether the text shows now, without waiting, as a test's `sees` |
| `drive_back` | | Goes back as the person would |
| `drive_dismiss` | | Closes the modal or sheet |
| `drive_open` | `url` | Opens the app with a link, through `on open(link)` |
| `drive_refresh` | | Pulls the list down to refresh |
| `drive_scroll_to_end` | | Scrolls the list to its end, so its `more:` loads the next page |
| `drive_scroll_to` | `row` | Scrolls a list with `at:` to this item |
| `drive_swipe` | `target`, `action` | A row's swipe action, or a swipe on a view with `on swipe` |
| `drive_long_press`, `drive_double_tap` | `target` | Press and hold, or tap twice |
| `drive_menu` | `target`, `action` | Taps a button in a context menu |
| `drive_drag` | `target`, `dx`, `dy` | Drags a view and lets go |
| `drive_pinch` | `target`, `scale` | Pinches a view |
| `drive_rotate` | `target`, `degrees` | Turns a view with two fingers |
| `drive_state` | | The screen's and the app's `state` values |
| `drive_offline` | `offline` | Requests get no answer, or connect again |
| `drive_pass` | `seconds` | Moves the clock on |
| `drive_receive` | `url`, `text`, `event` | The server sends on the app's socket or event stream |
| `drive_locale` | `code` | The app's language, or shows it in another |
| `drive_permission` | `kind`, `status` | Answers a permission |
| `drive_handed_off`, `drive_tracked` | | What the app handed to the phone, or gave `track(...)` |
| `drive_flags` | `flags` | Sets feature flags |
| `drive_location` | `latitude`, `longitude`, `accuracy` | Puts the phone at a place |
| `drive_pick`, `drive_scan` | `files`, `code` | What the pickers or the scanner give next |
| `drive_push` | `how`, `message` | A push message, with the app open or tapped |
| `drive_background_refresh` | | Runs `on backgroundRefresh` |
| `drive_widget` | `name`, `size` | A widget's words as the app last drew it |
| `drive_live_activities` | | The Live Activities showing, a line each |
| `drive_biometrics` | `result`, `kind` | How Face ID or the fingerprint answers, on a phone |
| `drive_will_sign_in` | `provider`, `result`, `email`, `name` | How the next sign-in turns out |
| `drive_will_pay` | `result`, `token` | How Apple Pay and Google Pay sheets turn out |
| `drive_will_checkout` | `url` | Where checkout pages come back to; no address closes them |
| `drive_will_install_esim` | `outcome` | How `ESim.install` turns out |
| `drive_visit` | `city`, `country`, `code` | The phone arrives in a city and country: `on visit` runs |
| `drive_stop_here` | `minutes` | The phone has stopped somewhere: `on stop` runs |
| `drive_leave_here` | | It goes: `on stop` runs again |
| `drive_will_find` | `id`, `name`, `rssi`, `services` | A Bluetooth device nearby, found when the app scans |
| `drive_set_characteristic` | `id`, `service`, `characteristic`, `bytes` | The device holds these bytes |
| `drive_set_bluetooth`, `drive_lose_device` | `on`, `id` | Bluetooth on or off, or a device out of range |
| `drive_logs` | | Requests, crashes, prints and reloads since the last call |
| `drive_stop` | | Stops the app |

See [Driving an app](/docs/drive) for what each command does in detail.

## A session

These are real calls from the server, in the folder `twila new market-list` made. `run` with no arguments finds the app, `app/app.twl`, and starts it headless. It answers with its first screen:

```text
App #1
  Home #2 depth=1
    Screen #3 subtitle="0 to do" title="Market List"
      Row #4 gap=8 padding=16
        TextField #5 grow=1 placeholder="New item" text=""
        Button #6 enabled=false label="Add"
      Text #7 padding=32 value="Nothing yet. Add your first item above."
```

Then each drive tool answers in a line:

| Call | Answer |
| --- | --- |
| `drive_type` `{"target": "New item", "text": "Plantain"}` | `typed into TextField #5 "New item"` |
| `drive_tap` `{"target": "Add"}` | `tapped Button #6 "Add"` |
| `drive_wait` `{"text": "1 to do"}` | `saw "1 to do"` |

On the wire, a result is text content:

```json
{"jsonrpc":"2.0","id":5,"result":{"content":[{"type":"text","text":"tapped Button #6 \"Add\"\n"}],"isError":false}}
```

A call that fails, such as a build error, a missing argument or no app running, is a result with `isError: true` and a message the agent can act on. `drive_tap` with no `target` answers:

```text
`drive_tap` needs `target`
```

An argument the tool doesn't have is named rather than dropped, with the likely one and the arguments it takes. `drive_tap` given `targt` answers:

```text
`drive_tap` has no argument `targt`: did you mean `target`? it takes `target`
```

A tool name that doesn't exist is a JSON-RPC error with code -32602 that names the likely tool: ``there's no tool called `chek`: did you mean `check`?``

`bench` with no arguments gives JSON:

```json
{"file":"app/app.twl","lines":103,"check_ms":3.5,"check_budget_ms":300,"build_ms":2.4,"headless_first_screen_ms":0.1,"views":7,"device_benchmarks":"on a phone: `twila bench <file>` (launch, size, memory, frames). Recorded runs and the scorecard are in bench/results/."}
```

## Sessions

The drive tools reach the session that `.twila/drive-port` names in the folder. So they drive an app the server started with `run`, or one a person started with `twila dev`.

- `run` with `headless: true` (the default) starts a headless session, as `twila drive launch` does, in place of whatever ran there.
- `run` with `headless: false` runs `twila dev` for a `platform`: `android`, `ios` (with `simulator: true` for the simulator) or `web`. It logs to `.twila/mcp-dev.log`, and the app reloads on save.
- When the client goes away, the server stops the sessions it started, and only those.

## Screenshots

`screenshot` gives a PNG where there are pixels: the Android phone or emulator, through `adb`, or the iOS simulator, through `simctl`. It's shrunk to 1280 pixels on a Mac.

A headless app and the browser preview draw nothing the server can capture, and a connected iPhone has no command-line capture. For those, `screenshot` says what to do instead:

```text
the app runs headless, which draws nothing: `drive_tree` shows the screen as views. For pixels, run it on a phone or simulator. Start one with `run` {"headless": false, "platform": "ios", "simulator": true} (or platform "android" with an emulator or phone connected), or `twila dev --ios --simulator` in a terminal, in the project folder.
```

On the iOS simulator, Ridge Bank went through the whole loop: `run` with `{"file": "bank.twl", "headless": false, "platform": "ios", "simulator": true}` started the app, `drive_type` entered the PIN and `drive_tap` "Sign in" signed in, `screenshot` returned the Home screen as a PNG, and the session stopped when the server exited.

## docs_search

`docs_search` searches the language reference (docs/02) and the Markdown pages of this site, which are built into `twila`. It gives 4 sections by default, or up to 10 with `limit`, best first, each under its heading and source file:

````text
## 12. Building UI > Bindings
_docs/02-language.md_

`$name` makes a two-way binding:

```twl
TextField("Your name", text: $name)
Toggle("Notifications", on: $settings.notify)
```
````

That's the first section of the answer for `{"query": "two-way binding"}`, shortened here after its first two lines of code.

## Not yet

- No MCP resources, prompts, progress or cancellation. A long `build` holds the server until it ends.
- Screenshots of a real iPhone and of the browser preview.
- `bench` times what this computer can. For a phone, run `twila bench` in a terminal; see [Performance and benchmarks](/docs/performance).

**Next:** errors and fixes in your editor: [Editor support](/docs/editor).
