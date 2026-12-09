# Twila

> **One language for native mobile apps and games.** Beautiful to write, kind when you make mistakes, built for AI agents, and fast on a cheap Android phone.

*The name comes from twill, a woven fabric: views and game scenes woven from the same threads. Files use the `.twl` extension. The CLI is `twila`. The site is [twila.dev](https://twila.dev).*

Twila is for everyone. It's built for most of the world's phones: cheap ones with little RAM, on networks that come and go, where data costs real money.

```twl
app Counter {
  state count = 0

  view {
    Column(gap: 16, align: .center) {
      Text("Tapped {count} times", style: .title)
      Button("Tap me") { count += 1 }
    }
  }
}
```

That code becomes a real `UILabel`/`UIButton` on iPhone and a real `TextView`/`MaterialButton` on Android. It's compiled ahead of time to native machine code. There's no JavaScript, no virtual DOM and no WebView.

## Install

On macOS or Linux, no Rust needed:

```sh
curl -fsSL https://twila.dev/install.sh | sh
```

It puts `twila` in `~/.twila/bin` and adds that to your `PATH`. Pin a release with `sh -s -- --version 0.1.0-alpha.1`. Or use Homebrew:

```sh
brew install kwaminawhyte/twila/twila
```

Then `twila new hello && cd hello && twila dev --web`. A release carries the dev hosts for the iOS simulator and Android, so `twila dev --ios --simulator` and `twila dev --android` install them for you. Release builds (`twila build ios|android`) still need Rust: run `twila doctor`.

From source, with Rust 1.88 or newer: `cargo install --locked --path crates/twila-cli`. Releases are cut by `scripts/release.sh` and `.github/workflows/release.yml`; the [install page](site/docs/docs/install.md) has the details.

---

## What "done" means

Twila is **done end-to-end** when a developer (or an AI agent) can:

1. `twila new shop` → `twila dev` and see the app on a real phone in under 60 seconds
2. Build screens with **real native UI** and a **game scene** in the same language
3. Call an API, store data offline, and handle every error the compiler points out
4. `twila build android` / `twila build ios` → a release build ready for the Play Store and App Store
5. Beat React Native, Nitro UI, Expo Exact, Flutter and KMP on our public benchmark (launch, size, memory, CPU, scrolling, cost-for-agents-to-build)

## How to read this plan

| # | Document | What it settles |
|---|----------|-----------------|
| 1 | [docs/01-vision.md](docs/01-vision.md) | Why Twila exists, who it's for, principles, what we beat and how |
| 2 | [docs/02-language.md](docs/02-language.md) | The language: syntax, types, errors, async, UI, games |
| 3 | [docs/03-architecture.md](docs/03-architecture.md) | Compiler, runtime, native hosts, threading, builds, repo layout |
| 4 | [docs/04-errors-and-dx.md](docs/04-errors-and-dx.md) | Error messages, CLI, hot reload, editor tooling |
| 5 | [docs/05-ai-native.md](docs/05-ai-native.md) | What makes Twila the best language for AI agents |
| 6 | [docs/06-performance-and-reliability.md](docs/06-performance-and-reliability.md) | Budgets, benchmark method, reliability guarantees, testing |
| 7 | [docs/07-roadmap.md](docs/07-roadmap.md) | **The plan we follow**: phases, tasks, exit criteria |
| 8 | [docs/08-decisions.md](docs/08-decisions.md) | Architecture decision records (ADRs) |
| 9 | [docs/09-risks.md](docs/09-risks.md) | Risks, mitigations, go/no-go checkpoints |
| - | [examples/](examples/) | Target programs the language must compile exactly as written |
| - | [showcase/](showcase/README.md) | Three finished apps for Google Play (notes, a game, a checkout demo): ready to upload, not on the store yet |
| - | [site/README.md](site/README.md) | Website and docs: local development, content, configuration and deployment |
| - | [AGENTS.md](AGENTS.md) | Rules for any AI agent working in this repo |

## Current status

- **Phase:** 4 (Real apps on Android). Phases 1 to 3 are done: apps run natively on Android (`twila dev --android` with hot reload, `twila build android` for release APKs and AABs), in the browser (`twila dev --web`) and headless (`twila run --headless`, `twila drive`, `twila test`). Phase 4 has its features in, its benchmark app (`bench/chat.twl`) and two of its three exit checks and the offline sync demo passed on a Galaxy S24; only the Pixel 8a run is left. Phase 5 (iOS) has started: apps run on an iPhone or the iOS simulator with `twila dev --ios`, and `twila build ios` makes a signed `.ipa`. On an iPhone 17 the chat benchmark meets the size, memory, CPU and scrolling targets (no blank rows, the first message in 3-4 s by hand); launch is 140 ms against a plain app's 113 ms (bench/results/2026-12-04-iphone-17.md). The examples' UI tests pass on the iPhone with `twila test --ios`. Phase 7 (tooling and AI) has its tools in: the language server, the VS Code extension, `twila mcp`, `twila docs --llm`, `twila fix` and `twila new`; the agent eval suite is still to do. Non-engineering Phase 0 tasks are still open. See [docs/07-roadmap.md](docs/07-roadmap.md)
- **Started:** 3 Dec 2026
- **Capability track:** C1 (navigation and presentation) is done, including an optional stack per tab. C2 (motion and gestures) is done, including shared views that fly between screens (`shared:`) and `Lottie` playback (ADR-031). C3 (UI completeness) is done: layout, styling, responsive layout, media views, `Map` (ADR-021), forms, accessibility and localization (translations keyed by the text as written, plurals, right-to-left, `twila i18n extract`, ADR-024). C4 (data, network, auth) is done: HTTP clients with retries and a token refresh, uploads and downloads (ADR-022), `secure stored state` with Face ID and fingerprint unlock (ADR-023), sockets and server-sent events that reconnect, `device.online()`, writes queued offline, cached answers with stale-while-revalidate and clock control in tests (ADR-026), `stored entity` records in SQLite with indexes and migrations (ADR-027), [sign-in](site/docs/docs/sign-in.md) with Google, Sign in with Apple on iPhone and any OpenID Connect provider, through the system browser with PKCE (`Auth.signIn`, `[auth.<name>]` in twila.toml, `willSignIn` in tests and `twila drive`, ADR-033), and background refresh (`on backgroundRefresh`, `[background] refresh`, ADR-034). C5 (device and platform services) has one permissions model with reasons in twila.toml, the clipboard, opening links and other apps, calls and texts, and the store's review prompt, all testable with `handedOff()` (ADR-025); location once and as it moves (`Location.current()`, `on location`), photo and document pickers and filming, QR and barcode scanning with `Link.parse`, and audio playback and recording, stood in for in tests with `setLocation`, `willPick` and `willScan` (ADR-032); push notifications through APNs and FCM (`on pushToken`, `on push(message)`, a tap that opens its link through `on open`, `app.push(...)` in tests, ADR-034); [in-app purchases and subscriptions](site/docs/docs/purchases.md) through StoreKit 2 and Google Play Billing (`Store.products`, `buy`, `entitlements`, `restore`, `on purchase(t)` for ones that complete later, a receipt for the app's server to check), the system's contact picker and calendar editor with no permission (`Contacts.pick`, `Calendar.add`), stood in for in tests and `twila drive` with `willBuy`, `completePurchase` and `willPickContact` (ADR-036); and geofencing and location in the background (`Location.watch(Region(...))`, `on region(crossing)` with the app closed too, `Permissions.ask(.locationAlways)`, `[background] location = true`, ADR-037). C5's features are all in. C6 (packages, release, operations) has environments and build-time secrets (ADR-028), crash reports with `.twl` lines and a log (ADR-029), analytics and feature-flag hooks (ADR-030), the icon and splash screen from one image, a package manager (`twila add`, `twila install`, `use "charts" { X }`, twila.lock, packages from git, a folder or a git-hosted index, with native Swift and Kotlin), and signed over-the-air updates on any static host with channels, staged rollouts and rollback (`twila publish-update`, `twila updates`, ADR-035). All C6 features are in; its exit checks on both phones are still open. See [docs/plans/capabilities.html](docs/plans/capabilities.html) and the roadmap
- **Next milestone:** Phase 5, iOS (see the roadmap)

