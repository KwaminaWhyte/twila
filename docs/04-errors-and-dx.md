# 04 — Error Messages and Developer Experience

The bar: **the best error messages of any language** (Elm and Rust are the ones to beat). If a beginner reads an error and doesn't know what to type next, that's a bug in Twila.

## 1. Anatomy of every error

1. **Headline in plain words:** what went wrong, not compiler jargon
2. **Where:** the exact code, underlined, with related spots labelled (e.g. where a variable was declared)
3. **Why:** one sentence, only if it isn't obvious
4. **How to fix:** concrete code, ready to apply (a "fix-it")
5. **Code + link:** `E0204` and `twila explain E0204` for a longer explanation with examples

### Examples (the quality bar, verbatim)

```
error[E0204]: `count` is a number, but this adds text to it

   ┌─ counter.twl:7:16
   │
 3 │   state count = 0
   │         ───── `count` is an Int (declared here)
   ·
 7 │       count += "1"
   │                ─── this is a String
   │
help: remove the quotes to add the number 1
   │
 7 │       count += 1
   │
   = more: twila explain E0204
```

```
error[E0411]: views can't change state while drawing

   ┌─ counter.twl:9:7
   │
 9 │       count += 1
   │       ^^^^^^^^^^ this would run every time the screen redraws, and loop forever
   │
help: change state in an event instead
   │
 9 │       Button("Tap me") { count += 1 }
   │
   = or run it once when the screen opens:  on appear { count += 1 }
```

```
error[E0302]: `api.pay(cart)` can fail with `HttpError`, but nothing handles that

    ┌─ checkout.twl:21:22
    │
 21 │     let receipt = await api.pay(cart)
    │                         ^^^^^^^^^^^^^ can fail with HttpError
    │
help: handle it here
    │
 21 │     let receipt = await api.pay(cart) catch e {
 22 │       status = .failed(e.message)
 23 │       return
 24 │     }
    │
help: or pass it to the caller: mark `pay` as `-> Receipt ! HttpError` and write `try await api.pay(cart)`
```

```
error[E0101]: there's no view called `Buton`

   ┌─ home.twl:12:7
   │
12 │       Buton("Save") { save() }
   │       ^^^^^ did you mean `Button`?
```

```
error[E0503]: `Sprite` can't be sent to a background thread

   ┌─ game.twl:30:31
   │
30 │   let moved = await background { ship.move(by: 10) }
   │                                  ^^^^ `ship` is an entity; other code could change it at the same time
   │
help: copy the values you need first
   │
30 │   let pos = ship.position
31 │   let moved = await background { pos.offset(by: 10) }
```

## 2. Rules for writing errors (checked in code review)

- [ ] Uses the user's names and types, never internal IDs
- [ ] Says what to do, not only what's wrong
- [ ] Fix-it compiles when applied (tested automatically)
- [ ] **One root cause → one error.** Cascading errors from the same mistake are suppressed
- [ ] No "unexpected token". Say what was expected *in context*: "a `}` to close the `view` that started on line 4"
- [ ] Beginner wording: "a number" before "Int" when it helps; the type name still appears
- [ ] ≤ 2 lines of prose before the code snippet
- [ ] Knows where people come from: a word or syntax from SwiftUI, Compose, Flutter, React, Swift, Kotlin or TypeScript (`VStack`, `onClick:`, `items.length`, `a ? b : c`) gets Twila's way, as a fix when a rename is enough (`twila_diagnostics::idioms`, E0134; ADR-051)

## 3. Error code ranges

| Range | Area |
|---|---|
| E01xx | Syntax and names (typos, missing braces, unknown identifiers) |
| E02xx | Types (mismatch, missing fields, wrong arguments) |
| E03xx | Errors and async (unhandled `!`, `await` outside async, cancelled tasks) |
| E04xx | Views and reactivity (state in views, bindings, keys) |
| E05xx | Threads and safety (what may cross into `background {}`) |
| E06xx | Modules and packages |
| E07xx | Platform and build (permissions, signing, missing SDK) |
| W0xxx | Warnings (performance hints, unused code) |

