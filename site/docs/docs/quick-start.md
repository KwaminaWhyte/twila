---
title: "Quick start"
description: "Start with the tools available today."
lastUpdated: 1796342400000
prev: {"text": "Introduction", "link": "/docs/introduction"}
next: {"text": "Key ideas", "link": "/docs/key-ideas"}
---

# Quick start

There is no public release yet. The install script, Homebrew and `kente new` are coming later.

## Installation

<InstallCommand />

<!-- TODO: Add installation steps when the alpha is available. -->

## With a local compiler

If you already have a local compiler, save the supplied example as `counter.kn`.

```sh
kente doctor
kente check counter.kn
kente dev --web counter.kn
```

## On Android

Dev mode runs on a phone or emulator and supports hot reload.

```sh
kente dev --android counter.kn
```

<!-- TODO: Document source build and Android setup prerequisites. -->

## In the supplied example

<<< @/snippets/counter.kn
