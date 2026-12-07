---
title: "Using Kente with an agent"
description: "llms.txt, JSON diagnostics and driving the app."
lastUpdated: 1796601600000
prev: {"text":"Error index","link":"/docs/error-index"}
next: {"text":"Editor support","link":"/docs/editor"}
---

# Using Kente with an agent

Kente is built so an AI agent can write it, check it and use the result: the docs come as Markdown, diagnostics come as JSON, and `kente drive` lets the agent use the running app.

## 1. Give it the docs

[`/llms.txt`](/llms.txt) is an index of every docs page as plain Markdown, with no site navigation around it. Each page is also at its own `.md` address, such as `/docs/tutorial.md`, with code samples written out in full.

The index is a guide, not the complete language specification. For exact rules, point the agent at the repository's `docs/02-language.md` and `examples/`; when they disagree, the examples win. Also give it the repository's `AGENTS.md`, and tell it which app and platform to change.

## 2. Check, read, fix

From the repository root:

```sh
kente check examples/notes.kn --json
kente explain E0302
kente fmt --check examples/notes.kn
kente test examples/notes.kn
```

`--json` gives each diagnostic's code, place and message in a form a tool can read, so the agent can fix the code and check again. `kente explain` gives the long explanation for the code actually reported; it's better than guessing at a rule.

## 3. Use the running app

Start the app, then drive it from another terminal in the same folder:

```sh
kente dev --web examples/notes.kn
```

```sh
kente drive tree
kente drive type "Write a note" "Buy kenkey"
kente drive tap "Save"
kente drive wait "All synced"
kente drive state
```

`tree` shows every control and its text, so the agent doesn't need screenshots. `state` shows the screen's state, which tells an input problem from a display problem. The same commands reach a phone during `kente dev --android` or `--ios`. See [Driving an app](/docs/drive).

## 4. Check on the phone

`kente test --android examples/notes.kn` and `kente test --ios examples/notes.kn` run the tests on the phones, with their dev hosts installed. Automated checks don't replace looking at the app on a real phone.

## Coming later

`kente mcp`, an MCP server for agents, and `kente docs --llm`, a release-versioned reference in one file, are on the roadmap. Today the docs index is generated from this site and isn't tied to a compiler release.

<!-- TODO: Publish the complete language reference and release versioning policy. -->

**Next:** [Editor support](/docs/editor), coming later.
