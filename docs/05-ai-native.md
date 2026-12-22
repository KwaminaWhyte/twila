# 05 — AI-Native by Design

Goal: **an AI agent builds a working Twila app faster, cheaper and with fewer mistakes than in any other framework.** We measure it (section 7), not just claim it.

Everything here also helps humans. A language that's easy for a model to get right is easy for a beginner to get right.

## 1. Language choices that help models

| Choice | Why it helps an agent |
|---|---|
| Familiar syntax (Swift/Kotlin/TS-like) | The model's existing knowledge transfers; fewer invented-syntax mistakes |
| One way to do each thing | No choosing between 3 state libraries or 2 styling systems |
| Braces, not indentation | Edits and partial rewrites can't silently change meaning |
| Explicit types at boundaries | The model can read a signature and know exactly how to call it |
| One call rule (first arg positional, rest named) | No guessing argument order |
| No macros, no reflection, no implicit conversions | What you read is what runs |
| Typed errors (`!`) | The compiler lists every failure the agent must handle |
| Exhaustive `match` | Adding an enum case makes the compiler list every place to update |
| Non-configurable formatter | Every project looks the same, so diffs stay small and patterns are learnable |
| Small keyword set (~40) | The whole language fits in a model's working context |

## 2. A spec that fits in context

- `twila docs --llm` prints the **complete reference**: the working rules and common mistakes, the language (docs/02), every view and std signature (std/core.twl), the CLI's help and every error code. It's put together from those sources, so it can't drift from them. **Budget: ≤ 25,000 tokens**, kept by a test (bytes / 4; about 24k today).
- `twila docs --llm --out DIR` writes it as `DIR/llms-full.txt`, with an `llms.txt` index beside it (llmstxt.org), for the website. The reference says which `twila` version it's for.
- The "common mistakes" section is written from the diagnostics agents hit most; the eval suite (section 7) grows it from real agent failures (names in tests, standard `use`s and `for` loops came from its first run).

The [VitePress site](../site/README.md) also generates `site/public/llms.txt` and a Markdown export of every docs page during `npm run dev` or `npm run build`. That file is an index of the guides; publishing `twila docs --llm` beside it with each release is still open (Phase 9).

## 3. Machine-readable everything

- Every CLI command accepts `--json`
- Diagnostics carry fix-its with a `confidence` level (see 04-errors-and-dx.md)
- `twila check` is fast enough to run after every edit: **< 300 ms** incremental on a 10k-line project
- Stable error codes, so agents (and their prompts) can learn specific fixes

## 4. The driver: agents can see and use the app

A running Twila app (headless, emulator, simulator or real phone) can be controlled with `twila drive` or the MCP server:

