---
title: "Editor support"
description: "Coming later: a language server and VS Code."
lastUpdated: 1796342400000
prev: {"text": "Native modules", "link": "/docs/native-modules"}
next: {"text": "llms.txt", "link": "/docs/llms"}
---

# Editor support

<Badge type="warning" text="Coming later" />

A Kente language server and VS Code extension are planned. They will bring source diagnostics, quick fixes, completion, hover information, navigation, rename and formatting into the editor.

## Work with an editor today

Edit `.kn` files as text and keep a dev session running in a terminal. Saving triggers compilation and hot reload; source errors are reported by the CLI. Use `kente check app.kn` for a deliberate check and `kente fmt app.kn` to apply the formatter.

`kente fmt --check app.kn` checks formatting without rewriting the file. `kente explain CODE` expands a reported diagnostic. See [the CLI guide](/docs/cli) for current commands.

## Planned integration

The language server will provide diagnostics and code actions to compatible editors. The VS Code extension will supply highlighting, connect to that server and expose run/debug actions. Those are Phase 7 tasks, separate from the compiler and dev hosts that work now.

There is no published Kente extension to install from these docs yet. Use the current command-line workflow rather than assuming editor completion can validate syntax. [Tests](/docs/tests) and the [driver](/docs/drive) verify behavior after the source checks.
