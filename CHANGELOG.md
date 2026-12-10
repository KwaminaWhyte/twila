# Changelog

Every release of Twila, newest first. During the alpha a release may change the language; each change that can break your code is listed under **Breaking**.

## 0.1.0-alpha.2 (2026-12-10)

Upgrade with `brew upgrade twila`, or run the install script again.

### Language

- **Loops with two names:** `for i, item in items { }` gives each place and item; `for key, value in map { }` walks a map. `for _ in 1...3 { }` when you don't need the name.
- **`if let` with a pattern:** `if let .loaded(user) = state { }` checks one case without a whole `match`.
- **`throw`:** `throw .taken` fails a function with your own error, in any function marked `! YourError`.
- **List functions:** `min(by:)`, `max(by:)`, `indexOf`, `flatMap`, `reduce`, `unique`, `toSet`, and `Set.toList()`.
- `expect` and `==` work with `none`, `[]` and `.case` on either side.
- `Notifications.schedule` takes `every: .hour`, `.day` or `.week`.

### Tools

- `twila dev`: a save that doesn't build shows its error in a small box at the bottom of the app. Show expands it; Dismiss hides it, unless the error stops the app.
- An app that crashes shows Something went wrong, with Try again and Go back.
- Every command has `--help`, and `twila help <command>` says the same. A mistyped command or flag gets a did-you-mean.
- Errors name Twila's way for dozens of habits from other languages (`raise`, `for (i, x)`, `fold`, `maxBy`, `||` as a fallback and more), most with a fix.
- A test tap that finds nothing lists what's on screen to tap.
- Hover in the editor shows a declaration's type.
- `twila mcp` names a mistyped tool or argument instead of ignoring it.

### Apps

- Charts on phones draw a base line, and say No data yet when empty.
- Screen readers announce error and warning banners.
- `Progress(label:)` and `Widget(title:, description:)` are translated.
- The web preview has dark mode colors.
- Fixed: `Set.remove` crashed; an empty list's `Money` sum; `Money` compared with `<`; an Android title sliding under a bar button.
- New examples: gallery, habit tracker and quiz.

### Breaking

None.

## 0.1.0-alpha.1 (2026-12-09)

The first alpha. Twila is one language for native Android and iOS apps and games. It's built for most of the world's phones: cheap ones with little RAM, on networks that come and go, where data costs real money.

This is an alpha for people who like to build early and tell us what broke.

### Install

On macOS (Apple silicon or Intel) or Linux (x86_64 or arm64):

```sh
brew install kwaminawhyte/twila/twila
```

or

```sh
curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh
```

Tarballs and `SHA256SUMS` are on the [release page](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.1). Windows isn't supported; use WSL.

### What you can do

- **Write an app in `.twl` files** and see it as real native views: UIKit on iPhone, Android Views on Android. No JavaScript, no WebView.
- **Run it everywhere while you work.** `twila dev --web`, `--android` and `--ios` with hot reload that keeps state. `twila run --headless` for a screen-less run.
- **Test it like a person would.** `test` blocks tap, type and swipe on a headless host in milliseconds, and `twila test --android` and `--ios` run the same tests on phones. `twila drive` drives a running app from the shell.
- **Build for the stores.** `twila build android` makes APKs per ABI or an App Bundle with a size report. `twila build ios` makes a signed `.ipa`, with App Store export and upload.
- **Talk to the world, offline first.** HTTP clients with retries and token refresh, uploads and downloads, sockets and server-sent events that reconnect, writes queued while offline, cached answers, `stored state` and `stored entity` records in SQLite with migrations.
- **Use the phone.** Location and geofences, photo and document pickers, the camera, QR scanning, audio, push notifications, background refresh, the clipboard, contacts, the calendar, haptics, sharing, biometrics, secure storage, sign-in with Apple, Google or any OpenID Connect provider, in-app purchases, card payments, Apple Pay and Google Pay, eSIMs, home screen widgets and Live Activities.
- **Make games.** A `game` with sprites, shapes, particles, timers, touch and tilt on a GPU canvas, in the same language and the same app as your screens.
- **Ship and keep shipping.** Environments and build-time secrets, crash reports that point at `.twl` lines, analytics and feature-flag hooks, a package manager with `twila.lock`, and signed over-the-air updates with channels, rollouts and rollback.
- **Read errors that teach.** Every error has a code, says what happened and how to fix it, and most offer a fix: `twila fix` applies them, `twila explain E0204` explains one. Errors know words from SwiftUI, Compose, Flutter, React and TypeScript and say Twila's way.
- **Work with an AI agent.** `twila mcp` (an MCP server with 48 tools), `twila docs --llm` (the whole reference in about 21,000 tokens), `twila check --json`, and `twila new`, which writes an app with an `AGENTS.md`.
- **Edit with help.** `twila lsp` and a VS Code extension: errors as you type, quick fixes, completion, hover, go to definition, rename and formatting.

### What isn't done

- **Benchmarks are partial.** The chat benchmark has run on a Galaxy S24 and an iPhone 17. The full comparison against React Native, Flutter and the rest, on a low-end phone, is in [bench/results/scorecard.md](bench/results/scorecard.md) as it lands. Treat the README's numbers as goals until the scorecard says otherwise.
- **Some exit checks still need a phone run:** the Pixel 8a run for Phase 4, a TestFlight upload, the game performance run on a low-end phone, and widget screenshots on a home screen.
- **No debugger** in VS Code yet. `twila crashes` reads Android phones only; iPhone crash reports come through `on crash` or Xcode.
- **One template.** `twila new` writes one two-screen app; templates for tabs, games, offline-first, auth and chat come later.
- **Release signing on Android is by hand.** `twila build android` signs with a debug key; sign with your own key before uploading (see the Android guide).
- **The agent eval suite** that measures how often an agent's first try compiles isn't published yet.

### Licence

Twila is dual-licensed under MIT OR Apache-2.0.

### Breaking

- The project was called Kente. It's now Twila (ADR-053): files are `.twl`, the CLI is `twila`, the manifest is `twila.toml`. Rename `.kn` files to `.twl` and `kente.toml` to `twila.toml`.