Every code has: a snapshot test, an `explain` page with a wrong/right example, and at least one fix-it where a fix is possible.

## 4. Machine-readable output

Every command supports `--json`. Diagnostics follow one schema, shared with the LSP:

```json
{
  "code": "E0204",
  "severity": "error",
  "message": "`count` is a number, but this adds text to it",
  "file": "src/counter.twl",
  "span": { "start": [7, 16], "end": [7, 19] },
  "labels": [
    { "span": { "start": [3, 9], "end": [3, 14] }, "text": "`count` is an Int (declared here)" }
  ],
  "fixes": [
    {
      "title": "remove the quotes to add the number 1",
      "confidence": "high",
      "edits": [{ "span": { "start": [7, 16], "end": [7, 19] }, "insert": "1" }]
    }
  ],
  "explain": "twila explain E0204"
}
```

`twila fix` applies every `high` confidence fix; `twila fix --all` also applies `medium` ones, showing a diff first.

## 5. Runtime errors

- **Dev builds:** a full-screen overlay on the phone with the Twila source location, the values involved, and buttons: *Open in editor* · *Reload* · *Copy for AI*
- **Release builds:** a crash boundary around each screen shows a friendly "Something went wrong" view with **Try again** and, when there's a screen below, **Go back**, and logs a symbolicated report with `.twl` file and line. The app keeps running. Trying again starts that screen over from its arguments; screens below it and stored state are untouched. Dev builds show the same view with the message and where it happened in place of the friendly words.
- **Crash reports:** each report has the time, the screen, the message, and a trace with `file.twl:line` per frame. Android apps keep the last 64 KB in `files/twila/crashes.log` and log each one under the `TwilaCrash` tag; `twila crashes` prints them from the connected device (`--clear` forgets them).
- Panics inside Rust runtime code are bugs in Twila; they're caught at the FFI boundary and reported with full context.

## 6. The `twila` CLI

| Command | Does |
|---|---|
| `twila new <name> [--template T]` | New project in the standard layout, with tests, a `README.md`, an `AGENTS.md` (and a `CLAUDE.md` importing it) and a `.mcp.json`, from a starter template: `app` (default), `tabs`, `game`, `offline-first`, `auth`, `chat` (`--list` lists them); CI config comes later |
| `twila doctor` | Checks JDK, Android SDK/NDK, Xcode, Rust targets, signing; offers to fix each |
| `twila dev --android\|--ios\|--web <app.twl>` | Dev hosts + hot reload; `--ios --simulator` selects the iOS simulator |
| `twila check` | Type-check only (fast; what agents run in a loop) |
| `twila fmt` | The one formatter; no options |
| `twila fix [--all] [--json]` | Apply suggested fixes: `high` ones, and `medium` ones with `--all` |
| `twila test` / `twila test --ios` / `twila test --android` | Run UI tests headless, on an iPhone or simulator, or on Android |
| `twila run --headless` | Run the app with no screen, for tests and agents |
| `twila drive` | Control a running app (see 05-ai-native.md) |
| `twila build android\|ios` | Release build + size report |
| `twila explain E0204` | Long-form explanation |
| `twila docs [--llm]` | Open the docs, or print the full compact reference for AI |
| `twila bench` | Release build on the connected phone: launch, size, memory, frames (`bench/compare.sh` for the comparison) |
| `twila add <pkg>` | Add a package |
| `twila mcp` | Start the MCP server for AI tools |

This table includes planned commands. The [website CLI guide](../site/docs/docs/cli.md) separates commands available today from later work.

### Local APIs and device driving

`run` and `dev` accept `--api origin=url` to send requests to a local test server without changing the app source. For example, from the repository root:

```sh
twila dev --android examples/notes.twl --api https://api.example.com=http://localhost:8788
```

The Android dev host applies redirects before launching the first screen, including on a cold start, and configures `adb reverse` for localhost destinations. Redirects are applied before mock matching. Without a redirect, the companion `examples/notes.mocks.json` supplies the demo's successful response.

