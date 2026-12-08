# 09 — Risks and Checkpoints

| # | Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| 1 | **Scope:** a language + compiler + 2 native hosts + game engine + tooling is enormous for one person | High | High | Vertical slices; cut list in 07; reuse proven crates; Claude writes the boilerplate, you own the design |
| 2 | **Android View performance through JNI** isn't good enough on low-end phones | Medium | High | One JNI call per frame; measure in Phase 3 week 1; GO/NO-GO gate; fallback: render app UI on the canvas for low-end devices only |
| 3 | **Two backends drift** (VM vs Rust codegen behave differently) | Medium | Medium | Every program in `examples/` and `bench/` runs on both (`crates/twila-native-tests`) |
| 4 | **Rust codegen compile times** frustrate release builds | Medium | Low | Dev uses the VM; cache per-module Rust crates; Cranelift later |
| 5 | **Expo Exact / Nitro UI mature fast** and close the gap | High | Medium | Differentiate where they're weak: budget Android, games, error quality, single language; ship the Android slice early and publicly |
| 6 | **Ecosystem gap:** no maps, payments, analytics libraries | High | High | `extern module` escape hatch in Phase 6; ship first-party wrappers for the top 10 needs (camera, maps, push, payments incl. mobile money) |
| 7 | **iOS signing and tooling friction** | High | Medium | `twila doctor` diagnoses it; generated Xcode projects; document the common traps |
| 8 | **Text input, IME and accessibility edge cases** | Medium | Medium | Native views handle most of it; test with TalkBack/VoiceOver and non-Latin keyboards from Phase 3 |
| 9 | **App Store rules on interpreters** | Low | High | The VM ships only in dev builds; release is fully AOT |
| 10 | **Burnout / time:** Twila competes with paid work, the startup and studies | High | High | Fixed weekly hours; phases end with demos you can show; publish progress to attract contributors after Phase 3 |
| 11 | **Name conflict** with an existing project or trademark | Medium | Low | Check in Phase 0 week 1 before publishing anything |

## GO/NO-GO checkpoints

1. **End of Phase 1:** are the error messages genuinely better than Rust/Elm on our examples? If not, spend a week only on diagnostics before moving on.
2. **End of Phase 3 (the big one):** low-end Android cold start, list scrolling and main-thread budgets within 1.5× of target. If not:
   - profile JNI and the op buffer first
   - then consider Jetpack Compose instead of Views, or canvas rendering on low-end devices
   - re-plan the remaining phases before continuing
3. **End of Phase 4:** chat benchmark within 1.2× of the Android targets; otherwise extend Phase 4 before starting iOS.
4. **End of Phase 7:** agent evals ≥ 85 % first-try compile; otherwise put language/doc fixes ahead of new features.
