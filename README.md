# Twila

**One language for native mobile apps and games.** You write `.twl` files; Twila turns them into real iOS and Android apps with the phone's own buttons, lists and text fields. No JavaScript, no WebView.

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

On an iPhone that `Button` is a `UIButton`; on Android it's a `MaterialButton`.

**[Docs and tutorial](https://twila-lang.vercel.app)** · [Demo video](docs/launch/demo.mp4) · [Examples](examples/) · [Discussions](https://github.com/KwaminaWhyte/twila/discussions)

> **Status: alpha (0.1.0-alpha.10, 25 Dec 2026).** It works, it has tests, and real apps are built with it, but expect rough edges and breaking changes. Please [tell us what broke](.github/ISSUE_TEMPLATE/alpha-feedback.yml).

## Install

macOS or Linux:

```sh
brew install kwaminawhyte/twila/twila
```

or

```sh
curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh
```

The script installs into `~/.twila/bin` and adds it to your `PATH`. Check it with `twila --version`. Windows isn't supported yet.

## Your first app

```sh
twila new hello
cd hello
twila dev --web      # opens a preview in the browser; edits show on save
twila test           # runs the app's tests, no phone needed
```

Then on a phone:

| Run on | Command | You need |
|---|---|---|
| Browser | `twila dev --web` | nothing else |
| Android phone or emulator | `twila dev --android` | `adb` (Android SDK platform tools) |
| iOS simulator | `twila dev --ios --simulator` | a Mac with Xcode |
| iPhone | `twila dev --ios` | a Mac with Xcode, the phone on the same Wi-Fi |
| A window on a Mac (experimental) | `twila dev --mac` | a Mac with Xcode, and Twila's source: `bash hosts/ios/devhost/build.sh --mac` first |

The release download includes the dev apps for the simulator and Android, so edits show on the phone as you save. `twila doctor` tells you what's missing.

Store builds: `twila build android --release` makes a signed `.aab`, and `twila build ios --store` makes an `.ipa` for App Store Connect. These also need Rust, the Android NDK or Xcode; `twila doctor` lists them.

Starter templates: `twila new shop --template tabs` (also `app`, `game`, `offline-first`, `auth`, `chat`).

## What's in it

- **Native UI:** stacks, tabs, sheets, lists that scroll smoothly, forms, maps, charts, rich text, widgets and Live Activities.
- **Games** in the same language: a `scene` with sprites, touch, tilt and sound ([examples/dodge.twl](examples/dodge.twl)).
- **Data:** HTTP with retries, offline queues, caching, SQLite records with migrations, secure storage, sockets.
- **Drawing and gestures:** a pen line from a finger, stickers that drag, pinch and turn at once, pictures cut out of their background.
- **Phone features:** camera (the phone's, or inside your own screen), location and geofences, push notifications, payments (Apple Pay, Google Pay, hosted card pages), in-app purchases, sign-in with Apple, Google or any OpenID provider, contacts, the phone's calendar, Bluetooth Low Energy, haptics, sharing.
- **Tests that tap the app:** `test` blocks launch a screen, tap, type and check what shows. They run headless in milliseconds, and the same tests run on a real phone with `twila test --android` or `--ios`.
- **Errors that say what to do:** every error has a code, a plain explanation (`twila explain E0702`) and usually a fix (`twila fix`).
- **Packages, over-the-air updates, crash reports, environments and secrets.**

## Built for AI agents too

- `twila new` writes an `AGENTS.md` and registers the MCP server, so Claude Code and other agents know the rules.
- `twila mcp` gives an agent 56 tools: check, fix, build, run, and tap through the running app.
- `twila docs --llm` prints the whole reference in one file, about 25,000 tokens.
- On our [50-task eval](evals/), Claude Haiku finishes every task, and its code compiles on the first try 68 to 74% of the time ([results](evals/results/)). The target is 85%.

Editor: the [VS Code](editors/vscode/README.md) and [Zed](editors/zed/README.md) extensions, with a debugger, and `twila lsp` for any editor that speaks LSP.

## Examples

| | What it shows |
|---|---|
| [examples/counter.twl](examples/counter.twl) | the smallest app |
| [examples/todos.twl](examples/todos.twl) | lists, forms, saved state |
| [examples/notes.twl](examples/notes.twl) | offline-first: saves on the phone, syncs when back online |
| [examples/news.twl](examples/news.twl) | an API, paging, pull to refresh |
| [examples/gallery.twl](examples/gallery.twl) | a photo grid: caching, pinch to zoom, the photo picker, sharing |
| [examples/habits.twl](examples/habits.twl) | dates, streaks, a progress ring, a week chart, evening reminders |
| [examples/quiz.twl](examples/quiz.twl) | a game made of plain views: enums with data, `match` |
| [examples/bank](examples/bank/README.md) | a full banking app: tabs, charts, QR, widgets, sign-in, subscriptions |
| [examples/chat](examples/chat) | a chat app with sockets and offline sending |
| [examples/delivery](examples/delivery) | live tracking on a map, notifications |
| [examples/tearaway](examples/tearaway/README.md) | a calendar you decorate: drag, pinch and turn, drawing, stickers cut from photos, a camera screen, widgets |
| [examples/dodge.twl](examples/dodge.twl) | a game with a native menu, a store and saved high scores |
| [examples/pulse](examples/pulse/app/app.twl) | a heart rate strap over Bluetooth |
| [showcase/](showcase/README.md) | three finished apps ready for Google Play: Jotter (notes), Rock Dodge (game), Till (checkout) |

## How fast is it

Measured on the Android emulator against the same apps in React Native (Expo) and Flutter ([scorecard](bench/results/scorecard.md), 8 Dec 2026):

| | Twila | React Native, Flutter |
|---|---|---|
| App size (APK) | 3.9 MiB | 14 to 19.5 MiB |
| Time to content | 142 to 162 ms | 179 to 212 ms |
| Memory | 22 to 28 MiB | 46 to 78 MiB |
| Late frames while flinging a list | 2.7 to 4.8 % | 0 % |

Against three newer rivals on 22 December (Android emulator, [numbers](bench/results/scorecard.md#compose-multiplatform-nitro-ui-and-exact-22-december)): Twila used the least CPU in the chat, with memory level with Compose Multiplatform and Exact. Compose's apps are far smaller (0.8 to 1.1 MiB against 4.0), Exact opens 40 to 60 ms sooner, and Twila was last at flinging.

On a real phone (a Galaxy S24, 11 Dec 2026), the flinging gap is gone: 0.11 to 0.22 % late frames, level with React Native, and the chat app uses about 11 % less CPU than Flutter ([phone run](bench/results/2026-12-11-galaxy-scg25-android.md)). With alpha.8 on the same phone (25 Dec), the list and chat apps show content in 125 and 118 ms, against 160 and 167 for React Native and 172 and 166 for Flutter ([phone run](bench/results/2026-12-25-galaxy-scg25-alpha8.md)). The emulator's late frames were mostly a measuring artefact. Rerun them with `bench/compare.sh`.

## Known gaps

- No Windows support. The debugger works on tests and the browser preview, not on a phone yet.
- The benchmark hasn't been run on a low-end phone yet, or on an iPhone since 4 Dec.
- Games use more memory than the goal: 128 MB in play on a Galaxy S24 against 60 MB ([memory run](bench/results/2026-12-11-galaxy-scg25-game-memory.md)).

## Docs

- **Learn:** the docs site, **[https://twila-lang.vercel.app](https://twila-lang.vercel.app)**: install, a 20-minute [tutorial](https://twila-lang.vercel.app/docs/tutorial), guides and every error code. Its source is in [site/](site/README.md).
- **The language:** [docs/02-language.md](docs/02-language.md).
- **How it's built:** [docs/03-architecture.md](docs/03-architecture.md) and the decision records in [docs/08-decisions.md](docs/08-decisions.md).
- **What's next:** [docs/07-roadmap.md](docs/07-roadmap.md).
- **What changed:** [CHANGELOG.md](CHANGELOG.md).

## Build from source

Needs Rust 1.88 or newer.

```sh
git clone https://github.com/KwaminaWhyte/twila
cd twila
cargo install --locked --path crates/twila-cli
cargo test --workspace
```

[CONTRIBUTING.md](CONTRIBUTING.md) explains the checks a change must pass. AI agents working in this repo follow [AGENTS.md](AGENTS.md). We follow the [code of conduct](CODE_OF_CONDUCT.md).

## Licence

MIT ([LICENSE-MIT](LICENSE-MIT)) or Apache 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option. Contributions are accepted under the same terms.

*The name comes from twill, a woven fabric: views and game scenes woven from the same threads.*
