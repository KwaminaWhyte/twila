# 03 — Architecture

## The big picture

```
                         ┌──────────────────────── kente (CLI, Rust) ────────────────────────┐
  .kn source ──► lexer ──► parser ──► HIR ──► type check ──► reactivity ──► MIR ──┬──► Rust codegen ──► rustc/LLVM ──► native lib (release)
                 (lossless CST,        (names,   (inference,     analysis           │
                  error recovery)       desugar)  errors as data) (update plans)    └──► bytecode ──► Kente VM (dev + hot reload)
                         └───────────────── incremental query engine (salsa) ─────────────────┘

  On the phone:
  ┌──────────────── Kente runtime (Rust) ────────────────┐        ┌──────── Native host ────────┐
  │ reactive cells · scheduler · tasks · navigation      │  ops   │ Android: Kotlin + Views     │
  │ layout (taffy) · stdlib (http, json, sqlite, …)      │ ─────► │ iOS: Swift + UIKit          │
  │ game canvas (wgpu)                                   │ ◄───── │ events, text measurement,   │
  └──────────────────────────────────────────────────────┘ events │ lists, platform APIs        │
                                                                   └────────────────────────────┘
```

## 1. Compiler (all Rust, Cargo workspace)

| Crate | Job | Key libraries |
|---|---|---|
| `kente-syntax` | Lexer; parser producing a **lossless** concrete syntax tree; recovers from errors so one typo never hides the rest | `rowan`, `logos` |
| `kente-hir` | Name resolution, desugaring (`$x`, trailing blocks, `it`), module graph | |
| `kente-types` | Bidirectional type inference, exhaustiveness, `!` error checking, thread-safety (what may enter `background {}`). Built-ins are declared in `std/core.kn` (ADR-014) | none (own unification table) |
| `kente-reactive` | Finds which view spots read which `state`; emits **update plans** (direct "set label 7 text" code, no diffing) | |
| `kente-mir` | Lowered, optimizable IR; reference-count insertion and elision (Perceus-style) | |
| `kente-codegen-rust` | **Release backend:** MIR → readable Rust source → `rustc` (LLVM) for each target | `prettyplease` |
| `kente-bytecode` | **Dev backend:** MIR → compact bytecode for the VM; enables hot reload | |
| `kente-diagnostics` | One error model rendered as human text, JSON and LSP | `ariadne`-style renderer |
| `kente-driver` | Incremental query database; only recompiles what changed | `salsa` |

**Why emit Rust instead of machine code directly?** (ADR-003) We get LLVM optimization, every Android/iOS target, debugging symbols and Rust's toolchain for free on day one. Release builds are a bit slower to compile, which is fine because dev mode uses the bytecode VM. We can add a Cranelift backend later for faster builds.

## 2. Runtime (Rust, linked into every app)

| Crate | Job |
|---|---|
| `kente-runtime` | Reactive cells, event loop integration, end-of-event flush, navigation stack, screen lifecycle, crash boundaries |
| `kente-tasks` | Structured async (tasks owned by screens, auto-cancel), worker pool for `background {}` |
| `kente-layout` | Flexbox/grid via `taffy`; incremental (only dirty subtrees); **text measured by the native host** so it matches exactly |
| `kente-ui-proto` | The **mount-op buffer**: a compact binary list of `create / set / insert / remove / move` operations |
| `kente-host` | Shared native app session: storage, layout frames, view updates and driver commands, wrapped by Android JNI and the iOS C ABI |
| `kente-canvas` | 2D renderer on `wgpu` (Metal / Vulkan / GLES fallback): sprite batching, text atlas, particles |
| `kente-std` | `http` (rustls), `json`, `storage` (SQLite via `rusqlite`), `files`, `time`, `money`, `crypto`, `device` |
| `kente-vm` | Bytecode interpreter for development and shared operation semantics for the first Rust release backend (ADR-015) |

Memory model (ADR-004): values are reference-counted with the compiler removing most count updates; `type`s are copy-on-write. No tracing GC means no GC pauses and a flat, predictable memory line.

## 3. Native hosts (thin on purpose)

### Android (`hosts/android`, Kotlin library)

- `KenteActivity` boots the runtime and owns the root `FrameLayout`
- `ViewRenderer` applies the mount-op buffer: **one JNI call per frame**, ops passed in a direct `ByteBuffer`
- Maps views to platform controls (`TextView`, `MaterialButton`, `EditText`, `RecyclerView`, `BottomNavigationView`, …)
- `TextMeasurer` uses `StaticLayout`; measurements cached and batched
- `KenteListAdapter`: `onBindViewHolder` calls Rust **synchronously** to fill the recycled cell before the frame is drawn, so rows never show up blank
- Built for `arm64-v8a` **and** `armeabi-v7a` (many budget phones in Africa are 32-bit); R8 shrinking **on by default**

