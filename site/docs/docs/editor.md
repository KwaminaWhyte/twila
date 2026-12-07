---
title: "Editor support"
description: "Coming later: a language server and a VS Code extension."
lastUpdated: 1796601600000
prev: {"text":"Using Kente with an agent","link":"/docs/agents"}
next: {"text":"Contributing","link":"/docs/contributing"}
---

# Editor support

<Badge type="warning" text="Coming later" />

A language server and a VS Code extension are planned, to bring diagnostics, fixes, completion, hover, go to definition, rename and formatting into your editor. There's nothing to install yet.

## Until then

Edit `.kn` files in any editor and keep `kente dev` running in a terminal: every save is checked, and errors show there. Use these when you want them:

```sh
kente check app.kn
kente fmt app.kn
kente explain E0204
```

See [The kente CLI](/docs/cli) for the rest.

## What's planned

The language server will give any compatible editor Kente's diagnostics and fixes. The VS Code extension will add highlighting, connect to the server and add run and debug buttons. Both are Phase 7 on the [roadmap](%GITHUB%/blob/main/docs/07-roadmap.md).

**Next:** help build Kente: [Contributing](/docs/contributing).
