---
title: "Using Kente with an agent"
description: "Check code, read errors and drive the app."
lastUpdated: 1796342400000
prev: {"text": "llms.txt", "link": "/docs/llms"}
next: {"text": "GitHub", "link": "/docs/github"}
---

# Using Kente with an agent

Give an agent the current docs, the repository rules and a concrete behavior to verify. The checker and driver provide structured feedback without relying only on screenshots.

## Read the project first

Start with `AGENTS.md`, `README.md` and the current roadmap. Use [llms.txt](/llms.txt) to find Markdown guides and the repository's language spec and examples to resolve syntax questions. Working examples take precedence when the spec and implementation differ.

Tell the agent which platform and app it should change. Coming-later features are not a supported implementation path simply because a design example appears in the spec.

## Check and explain errors

From the repository root:

```sh
kente check examples/notes.kn --json
kente explain E0302
kente fmt --check examples/notes.kn
kente test examples/notes.kn
```

JSON diagnostics identify the source location and error code so an agent can repair the relevant code and check again. `explain` supplies context for a diagnostic. Run it for the code actually reported rather than guessing at a language rule.

## Inspect behavior through the driver

Start `kente dev --web examples/notes.kn`, then use another terminal in the same directory:

```sh
kente drive tree
kente drive type "Write a note" "Buy kenkey"
kente drive tap "Save"
kente drive wait "All synced"
kente drive state
```

The tree exposes the available controls and text. State inspection helps distinguish an input problem from a rendering problem. Notes loads its companion mock, so this checks the interaction without requiring a live API. Use the [local API setup](/docs/dev-mode#use-a-local-api) to test a real failed request and recovery.

During `--android` or `--ios` dev mode the same commands target the selected native app. Inactive-tab controls are excluded from matching. See [Driving an app](/docs/drive) for selectors and timeouts.

## Verify the result on the target

Run `kente test --android examples/notes.kn` or `kente test --ios examples/notes.kn` after installing the appropriate dev host. Automated interaction does not replace checking native appearance and real networking on the target device.

`kente mcp` is **Coming later**. The workflow today uses the CLI, JSON diagnostics and driver commands directly. Do not confuse the website's generated Markdown index with a release-versioned compiler reference.
