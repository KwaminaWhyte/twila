# 03 — Architecture

## The big picture

```
                         ┌──────────────────────── twila (CLI, Rust) ────────────────────────┐
  .twl source ──► lexer ──► parser ──► HIR ──► type check ──► reactivity ──► MIR ──┬──► Rust codegen ──► rustc/LLVM ──► native lib (release)
                 (lossless CST,        (names,   (inference,     analysis           │
                  error recovery)       desugar)  errors as data) (update plans)    └──► bytecode ──► Twila VM (dev + hot reload)
                         └───────────────── incremental query engine (salsa) ─────────────────┘

  On the phone:
  ┌──────────────── Twila runtime (Rust) ────────────────┐        ┌──────── Native host ────────┐
  │ reactive cells · scheduler · tasks · navigation      │  ops   │ Android: Kotlin + Views     │
  │ layout (taffy) · stdlib (http, json, sqlite, …)      │ ─────► │ iOS: Swift + UIKit          │
  │ game canvas (wgpu)                                   │ ◄───── │ events, text measurement,   │
  └──────────────────────────────────────────────────────┘ events │ lists, platform APIs        │
                                                                   └────────────────────────────┘
```

## 1. Compiler (all Rust, Cargo workspace)

| Crate | Job | Key libraries |
|---|---|---|
| `twila-syntax` | Lexer; parser producing a **lossless** concrete syntax tree; recovers from errors so one typo never hides the rest | `rowan`, `logos` |
| `twila-hir` | Name resolution, desugaring (`$x`, trailing blocks, `it`), module graph | |
| `twila-types` | Bidirectional type inference, exhaustiveness, `!` error checking, thread-safety (what may enter `background {}`). Built-ins are declared in `std/core.twl` (ADR-014) | none (own unification table) |
| `twila-reactive` | Finds which view spots read which `state`; emits **update plans** (direct "set label 7 text" code, no diffing) | |
| `twila-mir` | Lowered, optimizable IR; reference-count insertion and elision (Perceus-style) | |
| `twila-codegen-rust` | **Release backend:** MIR → readable Rust source → `rustc` (LLVM) for each target | `prettyplease` |
| `twila-bytecode` | **Dev backend:** MIR → compact bytecode for the VM; enables hot reload | |
| `twila-diagnostics` | One error model rendered as human text, JSON and LSP | `ariadne`-style renderer |
| `twila-driver` | Incremental query database; only recompiles what changed | `salsa` |

**Why emit Rust instead of machine code directly?** (ADR-003) We get LLVM optimization, every Android/iOS target, debugging symbols and Rust's toolchain for free on day one. Release builds are a bit slower to compile, which is fine because dev mode uses the bytecode VM. We can add a Cranelift backend later for faster builds.

## 2. Runtime (Rust, linked into every app)

| Crate | Job |
|---|---|
| `twila-runtime` | Reactive cells, event loop integration, end-of-event flush, navigation stack, screen lifecycle, crash boundaries |
| `twila-tasks` | Structured async (tasks owned by screens, auto-cancel), worker pool for `background {}` |
| `twila-layout` | Flexbox/grid via `taffy`; incremental (only dirty subtrees); **text measured by the native host** so it matches exactly |
| `twila-ui-proto` | The **mount-op buffer**: a compact binary list of `create / set / insert / remove / move` operations |
| `twila-host` | Shared native app session: storage, layout frames, view updates and driver commands, wrapped by Android JNI and the iOS C ABI |
| `twila-canvas` | 2D renderer on `wgpu` (Metal / Vulkan / GLES fallback): sprite batching, text atlas, particles |
| `twila-std` | `http` (rustls), `json`, `storage` (SQLite via `rusqlite`), `files`, `time`, `money`, `crypto`, `device` |
| `twila-vm` | Bytecode interpreter for development and shared operation semantics for the first Rust release backend (ADR-015) |

Memory model (ADR-004): values are reference-counted with the compiler removing most count updates; `type`s are copy-on-write. No tracing GC means no GC pauses and a flat, predictable memory line.

## 3. Native hosts (thin on purpose)

### Android (`hosts/android`, Kotlin library)

- `TwilaActivity` boots the runtime and owns the root `FrameLayout`
- `ViewRenderer` applies the mount-op buffer: **one JNI call per frame**, ops passed in a direct `ByteBuffer`
- Maps views to platform controls (`TextView`, `MaterialButton`, `EditText`, `RecyclerView`, `BottomNavigationView`, …)
- `TextMeasurer` uses `StaticLayout`; measurements cached and batched
- `TwilaListAdapter`: `onBindViewHolder` calls Rust **synchronously** to fill the recycled cell before the frame is drawn, so rows never show up blank
- Built for `arm64-v8a` **and** `armeabi-v7a` (many budget phones still sold worldwide are 32-bit); R8 shrinking **on by default**

### iOS (`hosts/ios`, Swift/UIKit and C ABI)

- `TwilaViewController` + `UIKitRenderer` apply ops via a plain C ABI
- `UICollectionView` with the same synchronous cell-filling contract
- Text measured with TextKit; SF Symbols for `Icon` and explicit `Tab` icons
- Rust compiled to an `.xcframework`

The implemented iOS host and its C ABI wrap the same `twila-host` session used by Android. Dev mode runs on a connected iPhone over Wi-Fi or in the simulator; `twila test --ios` drives that native dev host with the same UI test blocks as Android and headless runs. See [hosts/ios/README.md](../hosts/ios/README.md) for setup and build commands.

### Tabs and icon mappings

