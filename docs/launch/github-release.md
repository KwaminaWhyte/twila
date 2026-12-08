# GitHub release draft: v0.1.0-alpha.1

A draft. Nothing here is published. Paste the part below the line into the release form when the checklist is done.

## Before publishing

- [ ] `twila.dev` registered and the site deployed there (`cd site && npm run build`; Netlify config in `site/netlify.toml`)
- [ ] `version` in the root `Cargo.toml` set to `0.1.0-alpha.1`, and `twila --version` prints it
- [ ] `bench/results/scorecard.md` committed, with methods and raw data
- [ ] The `twila` names reserved: crates.io, npm, Homebrew
- [ ] GitHub Discussions turned on (Settings > General > Features > Discussions), with the categories **Q&A**, **Ideas** and **Show and tell**. The forms in `.github/DISCUSSION_TEMPLATE/` match those category slugs (`q-a`, `ideas`, `show-and-tell`). Discussions is the community channel for the alpha.
- [ ] Labels `alpha-feedback`, `bug` and `question` created, so the issue and discussion forms can apply them
- [ ] `conduct@twila.dev` forwards to a person
- [ ] The release is marked **pre-release**
- [ ] The tag `v0.1.0-alpha.1` is on the commit the scorecard measured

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

There's no installer yet. Build the CLI from source (Rust 1.88 or newer):

```sh
git clone https://github.com/KwaminaWhyte/twila.git
cd twila
cargo install --locked --path crates/twila-cli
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

- No install script or Homebrew formula yet
- The benchmark scorecard is partial: see [bench/results/scorecard.md](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/scorecard.md). The README's numbers are goals until it says otherwise.
- No debugger; `twila crashes` reads Android only
- Android release signing is a manual step
- One `twila new` template

### Tell us how it went

- Built something? [Alpha feedback form](https://github.com/KwaminaWhyte/twila/issues/new?template=alpha-feedback.yml)
- Found a bug? [Bug report](https://github.com/KwaminaWhyte/twila/issues/new?template=bug-report.yml)
- A question? [Discussions](https://github.com/KwaminaWhyte/twila/discussions)

Read the [launch post](https://twila.dev/blog/alpha) for the longer story.

Twila is dual-licensed under MIT OR Apache-2.0.
