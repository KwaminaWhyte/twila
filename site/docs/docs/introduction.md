---
title: "Introduction"
description: "Meet a language for native apps and games."
lastUpdated: 1796342400000
prev: {"text": "Documentation", "link": "/docs/"}
next: {"text": "Quick start", "link": "/docs/quick-start"}
---

# Introduction

%PRODUCT% is a language for building native mobile apps and games with one set of source files. Android and iOS controls use their platform implementations, while a browser preview helps you develop without a phone connected.

%STATUS% Native game rendering, audio and custom native modules are implemented on Android and iOS; see [Games](/docs/games) and [Native modules](/docs/native-modules) for setup and verification limits.

## Read your first app

<<< @/snippets/counter.kn

`app Counter` is the program's root. `state count = 0` creates a value the UI observes. The `view` describes a vertical column containing a label and a button.

The label interpolates the current count inside `{count}`. Activating the button runs its trailing block and increments that count. Kente updates the text that depends on the value. You do not find a label by ID and replace its contents yourself.

Layout arguments describe spacing and alignment. Platform controls supply interaction behavior. Android uses controls such as `TextView` and `RecyclerView`; iOS uses UIKit controls such as `UILabel`, `UIButton` and `UICollectionView`.

## Build beyond a counter

Use value types for data, enums for distinct UI states and bindings for editable controls. Fallible operations declare their error types, so the checker makes you handle expected failures. Async tasks belong to their screen and stop when that screen leaves.

Stored state keeps data on the device. The [Notes example](/examples#offline-first-notes) adds explicit server retries to local persistence, while [Checkout](/examples#checkout) demonstrates a request and success/failure UI.

## Choose where to begin

Follow [Quick start](/docs/quick-start) to build the current CLI from source and run Counter. Then read [Basics](/docs/basics), or use [Key ideas](/docs/key-ideas) as a map of the language's main concepts.

Performance figures on the website are goals unless linked to a recorded device result. Native builds are available in development; a public installer and alpha release are still coming later.