[Offline-first Notes](examples/notes.twl): notes are saved on the device, survive a restart and upload when the server is available again. The [example guide](examples/README.md#offline-first-notes) explains how to run it with mocks or a local server. The [S24 demo record](bench/results/2026-12-04-phase4-exit.md#demo-offline-first-app-syncs-on-reconnect) documents the device run; it does not replace the pending Pixel 8a check.

Both native builders now read app metadata from [`twila.toml`](site/docs/docs/app-configuration.md). iOS supports development-signed builds, App Store export with `--store` and upload tooling with `--upload`; the successful TestFlight-upload exit check is still open. See the [iOS build guide](site/docs/docs/ios.md) for signing and account prerequisites.

The platform hosts also implement native game canvases and sound, [custom Swift/Kotlin modules and views](site/docs/docs/native-modules.md), and [search, refresh, row actions, paging and keyboard options](site/docs/docs/platform-interactions.md). Built-in [device APIs](site/docs/docs/device-apis.md) cover haptics, sharing text, files and pictures of a view (`Share.image`), camera and local notifications. Built-in views also draw [articles from HTML](site/docs/docs/rich-text.md) (`RichText`, ADR-040), lists that [load more at the end](site/docs/docs/lists.md#load-more-at-the-end) (`List(items, more:)`, ADR-041), and [charts, rings and QR codes](site/docs/docs/charts.md) (`Chart`, `Progress(style: .ring)`, `QRCode`, ADR-042). Apps take [card payments](site/docs/docs/payments.md) on a provider's hosted page or with Apple Pay and Google Pay (`Browser.checkout`, `Pay.request`, `[pay]` in twila.toml, ADR-043), install [travel eSIMs](site/docs/docs/esim.md) and follow trips with `Location.watchVisits` and `on visit` (ADR-044), and show [home screen widgets and Live Activities](site/docs/docs/widgets.md) written as a `widget` component, drawn by the app with `Widgets.update` and `LiveActivity.start`, with the WidgetKit extension and App Group or the Android receivers added by `twila build` (ADR-045). The [Ridge Bank example](examples/bank/README.md) now demonstrates labelled tabs, mapped icons, a built-in spending chart with a budget ring, QR codes to be paid into, a Travel screen with an eSIM, a balance widget on the home screen and a transfer Live Activity on the lock screen, "Continue with Apple" and "Continue with Google" on its sign-in screen, a Ridge Premium subscription bought in the app, recipients chosen from the phone's contacts, and bill reminders added to the calendar. Phase 6's low-end game-performance check remains open.

## Editor and agent tools

- **`twila lsp`**, the language server (ADR-038): the errors `twila check` prints as you type, quick fixes, completion, hover, go to definition, references, rename, formatting and an outline. `twila lsp --bench` times errors after a keystroke on a 10,314-line project: a median of 15 ms against a 100 ms budget.
- **The VS Code extension** in [editors/vscode](editors/vscode/README.md): a grammar, the language server, and Run, Test and Check buttons. Build and install it from that folder; settings include `twila.path` and `twila.run.target`. No debugger yet.
- **`twila mcp`**, an MCP server over stdio (ADR-039) with 48 tools: `check`, `fix`, `build`, `run`, one `drive_` tool per `twila drive` command, `docs_search`, `explain`, `screenshot` and `bench`. Add it to Claude Code with `claude mcp add twila -- twila mcp`.
- **`twila fix [--all] [--json]`** applies the fixes `check` suggests. **`twila new <name> [--template T]`** writes an app with tests in the standard layout from a starter template (`app`, `tabs`, `game`, `offline-first`, `auth`, `chat`), a README, an `AGENTS.md`, a `CLAUDE.md` that imports it and a `.mcp.json` that registers `twila mcp`. **`twila docs --llm`** prints the whole reference for agents in one file, about 21,000 tokens; `--out DIR` writes `llms-full.txt` and `llms.txt`.

The site covers them in [Editor support](site/docs/docs/editor.md), [Using Twila with an agent](site/docs/docs/agents.md) and [The MCP server](site/docs/docs/mcp.md).

## Website and documentation

The landing page and documentation live in [`site/`](site/README.md), an independent VitePress project. To run them locally with Node.js 22.12 or newer:

```sh
cd site
npm install
npm run dev
```

Run `npm run check` in `site/` to type-check and build. The static output is `site/.vitepress/dist`; deployment instructions are in the [site README](site/README.md).

The site is not published yet and there is no public compiler release. It will live at [twila.dev](https://twila.dev). The few pages still waiting on a phone run or a screenshot are listed in [site/notes/todos.md](site/notes/todos.md) (`npm run report:todos` regenerates it). The generated `llms.txt` links to Markdown exports of the pages, and to `llms-full.txt` from `twila docs --llm` when the site is built next to a `twila` binary. Install it with `curl -fsSL https://twila.dev/install.sh | sh` once the first release is out (see the Install page), or build it from source.

## Alpha

Twila is in alpha. Start with [CHANGELOG.md](CHANGELOG.md), then tell us how it went with the [alpha feedback form](.github/ISSUE_TEMPLATE/alpha-feedback.yml). [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and send a change, and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) is how we treat each other.

## North-star numbers

| Metric | Best in the Nitro UI vs Exact vs RN video | Twila target |
|---|---|---|
| Time to content, iPhone | 112 ms (Nitro UI) | **≤ 90 ms** |
| Time to content, Pixel 8a | 83 ms (Exact) | **≤ 70 ms** |
| Chat app size, iPhone / Android | 26 MB / 27 MB | **≤ 15 MB / ≤ 12 MB** |
| Memory after 60 s, iPhone / Pixel | 22 MB / 141 MB (Exact) | **≤ 20 MB / ≤ 110 MB** |
| Idle CPU, iPhone | 1.5 % (Nitro UI) | **≤ 1.5 %** |
| Blank rows while scrolling | some in RN | **zero, always** |
| Robot fling stress test | only Exact reached the top every run | **reach the top every run** |
| Cost for an agent to build the app | $13 (React Native) | **lowest of all** |

Full method in [docs/06-performance-and-reliability.md](docs/06-performance-and-reliability.md).

**Where we are (8 Dec 2026, emulator and simulator only, not phones):** the [scorecard](bench/results/scorecard.md) builds the same counter, 10,000-row list and chat apps in Twila, React Native (Expo) and Flutter. Twila's apps are the smallest (3.9 MiB APK against 14-19.5 MiB), show their content first (142-162 ms on the Android emulator against 179-212 ms) and use the least memory (22-28 MiB against 46-78 MiB). Twila is behind on smooth flinging on Android (2.7-4.8 % late frames against 0 % for both), which is a Phase 8 perf task. Real phone numbers are still to come; rerun it with `bench/compare.sh`.

## Licence

Twila is dual-licensed under either of

- the MIT licence ([LICENSE-MIT](LICENSE-MIT)), or
- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)),

at your option. Unless you say otherwise, any contribution you send for inclusion in Twila, as defined in the Apache-2.0 licence, is dual-licensed as above, with no extra terms or conditions.