### iOS (`hosts/ios`, Swift/UIKit and C ABI)

- `KenteViewController` + `UIKitRenderer` apply ops via a plain C ABI
- `UICollectionView` with the same synchronous cell-filling contract
- Text measured with TextKit; SF Symbols for `Icon`
- Rust compiled to an `.xcframework`

The implemented iOS host and its C ABI wrap the same `kente-host` session used by Android. Dev mode runs on a connected iPhone over Wi-Fi or in the simulator; `kente test --ios` drives that native dev host with the same UI test blocks as Android and headless runs. See [hosts/ios/README.md](../hosts/ios/README.md) for setup and build commands.

### Generated native projects (ADR-009)

ADR-009 defines the target workflow: generate Gradle and Xcode projects from `kente.toml` into `.kente/`, with an optional `kente eject` workflow for developers who need to edit native projects. The currently implemented metadata subset is the app name, ID, version and icon. Permission and package configuration, and `kente eject`, remain future work. Use the implemented CLI's reported output location and `--out` option when following the current build guides.

## 4. Threading model (ADR-006)

```
Main thread:   tap ──► handler (compiled) ──► state marked dirty ──► end of event: run update plans
                                                                     ──► incremental layout ──► mount ops ──► host applies ──► frame drawn
Workers:       background { … } and network I/O; results return to main thread as values
Game render:   canvas tick + draw on its own thread; reads a snapshot of game state each frame
```

- Main-thread work per update target: **≤ 2 ms** on the low-end reference phone
- The compiler warns (W0420) when a `view` or handler does something likely expensive (sorting big lists, JSON parsing) and suggests `derived` or `background {}`
- Lists: rows are built on demand by the native list asking Rust; prefetching uses idle time

## 5. Dev mode and hot reload

```
kente dev ──► compiles to bytecode ──► pushes over WebSocket ──► dev host app (VM inside) on phone/emulator/simulator
           ◄── logs, errors, driver events ◄──
```

- Android: `adb reverse` over USB, or Wi-Fi with a QR code; iOS: simulator, or device over USB/Wi-Fi
- Save → visible on device target **≤ 300 ms**
- State is kept across reloads when a field keeps its name and type; otherwise only that screen resets
- `kente dev --web`: a browser preview that applies the same mount ops to HTML elements, for instant iteration with no phone

## 6. Release build pipeline

```
kente build android
  1. compile .kn → Rust (kente-codegen-rust)
  2. cargo build --release for aarch64-linux-android + armv7-linux-androideabi (cargo-ndk)
  3. generate Gradle project from kente.toml, link .so files + host AAR
  4. Gradle bundleRelease with R8 → .aab / .apk
  5. print size report + startup self-test

kente build ios
  1–2. same, for aarch64-apple-ios (+ simulator) → .xcframework
  3. generate Xcode project; signing via the developer's Apple account (kente doctor checks it)
  4. xcodebuild archive → .ipa
```

## 7. Repository layout

```
kente/
├── crates/              compiler, runtime, std, cli, lsp, mcp (see tables above)
│   ├── kente-cli/       the `kente` binary
│   ├── kente-lsp/       language server
│   └── kente-mcp/       MCP server for AI agents
├── hosts/
│   ├── android/         Kotlin library + JNI glue
│   └── ios/             Swift/UIKit sources + C ABI and header
├── editors/vscode/      VS Code extension (syntax, LSP client)
├── docs/                this plan → later the language reference
├── examples/            target programs; CI keeps them compiling
├── bench/               chat benchmark app (Kente, RN, Nitro UI, Exact, Flutter) + scripts
├── tests/
│   ├── diagnostics/     snapshot test per error code
│   ├── run/             programs + expected output (headless runtime)
│   └── devices/         on-device test scripts (kente drive)
└── kente.toml           (in user projects) app name, id, version, permissions, packages
```

## 8. Tools we stand on

`rowan`, `logos`, `salsa`, `taffy`, `wgpu`, `rusqlite`, `rustls`, `cargo-ndk`, `jni`, `tower-lsp`, `tokio` (CLI only). Each is pinned and reviewed. Native-side dependencies stay at zero beyond the platform SDK and Material Components.