`Tabs` contains explicit `Tab(title, icon:)` items or existing screen/component content whose first Screen supplies its label. iOS uses UITabBarController: on iOS 26 the Liquid Glass bar floats above the home indicator, with content extending underneath and scroll insets managed by the host. Android presents a Material-style native bar, and the HTML preview uses matching labels and mapped SVG glyphs. Long Screen content remains scrollable when nested inside a tab component.

Twila icon names are SF Symbol names. iOS resolves them through the system; Android and web share generated Material path tables from `tools/icons/gen.py`. Unknown names draw no glyph on those two hosts. The generator and `hosts/android/twila/NOTICE` record the mapping and licence. See the [tab and icon guide](../site/docs/docs/tabs-icons.md).

### Generated native projects (ADR-009)

ADR-009 defines the target workflow: generate Gradle and Xcode projects from `twila.toml` into `.twila/`, with an optional `twila eject` workflow for developers who need to edit native projects. The currently implemented metadata subset is the app name, ID, version and icon, plus `[android] compose` for custom native views. Permission and package configuration, and `twila eject`, remain future work. Use the implemented CLI's reported output location and `--out` option when following the current build guides.

### Native modules and platform behavior (ADR-017 to ADR-019)

An app's `extern module` functions send named arguments across one JSON bridge; native replies are fitted to the declared return type. Async calls resume through a reply callback. `extern component` props and events use the same boundary for SwiftUI and Android views. Both release builders generate contracts, register app implementations and compile the source files in `native/ios/` or `native/android/`. Android's `[android] compose = true` enables Compose for those custom views. See the [native integration guide](../site/docs/docs/native-modules.md).

Built-in sound, haptics, sharing, camera and local notifications use that bridge in the phone hosts. Sound uses AVAudioPlayer on iOS and SoundPool on Android, per ADR-019. Headless runs and the browser preview log calls and answer through mocks or empty values. Standard dev hosts implement the built-ins but do not include an app's custom native sources.

ADR-018 keeps platform behavior on its owning view: refresh and row actions on List, search on Screen, style on Picker, axis/paging on Scroll and keyboard/secure on TextField. Hosts map these props to their controls; the browser preview exposes development equivalents. Native driver commands and the test DSL reach refresh, row actions and the Search binding.

Both phone hosts render games through wgpu canvases. Release builds enable the game feature when the program contains a game and package the app's `assets/` folder. Dev hosts include the renderer and transfer top-level assets. The roadmap records the Bank example's SwiftUI/Compose integration criterion as complete. The separate low-end game-performance exit check remains open.

## 4. Threading model (ADR-006)

```
Main thread:   tap ──► handler (compiled) ──► state marked dirty ──► end of event: run update plans
                                                                     ──► incremental layout ──► mount ops ──► host applies ──► frame drawn
Workers:       background { … } and network I/O; results return to main thread as values
Game render:   native display callbacks advance fixed-step ticks and draw interpolated scenes
```

- Main-thread work per update target: **≤ 2 ms** on the low-end reference phone
- The compiler warns (W0420) when a `view` or handler does something likely expensive (sorting big lists, JSON parsing) and suggests `derived` or `background {}`
- Lists: rows are built on demand by the native list asking Rust; prefetching uses idle time

## 5. Dev mode and hot reload

```
twila dev ──► compiles to bytecode ──► pushes over WebSocket ──► dev host app (VM inside) on phone/emulator/simulator
           ◄── logs, errors, driver events ◄──
```

- Android: `adb reverse` over USB, or Wi-Fi with a QR code; iOS: simulator, or device over USB/Wi-Fi
- Save → visible on device target **≤ 300 ms**
- State is kept across reloads when a field keeps its name and type; otherwise only that screen resets
- `twila dev --web`: a browser preview that applies the same mount ops to HTML elements, for instant iteration with no phone

## 6. Release build pipeline

```
twila build android
  1. compile .twl → Rust (twila-codegen-rust)
  2. cargo build --release for aarch64-linux-android + armv7-linux-androideabi (cargo-ndk)
  3. generate Gradle project from twila.toml, link .so files + host AAR
  4. Gradle bundleRelease with R8 → .aab / .apk
  5. print size report + startup self-test

twila build ios
  1–2. same, for aarch64-apple-ios (+ simulator) → .xcframework
  3. generate Xcode project; signing via the developer's Apple account (twila doctor checks it)
  4. xcodebuild archive → .ipa
```

## 7. Repository layout

```
twila/
├── crates/              compiler, runtime, std, cli, lsp, mcp (see tables above)
│   ├── twila-cli/       the `twila` binary
│   ├── twila-lsp/       language server (`twila lsp`)
│   └── twila-mcp/       MCP server for AI agents
├── hosts/
│   ├── android/         Kotlin library + JNI glue
│   └── ios/             Swift/UIKit sources + C ABI and header
├── editors/vscode/      VS Code extension (syntax, LSP client)
├── docs/                this plan → later the language reference
├── examples/            target programs; CI keeps them compiling
├── bench/               chat benchmark app (Twila, RN, Nitro UI, Exact, Flutter) + scripts
├── tests/
│   ├── diagnostics/     snapshot test per error code
│   ├── run/             programs + expected output (headless runtime)
│   └── devices/         on-device test scripts (twila drive)
└── twila.toml           (in user projects) app name, id, version, permissions, packages
```

## 8. Tools we stand on

`rowan`, `logos`, `salsa`, `taffy`, `wgpu`, `rusqlite`, `rustls`, `cargo-ndk`, `jni`. The language server speaks its protocol on std alone (ADR-038). Each is pinned and reviewed. Native-side dependencies stay at zero beyond the platform SDK and Material Components.
