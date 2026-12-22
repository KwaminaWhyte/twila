# GitHub release draft: v0.1.0-alpha.1

The [release](https://github.com/KwaminaWhyte/twila/releases/tag/v0.1.0-alpha.1) is published (9 Dec 2026). The text below the line is what it says; the checklist tracks what's left.

## Before publishing

- [x] The site deployed: https://twila-lang.vercel.app (Vercel project `twila`, 11 Dec 2026; deploy steps in `site/README.md`). Still to do: register `twila.dev` and add it to the Vercel project, then set `siteUrl` back to it
- [x] `version` in the root `Cargo.toml` set to `0.1.0-alpha.1`, and `twila --version` prints it
- [x] `bench/results/scorecard.md` committed, with methods and raw data
- [x] The `twila` names reserved (9 Dec 2026): crates.io (`twila` 0.0.1, a placeholder that points to brew and the install script) and Homebrew (the `kwaminawhyte/twila` tap). npm: not needed, since Twila doesn't install through npm. npm refuses `twila` for everyone (too close to `twilio`), and the `@twila` scope belongs to someone else; use a scope such as `@twila-lang` if a JavaScript package is ever needed.
- [x] GitHub Discussions turned on (Settings > General > Features > Discussions), with the categories **Q&A**, **Ideas** and **Show and tell**. The forms in `.github/DISCUSSION_TEMPLATE/` match those category slugs (`q-a`, `ideas`, `show-and-tell`). Discussions is the community channel for the alpha. Done 9 Dec 2026; GitHub's default categories include all three.
- [x] Labels `alpha-feedback`, `bug` and `question` created, so the issue and discussion forms can apply them
- [x] Conduct reports have a private channel: the repository's private report form (private vulnerability reporting, on since 10 Dec 2026). Move to `conduct@twila.dev` once the domain is live
- [x] A demo video: [demo.mp4](demo.mp4), 38 s, narrated, the bank, chat, delivery and game examples on the iOS simulator
- [x] The release is **not** marked pre-release, on purpose: `install.sh` asks for `releases/latest`, which skips pre-releases. The version name says alpha.
- [x] The tag `v0.1.0-alpha.1` is on the commit the scorecard measured (the tag and release exist). Released 9 Dec 2026, built locally with `scripts/release.sh` (Actions was unavailable) and uploaded with `gh release create`.

---

## Twila 0.1.0-alpha.1

The first alpha of Twila: one language for native Android and iOS apps and games. Built for most of the world's phones, the cheap ones with little RAM, on networks that come and go.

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

That's a real `UILabel` and `UIButton` on iPhone, and a real `TextView` and `MaterialButton` on Android. No JavaScript, no WebView.

### Try it

On macOS or Linux:

```sh
brew install kwaminawhyte/twila/twila
```

or `curl -fsSL https://raw.githubusercontent.com/KwaminaWhyte/twila/main/install.sh | sh`. Windows isn't supported; use WSL. Then run an example from a clone:

```sh
git clone https://github.com/KwaminaWhyte/twila.git
cd twila
twila dev --web examples/counter.twl
```

Then follow the [tutorial](https://twila.dev/docs/tutorial), or `twila new myapp` and `twila dev --android` or `--ios`.

### What's in it

- Native views on both platforms, a browser preview, and hot reload that keeps state
- Tests that tap and type on a headless host, and the same tests on phones
- Release builds: Android APKs and App Bundles, signed iOS `.ipa` files with App Store upload
- HTTP, sockets, offline writes, cached answers, stored state and a local database
- Device APIs: location, camera, scanning, audio, push, purchases, payments, widgets, sign-in and more
- Games on a GPU canvas, in the same language as your screens
- Errors with codes, fixes and `twila explain`; a language server and a VS Code extension
- Agent tools: `twila mcp`, `twila docs --llm`, `twila check --json`, `twila drive`

The full list is in [CHANGELOG.md](https://github.com/KwaminaWhyte/twila/blob/main/CHANGELOG.md).

### What isn't done

- macOS and Linux only; no Windows build
- The benchmark scorecard is partial: see [bench/results/scorecard.md](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/scorecard.md). The README's numbers are goals until it says otherwise.
- The debugger works on tests and the browser preview, not on phones; `twila crashes` reads Android only
- Android release signing is a manual step
- One `twila new` template

### Tell us how it went

- Built something? [Alpha feedback form](https://github.com/KwaminaWhyte/twila/issues/new?template=alpha-feedback.yml)
- Found a bug? [Bug report](https://github.com/KwaminaWhyte/twila/issues/new?template=bug-report.yml)
- A question? [Discussions](https://github.com/KwaminaWhyte/twila/discussions)

Read the [launch post](https://twila.dev/blog/alpha) for the longer story.

Twila is dual-licensed under MIT OR Apache-2.0.