While Android or iOS dev mode is running, `twila drive` commands operate on the selected native app. Browser dev mode uses its preview session. Run driver commands from another terminal in the same directory. On a real iPhone, the dev host reaches the Mac over Wi-Fi; localhost API destinations are rewritten to the Mac's network address. The simulator shares the Mac's network. See the [Notes walkthrough](../examples/README.md#offline-first-notes) and [iOS host guide](../hosts/ios/README.md).

Dev hosts report a stamp of the sources they were built from, and `twila` compares it with its own. A host built from an older checkout or another branch gets a warning in `twila dev` that names the command to rebuild it (`hosts/ios/devhost/build.sh`, `hosts/android/devhost/build.sh`); `twila drive` and `twila test` refuse to drive it. `twila test --ios` and `--android` wait up to 3 minutes for the dev host to connect, with progress every 10 s, so a cold simulator or emulator isn't a failure.

### App metadata and release options

Both native builders read `[app]` in the project's `twila.toml` (beside `app/`, or beside a lone app file). Supported app keys are `name`, `id`, `version` and `icon`; `[android] compose = true` enables Compose for custom native views. Permission and package tables remain future work. `--id` overrides the configured application or bundle ID. The [app configuration guide](../site/docs/docs/app-configuration.md) describes defaults and icon requirements.

`twila build ios app.twl --simulator` needs no signing. Phone builds use `--team TEAMID` or `TWILA_TEAM`. `--store` selects App Store export, and `--upload` also sends the build to App Store Connect for TestFlight. The latter options need the account, signing and icon setup in the [iOS build guide](../site/docs/docs/ios.md). The command being implemented does not mean the roadmap's successful TestFlight-upload exit check has passed.

### Labelled tabs and native layout

Use `Tab(title, icon:)` inside `Tabs` to name a destination independently from its Screen title. iOS now uses its system tab bar controller and manages content beneath the floating bar; Android and web use mapped Material glyphs for the same SF Symbol names. Rebuild older phone dev hosts when adopting these renderer changes. See [Tabs and icons](../site/docs/docs/tabs-icons.md) and the [Bank walkthrough](../examples/bank/README.md).

### Native integration and view interactions

`twila build` now generates typed Swift and Kotlin contracts for the app's `extern` declarations, includes native sources from the app's `native/ios/` or `native/android/` folder, and registers implementations at startup. Standard dev hosts and previews use logged, mocked or empty results for app-specific calls. Built-in device APIs are implemented by the native hosts. See the [native guide](../site/docs/docs/native-modules.md).

Search, refresh, row actions, segmented selection, paging and keyboard modes are arguments of existing views (ADR-018). Tests name a screen's search field `Search` and use `refresh` and `swipe` operations for list behavior. Native CLI sessions accept `twila drive refresh` and `twila drive swipe ROW ACTION`; those two CLI operations are not currently handled by browser/headless sessions, though headless tests support them. See [platform interactions](../site/docs/docs/platform-interactions.md).

## 7. Editor support (Phase 7)

Language server (`twila lsp`, ADR-038) on the same incremental engine as the compiler:
- errors as you type (< 100 ms after a keystroke; `twila lsp --bench` measures it), exactly those `twila check` prints, with their fix-its as quick fixes
- completion that knows view arguments, members after `.`, enum cases after a leading `.`, state names and the standard modules
- hover docs, go to definition, rename, find references, an outline of each file
- formatting on save (`twila fmt`)
- later: theme tokens in completion, inline previews of colors and images

Extensions for VS Code (`editors/vscode`) and Zed (`editors/zed`, with a tree-sitter grammar in `editors/tree-sitter-twila`). Both start `twila lsp` and the debugger, `twila dap` (ADR-066): breakpoints, stepping, the call stack and a screen's state, in tests and the browser preview. JetBrains is left.

## 8. Docs that teach

The target for the alpha is:

- **Tour** (30 min): from `twila new` to an app on your phone
- **Guides:** lists, forms, networking, offline storage, navigation, games, publishing
- **Reference:** every view, every stdlib function, with runnable examples
- **Error index:** every `explain` page, searchable
- Every code sample in the docs is compiled in CI; a broken example fails the build.
