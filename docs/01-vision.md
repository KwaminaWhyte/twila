# 01 — Vision

## The problem

Building a mobile app today means choosing which pain you'd rather have:

| Option | Great at | Costs you |
|---|---|---|
| **React Native** | Huge ecosystem, safe to ship today | JS on another thread → blank rows on fast scroll; heavier memory and size |
| **Nitro UI** | Fast launch and scrolling on iPhone, familiar React | Heavy JS now blocks the scrolling thread (dropped frames); Android is behind iOS |
| **Expo Exact** | Rust runtime, very low memory, real native controls, agent-first | Pre-1.0; Android support is young; a new UI language plus separate logic language |
| **Flutter** | Consistent look everywhere, good tooling | Draws its own imitation widgets, so it isn't truly native UI; bigger binaries |
| **Kotlin Multiplatform** | Native performance, share logic | UI is still largely per-platform; steep for beginners |
| **Unity / Godot** | Games | Not for apps; heavy runtime; app screens feel foreign |

Nobody offers **one beautiful language** that gives you **real native app UI and a game canvas**, compiles to **native code**, runs smoothly on **budget Android phones**, and is designed from day one so **humans and AI agents both get it right first time**.

## Who Twila is for (in order)

1. **Solo developers and small teams** shipping apps for most of the world's phones: cheap ones where RAM is tight, networks come and go, and data is expensive
2. **AI agents** (and the people directing them) building apps from a prompt
3. **Beginners** learning to make apps and games, who need errors that teach
4. **Indie game makers** who also need real app screens (menus, stores, profiles)

## Principles (ranked; when two conflict, the higher one wins)

1. **Truly native.** Real platform views, native machine code, platform conventions respected.
2. **Fast on cheap phones.** Every feature is measured on a low-end Android device before it ships.
3. **Reliable by default.** No null, no data races, no unhandled errors, no updates to dead screens.
4. **Errors that teach.** Every error says what happened, why, and exactly how to fix it.
5. **A joy to write.** Code reads like a description of the app. One obvious way to do each thing.
6. **AI-native.** Small spec, predictable syntax, machine-readable everything, an agent can drive the app.
7. **One language for apps and games.** Same state, events, navigation and tooling.

## How we beat each competitor

- **vs React Native:** no JS thread, so no blank rows; AOT code is smaller and lighter; same declarative feel.
- **vs Nitro UI:** UI updates also run on the main thread in the same frame, but as compiled native code, so heavy work can't sneak onto it (`background {}` is enforced by the type system).
- **vs Expo Exact:** one language for UI and logic (not Contract + TS/Rust); Android-first with budget-device tuning; games built in; best error messages in the industry.
- **vs Flutter:** real native widgets, accessibility and text input for free; smaller binaries.
- **vs KMP:** shared UI *and* logic; beginner-friendly.
- **vs Unity/Godot for small games:** tiny binary; native menus and stores; same language as the app.

## Non-goals for v1

- Web and desktop targets (the architecture allows them later; a web *preview* exists for development)
- 3D games and heavy physics
- Compatibility with React Native or Flutter libraries
- Server-side Twila
- Visual drag-and-drop builder

## Success at alpha (week ~42)

- All benchmark targets in the README met on real devices
- 3 showcase apps shipped to the Play Store, including one offline-first app that works on a patchy, expensive network
- Agent eval suite: **≥ 90 %** of tasks compile on the first try
- 10 developers outside the team have built something with it
