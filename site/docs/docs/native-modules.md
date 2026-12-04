---
title: "Native modules"
description: "Coming later: the native escape hatch."
lastUpdated: 1796342400000
prev: {"text": "Games", "link": "/docs/games"}
next: {"text": "Editor support", "link": "/docs/editor"}
---

# Native modules

<Badge type="warning" text="Coming later" />

Native modules are the planned escape hatch for platform APIs that the built-in library does not wrap. A `.kn` interface will describe operations implemented in Swift, Kotlin or Rust, with generated bindings connecting the two sides.

## Planned uses

Examples include haptics, camera access, notifications and a share sheet. An `extern module` declares callable operations; an `extern component` is intended to wrap a platform UI fragment, including a SwiftUI-only or Compose-only view.

The aim is to keep ordinary app code in Kente while giving a small, explicit boundary to platform-specific code. Async behavior, error types and thread ownership still need to be reflected at that boundary.

## Current boundary

The runtime already implements built-in library modules through host code. That internal mechanism is not yet a supported third-party native-module packaging workflow. Generated Swift/Kotlin bindings and the first public native modules remain Phase 6 tasks.

Use the [built-in views](/docs/built-in-views), [HTTP](/docs/http-json) and [app-private files](/docs/storage-files) for capabilities available today. If an app needs an unsupported platform API, check the roadmap before planning its implementation; do not assume a declaration in the language design is sufficient to generate a working integration.
