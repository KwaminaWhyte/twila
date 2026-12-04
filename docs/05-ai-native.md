# 05 — AI-Native by Design

Goal: **an AI agent builds a working Kente app faster, cheaper and with fewer mistakes than in any other framework.** We measure it (section 7), not just claim it.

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

The complete reference below is planned for Phase 7:

- `kente docs --llm` prints the **complete reference**: syntax, every view, stdlib signatures, idioms and common mistakes. **Budget: ≤ 25,000 tokens.**
- Published as `llms.txt` on the website, versioned with each release
- Includes a "common mistakes" section built from the eval suite's real agent failures

**Available in the website source today:** the independent [VitePress site](../site/README.md) generates `site/public/llms.txt` and a Markdown export of every docs page during `npm run dev` or `npm run build`. That file is a documentation index, not the complete language specification. Incomplete reference material is tracked in [site/TODOS.md](../site/TODOS.md). The site is not deployed, and `kente docs --llm`, the token-budget check and release versioning remain open.

## 3. Machine-readable everything

- Every CLI command accepts `--json`
- Diagnostics carry fix-its with a `confidence` level (see 04-errors-and-dx.md)
- `kente check` is fast enough to run after every edit: **< 300 ms** incremental on a 10k-line project
- Stable error codes, so agents (and their prompts) can learn specific fixes

## 4. The driver: agents can see and use the app

A running Kente app (headless, emulator, simulator or real phone) can be controlled with `kente drive` or the MCP server:

`kente drive` is available today. Android and iOS dev modes control the selected app on the phone or simulator; browser dev mode shares its preview session with the driver. Tab labels can be tapped to switch tabs, and views in inactive tabs are excluded from matching. The MCP server remains planned. The operations below describe the target API; `kente drive help` lists commands currently implemented. Working workflows are documented in the [offline Notes example](../examples/README.md#offline-first-notes) and [iOS host guide](../hosts/ios/README.md).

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

The same API powers `kente test` UI tests. A test an agent writes is a test a human can run in CI. On a phone (`kente test --ios`, `--android`), `tap`, `enter`, `swipe` and `refresh` wait up to 3 s for their target, because the phone draws a frame or more after the app changes; headless runs act at once.

```kn
test "paying shows a receipt" {
  let shop = launch(Checkout(cart: [sampleProduct]))
  shop.tap("Pay with MoMo")
  shop.waitFor(text: "Paid ✓")
}
```

## 5. MCP server (`kente mcp`)

Tools exposed to Claude, Cursor, Codex and others:

`check` · `fix` · `build` · `run` · `drive.*` · `docs.search` · `explain` · `screenshot` · `bench`

An agent can then: write code → `check` → apply fixes → `run --headless` → `drive.tree` → `screenshot` → iterate. No Xcode dialogs, no simulator juggling.

## 6. Project conventions for agents

`kente new` creates an `AGENTS.md` (also linked as `CLAUDE.md`) in every project:
- how to run, check and test
- the project's screens and where state lives
- "always run `kente check --json` after edits; fix all errors before continuing"

## 7. Measuring it: the agent eval suite

`bench/agent-evals/`: **50 tasks** from "add a settings toggle" to "build an offline-first inventory app", with the same tasks written for React Native, Flutter, Nitro UI and Expo Exact.

| Metric | Target at alpha |
|---|---|
| Compiles on the first attempt | **≥ 90 %** |
| Task fully completed (UI tests pass) | **≥ 85 %** |
| Average fix-loop iterations | **≤ 2** |
| Tokens and dollar cost per task | **lowest of all frameworks tested** (video baseline: RN at $13 for the chat app) |

Run monthly. Every failure gets triaged: improve the error message, the docs, or the language.
