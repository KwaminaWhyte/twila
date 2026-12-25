# Launch posts

Drafts for 0.1.0-alpha.10. Every number here is from `bench/results/` or the README; keep them in step if anything changes. Post the HN one first, on a weekday morning US Eastern time, and stay around for a few hours to answer comments.

Links:
- Repo: https://github.com/KwaminaWhyte/twila
- Docs: https://twila-lang.vercel.app
- Tutorial: https://twila-lang.vercel.app/docs/tutorial
- Demo video: https://github.com/KwaminaWhyte/twila/blob/main/docs/launch/demo.mp4
- Numbers: https://github.com/KwaminaWhyte/twila/blob/main/bench/results/scorecard.md

---

## Hacker News (Show HN)

**Title:** Show HN: Twila, a language for native iOS and Android apps (no JS, no WebView)

**URL:** https://github.com/KwaminaWhyte/twila

**Text** (post it as the first comment, since a link post has no body):

I've been building Twila, a small language for phone apps. You write `.twl` files and get real native views: a `Button` is a UIButton on iPhone and a MaterialButton on Android. No JavaScript runtime, no WebView, no drawing its own widgets.

```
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

Some things I cared about:

- Errors that tell you what to do. Every error has a code, a plain explanation (`twila explain E0204`) and usually a fix your editor can apply. If you write `raise`, `for (i, x) in` or `fold` out of habit, it tells you the Twila way.
- Tests that use the app like a person: launch a screen, tap, type, check what shows. They run headless in milliseconds, and the same tests run on a real phone.
- Agents can use it well. `twila docs --llm` is the whole reference in about 25k tokens, and `twila mcp` gives an agent 56 tools, including tapping through the running app.
- The things real apps need, built in: offline writes, a local database, push, payments, in-app purchases, location, camera, Bluetooth LE, widgets.

The compiler and runtime are Rust. There's a bytecode VM for dev and hot reload, and a Rust codegen backend for release builds; a test suite runs every example on both and checks they agree.

Numbers so far, against the same apps written in React Native (Expo) and Flutter: on the Android emulator the APK is 3.9 MiB against 14 to 19.5, memory 22 to 28 MiB against 46 to 78. Compose Multiplatform is smaller still, at about 1 MiB, but used twice the CPU in the chat. On a Galaxy S24, a chat app uses about 11 % less CPU than the Flutter version, and list flinging is level with React Native. Method and raw data are in the repo.

What isn't there yet: it's an alpha, macOS and Linux only for the tools, the debugger doesn't reach phones yet, the low-end phone benchmark is still to run, and 2D games work but use more memory than I want (128 MB in play against a 60 MB goal).

Docs and a 20-minute tutorial: https://twila-lang.vercel.app

I'd love to hear what breaks, and what you'd want before trying it on a real project.

---

## Reddit

Read each subreddit's self-promotion rules before posting; some only allow it on set days or in a weekly thread.

### r/programming (link post)

**Title:** Twila: a language that compiles to real native iOS and Android views, with errors that tell you the fix

**Link:** https://twila-lang.vercel.app

### r/rust

**Title:** I built a language for native mobile apps in Rust: a bytecode VM for hot reload and a Rust codegen backend for release

**Body:**

Twila is a small language for phone apps. `.twl` files compile to real UIKit and Android views, no JS and no WebView. The whole toolchain is Rust: a rowan syntax tree, HIR, a type checker, MIR, then bytecode.

Two backends run every program: a VM for `twila dev` (hot reload that keeps your state), and Rust codegen for release builds, which reuses the VM's builtins so the two can't drift. A test crate runs every example and benchmark on both and checks they agree.

Other Rust bits that might interest you: wgpu for the 2D game canvas on both phones, an LSP server, an MCP server, and fuzz targets for the lexer, parser, checker and formatter.

Repo: https://github.com/KwaminaWhyte/twila
Docs: https://twila-lang.vercel.app

It's an alpha. Happy to talk about any part of the design.

### r/ProgrammingLanguages

**Title:** Twila: a language for mobile apps, designed around error messages and for being written by agents

**Body:**

Twila is a language for native iOS and Android apps. Two design goals shaped most of it.

Errors are part of the language design. Every diagnostic has a code, an explanation and, where possible, a fix. Habits from other languages get recognised: `raise` suggests `throw`, `for (i, x) in` suggests `for i, x in`, `fold` points at `reduce`. Keywords like `throw` are contextual, so they stay usable as names.

It's meant to be written by AI agents as well as people. The whole reference fits in about 25k tokens (`twila docs --llm`), errors come as JSON, and an MCP server lets an agent run the app and tap through it. On a 50-task eval, Claude Haiku finishes every task and compiles on the first try 68 to 74 % of the time; the target is 85 %.

Reactivity is decided at compile time: `state` and `derived` values update only the views that read them.

Spec: https://github.com/KwaminaWhyte/twila/blob/main/docs/02-language.md
Decision records: https://github.com/KwaminaWhyte/twila/blob/main/docs/08-decisions.md
Docs: https://twila-lang.vercel.app

I'd welcome criticism of the design, especially the error model (`! E` on functions, `try`, `catch`).

### r/androiddev and r/iOSProgramming

Check the rules first: these often want self-promotion in a weekly thread.

**Title:** Twila: native Android and iOS views from one language, no JS bridge (alpha, feedback wanted)

**Body:**

I'm building Twila, a language that compiles to real platform views: Android Views and UIKit, not a custom renderer and not a WebView. If you need something it doesn't cover, `extern component` embeds your own Compose or SwiftUI view.

On a Galaxy S24, a chat app used about 11 % less CPU than the same app in Flutter, and flinging a long list was level with React Native. On the emulator the APK is 3.9 MiB. Method and raw data: https://github.com/KwaminaWhyte/twila/blob/main/bench/results/scorecard.md

It's an alpha: the debugger works on tests and the browser preview but not on a phone yet, the tools run on macOS and Linux, and I haven't run the low-end phone benchmark. I'd really like to hear from people who ship native apps about what would stop you using something like this.

Docs: https://twila-lang.vercel.app

---

## X / Twitter (thread)

Attach `docs/launch/demo.mp4` to the first post.

1/ I've been building Twila: one language for native iOS and Android apps and 2D games.

Real UIKit and Android views. No JavaScript, no WebView.

Alpha 3 is out today 👇
https://github.com/KwaminaWhyte/twila

2/ A whole app:

```
app Counter {
  state count = 0
  view {
    Column(gap: 16) {
      Text("Tapped {count} times")
      Button("Tap me") { count += 1 }
    }
  }
}
```

That Button is a UIButton on iPhone and a MaterialButton on Android.

3/ Every error has a code, an explanation and usually a one-click fix.

Type `raise` out of habit and it suggests `throw`. Type `for (i, x) in` and it suggests `for i, x in`.

4/ Built for agents too: the whole reference fits in about 25k tokens, and `twila mcp` lets an agent run your app and tap through it.

5/ On a Galaxy S24, a chat app used about 11 % less CPU than the Flutter version. On the emulator the APK is 3.9 MiB.

Still an alpha: the debugger doesn't reach phones yet, and the low-end phone benchmark is still to run.

6/ Docs and a 20-minute tutorial: https://twila-lang.vercel.app

Tell me what breaks.

---

## Before posting

- [ ] GitHub billing cleared, so CI shows green on the repo
- [ ] `brew install kwaminawhyte/twila/twila` and the tutorial tried once on a clean machine
- [ ] Watch Discussions and issues for the first day; answer fast