`twila drive` and `twila mcp` are available. Android and iOS dev modes control the selected app on the phone or simulator; browser dev mode shares its preview session with the driver. Tab labels can be tapped to switch tabs, and views in inactive tabs are excluded from matching. The operations below describe the target API; `twila drive help` lists the commands implemented (`launch` is `twila drive launch`, `screenshot` is the MCP tool, `reload` happens on save). Working workflows are documented in the [offline Notes example](../examples/README.md#offline-first-notes) and [iOS host guide](../hosts/ios/README.md).

| Operation | Example |
|---|---|
| `launch` | start the app, optionally at a screen with params |
| `tree` | semantic UI tree with stable IDs, text, roles, state values |
| `tap` | `tap "Pay with MoMo"` or `tap #pay-button` |
| `type` | `type #email "ama@example.com"` |
| `scroll` | `scroll #messages to: top` |
| `wait` | `wait until text "Paid ✓" timeout 5s` |
| `screenshot` | PNG of the current screen |
| `state` | read any screen's `state` values |
| `logs` | runtime logs and errors since the last call |
| `reload` | hot reload after code changes |

The same API powers `twila test` UI tests. A test an agent writes is a test a human can run in CI. On a phone (`twila test --ios`, `--android`), `tap`, `enter`, `swipe` and `refresh` wait up to 3 s for their target, because the phone draws a frame or more after the app changes; headless runs act at once.

```twl
test "paying shows a receipt" {
  let shop = launch(Checkout(cart: [sampleProduct]))
  shop.tap("Pay with MoMo")
  shop.waitFor(text: "Paid ✓")
}
```

## 5. MCP server (`twila mcp`)

`twila mcp` is an MCP server over stdio (JSON-RPC 2.0, protocol 2025-06-18; ADR-039). Add it to Claude Code with `claude mcp add twila -- twila mcp`, or to any client as the command `twila` with the argument `mcp`, started in the app's folder. Its tools run the same code as the CLI, so they give what the commands print:

| Tool | Does | CLI |
|---|---|---|
| `check` | diagnostics as JSON, with fixes | `twila check --json` |
| `fix` | applies the `high` fixes (`all`: `medium` too), then checks | `twila fix --json` |
| `build` | a release build for Android or iOS | `twila build` |
| `run` | starts the app headless (default) and gives its view tree; `headless: false` starts `twila dev` on a phone, the simulator or the browser | `twila drive launch`, `twila dev` |
| `drive_*` | one tool per `twila drive` command: `drive_tree`, `drive_tap`, `drive_type`, `drive_wait`, `drive_sees`, `drive_back`, `drive_swipe`, `drive_state`, `drive_logs` and the rest | `twila drive` |
| `docs_search` | the best few sections of docs/02 and the website's guides, with their headings | |
| `explain` | an error code's long explanation | `twila explain` |
| `screenshot` | a PNG of the Android phone or emulator, or the iOS simulator, as MCP image content; headless and browser sessions say to use `drive_tree` | |
| `bench` | times `check`, the build and the headless first screen; device benchmarks are `twila bench` in a terminal | |

Tool names use `_` where this doc first wrote `drive.*` and `docs.search`: model APIs only take letters, digits, `_` and `-` in tool names. The drive tools reach the session `.twila/drive-port` names, so they drive an app the server started or one a person started with `twila dev`. When the server ends it stops the sessions it started.

An agent can then: write code → `check` → `fix` → `run` → `drive_tree` → `drive_tap` → `screenshot` on the simulator → iterate. No Xcode dialogs, no simulator juggling.

## 6. Project conventions for agents

`twila new <name>` creates an app (two screens, a shared component, shared state, tests; `--template tabs`, `game`, `offline-first`, `auth` or `chat` starts from a bigger one) laid out the way every Twila app is (`app.twl` at the root; `screens/`, `components/`, `model.twl`, `api.twl`, `assets/`, `mocks/`, `locales/` as they're needed). With it come a `README.md` for people, a `.mcp.json` that registers `twila mcp` so agents get its tools, and an `AGENTS.md` with a `CLAUDE.md` that imports it (`@AGENTS.md`, which works where symlinks don't):
- that Twila isn't in a model's training data, so read `twila docs --llm` (or search it with the MCP `docs_search` tool) before writing any
- how to run, check and test
- the project's screens and where state lives, and the standard layout to keep to
- "always run `twila check --json` after edits; fix all errors before continuing"

## 7. Measuring it: the agent eval suite

[`evals/`](../evals/README.md): **50 tasks**, each a request a developer might make ("a tip calculator", "a list from this API with loading and error states", "this file won't check, here's the error"), written in plain words so the same request can go to React Native and Flutter too. `scripts/eval.sh` gives each one to an agent (`claude -p`, the model a flag) in a fresh `twila new` project, with only the request and the project's `AGENTS.md`: no examples, no website, the shell only for `twila`. Then it grades the result with hidden `test` blocks that launch the screens the request named and tap, type and read them, plus `twila check`. A wrapper around `twila` logs every call, so the runner knows whether the first code the agent tried to build compiled.

| Metric | Target at alpha | claude-haiku-5-5, 8 Dec 2026 | 22 Dec 2026, three runs |
|---|---|---|---|
| Compiles on the first attempt | **≥ 90 %** | 62 % before the fixes below; 74 % and 68 % in two runs after | 94 %, 84 %, 84 % (131 of 150, 87 %): not met yet |
| Task fully completed (UI tests pass) | **≥ 85 %** | 98 %; 100 % in both runs after | 94 %, 98 %, 100 % |
| Average fix-loop iterations | **≤ 2** | 0.4 to 0.5 | 0.1 to 0.2 |
| Tokens and dollar cost per task | **lowest of all frameworks tested** (video baseline: RN at $13 for the chat app) | about $0.025 a task, 30 turns, 80 s | $0.024 a task, 25 turns, 67 s: not met, see below |

A sample of 10 tasks with claude-sonnet-5-5 (after the fixes): 80 % first try, 100 % done, $0.33 a task. Two runs of the same model differ by several points, so read a change of less than about 10 points as noise. The raw JSON, the agent's code for each task, and a table per run are in `evals/results/`.

What the first run taught, fixed in the compiler and docs:

- `let screen = launch(Home())` in a test (6 of the 19 first failures): one error with a fix that renames it and its uses, where there was one error per line; the reference's tests use a plain name.
- A missing `use http` also said each `catch` wasn't needed; now it's one error.
- `var` in a screen says to use `state`, and points at the word, not the line before. It has a fix.
- An app named like a screen it imports gets a fix to rename the app, not a fix that names the screen twice.
- `use "./about.twl"`, `../` paths, two statements joined by `;`: each now has a fix (these came from the fix-the-error tasks).
- An error in a file the app no longer uses says so: agents that rewrite `model.twl` leave the sample screens asking for `Item`.

The same model on the 38 tasks every framework can run (22 Dec 2026):

| | Compiles first try | Cost a task | Turns | Time |
|---|---|---|---|---|
| React Native (Expo) | 97 % | $0.012 | 21 | 63 s |
| Flutter | 92 % | $0.012 | 19 | 81 s |
| Twila, first two runs | 92 %, 84 % | $0.027 | 25 | 70 s |

One run each for React Native and Flutter, checked only for compiling. Twila's answers must also pass hidden UI tests. Twila costs about twice as much; the likely reason is the 100 KB reference an agent reads first, where it knows the others from training. That isn't measured.

Between the three Twila runs the compiler and the reference changed a little, so they aren't exact repeats. A leftover sample file nothing uses is a warning since 22 Dec, not an error, which also lifts first try against the 8 Dec runs. Still open: lowercase `phone` and `float` as modules, a missing `use http`, later arguments without their names, and comparing an optional. Nitro UI and Exact aren't wired.

Run it after a change to the errors or `twila docs --llm`, and before a release. Every failure gets triaged: improve the error message, the docs, or the language.
