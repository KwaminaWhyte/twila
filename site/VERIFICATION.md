# Verification

Verification records from 4 and 5 December 2026 use Node.js 24.13.0, VitePress 1.6.4 and local Chrome. Compiler and native host code were not changed by this website task. Website verification and repository checks are recorded separately below.

## Visual revision

Inspected the live Elysia landing page and table of contents in a browser. Revised the system sans stack, heading weights and spacing, centered hero, woven ribbon emblem, quiet section dividers, rounded cards and documentation introduction panels. Kente copy and code samples remain unchanged.

## TypeScript and production build

`npm run check` passes. The production site renders all pages, the search index and sitemap into `.vitepress/dist`. `npm run dev` starts successfully and returns HTTP 200. `npm audit` reports zero known vulnerabilities for the installed dependency tree.

## Lighthouse

Local production preview, default simulated mobile and the desktop preset. The latest motion revision was checked at `http://localhost:4176`:

| Category | Mobile | Desktop |
| --- | --- | --- |
| Performance | 100 | 100 |
| Accessibility | 100 | 100 |
| Best practices | 100 | 100 |
| SEO | 100 | 100 |

Reports are in the local `artifacts/lighthouse-mobile.json` and `artifacts/lighthouse-desktop.json`. They are QA outputs, excluded from the source archive. These local results do not guarantee identical scores after deployment.

Reproduce against a production preview with:

```sh
npx --yes lighthouse http://localhost:4173 --chrome-flags='--headless --no-sandbox' --only-categories=performance,accessibility,best-practices,seo
npx --yes lighthouse http://localhost:4173 --preset=desktop --chrome-flags='--headless --no-sandbox' --only-categories=performance,accessibility,best-practices,seo
```

## Accessibility and responsive layouts

Axe WCAG 2 A/AA and WCAG 2.1 AA checks report no violations on `/`, `/docs/` and `/docs/quick-start` in light and dark mode for the motion revision. Checks ran after theme transitions completed. Dark syntax blocks retain their background in both modes. Comment colors were adjusted for contrast.

Checked at 390 x 844 and 1440 x 1000. No page-level horizontal overflow. Code blocks scroll within their window. Mobile sidebar menu opens. Appearance switch changes theme. Reduced-motion preferences disable custom animation and smooth scrolling.

Automated checks do not replace a full manual accessibility audit.

## Search position

The old centering rule excluded pages with a sidebar. The shared header now uses the same containing block and breakpoint rules on every route. Checked Home, Docs, Quick Start, Examples and Blog at widths 1440, 1024, 820 and 390. The search trigger had identical x/y coordinates and width across all five routes at each viewport. No page-level horizontal overflow occurred.

Also sampled 55 animation frames during client-side navigation from Home to Docs at 1440 pixels: the trigger stayed at x = 600, y = 43, width = 240 throughout. Local search still returns results and supports keyboard input.

## Motion and scroll

Inspected Elysia's At a Glance, Quick Start, Routing, Error Handling, table of contents and lower landing-page sections before the revision. The site now has staggered fade-and-rise reveals, pointer highlights, hero drift and floating ribbons, a scroll cue and a reading-progress line.

Observed a principle card change from pending to visible, with intermediate opacity and translation during entry. Reading progress advanced after scrolling. Route changes reconnect the observers. Already visible content is not delayed, keyboard focus reveals pending targets immediately, and content stays visible without motion JavaScript.

With reduced motion enabled, all reveal targets stay visible, running custom animations stop and hero parallax is disabled. Verified the preference both on initial load and when changed during a session. Checked light and dark layouts on desktop and mobile, including a 320-pixel phone width.

## Browser interactions

- Local search for stored state returns results.
- The to-do and test tabs change panels. Arrow keys switch tabs and move focus.
- Docs outline, previous and next links, GitHub edit links and visible last-updated dates work.
- The production landing page has a main landmark and no nested links or hydration errors.

## Content and exports

- Counter, Todos, Checkout and the E0204 text match the supplied brief exactly. Notes matches `examples/notes.kn` at pushed commit `f1febfd` exactly.
- The original to-do snippet files are verbatim excerpts for the tabs. The focused guide excerpts and their source ranges are recorded in `docs/snippets/README.md`.
- All 47 docs pages have generated Markdown exports, including tabs and icons, platform interactions, device APIs, app configuration and E0708.
- The generated `llms.txt` links to all 47 Markdown pages. The refresh records below distinguish earlier checks from the latest content revision.
- Authored Markdown has no em or en dashes. Vue components have no hardcoded product name.
- 7 content TODO comments are listed by page in `TODOS.md`. Configuration placeholders are listed separately.

## Repository checks before committing

The following commands passed from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p kente-cli -- check examples/
cargo run -p kente-cli -- fmt --check examples/
```

At the initial website commit, all four root examples type-checked and were formatted. Workspace tests passed, including the VM and generated Rust test suites. Cargo reported an existing output filename collision between the syntax and MIR `dump` examples; it did not prevent the tests from passing. No new device or native performance measurements were performed for that commit.

## Documentation refresh after the Notes pushes

Fetched `origin` and reviewed pushed commits `6f2e409` and `f1febfd`. The docs now cover launch-specific ID seeding, API redirects before Android's first screen, the offline Notes retry loop and device-driver commands. The S24 demo result is attributed to the existing device record; the Pixel 8a exit check remains open.

The existing local compiler checked and formatted all five root examples, and all four UI tests passed, including the Notes test with its companion mock. `npm run check` passed after the documentation changes. The Lighthouse and browser results above now describe the later motion and navigation revision. The Notes text update itself did not require a new visual audit. No new phone run was performed.

## Platform and build documentation refresh

Reviewed the pushed source through `50163f3`, including iOS dev mode, native UI tests, platform-aware driving, app metadata and App Store export/upload options. The site now labels Android and iOS as available in development. The platform summary and availability lists live in `site.config.json`; the hero, docs status, social card and AI index read that shared status.

Added app-configuration and E0708 guides, expanded the iOS, testing and CLI guides, and corrected Android-only crash collection. The TOML snippet is copied exactly from the iOS host README. The original Kente samples are unchanged. Navigation metadata no longer duplicates the Markdown page prose.

The current CLI's help and iOS build help were checked. All five root examples type-check and are formatted, and all four headless UI tests pass. The site passes `npm run check`. Device and store commands were documented from the source and recorded runs; no phone installation, native archive, store export or upload was performed for this documentation update.

All 44 AI-index Markdown URLs returned HTTP 200 and Markdown content. The iOS page has no Coming later badge, app configuration appears in local search and the sidebar, and previous/next links work. Header search coordinates stay equal between Home and iOS on desktop and mobile. The updated iOS, app-configuration and E0708 pages report no automated WCAG A/AA violations in light or dark mode. No page-level horizontal overflow was observed at 390 pixels.

Phase 4's Pixel 8a benchmark gate remains open. Phase 5's launch target and successful TestFlight-upload gate remain open. Prior device measurements are attributed to the repository records rather than presented as new website benchmark claims.

## Explanatory guide expansion

Expanded the language, UI, data and tooling guides from brief feature descriptions into explanations of purpose, usage, execution flow and common mistakes. Added source-build onboarding, input bindings through list rows, enum-driven UI, optional handling, typed errors, task ownership, worker boundaries, navigation, dark-mode tokens, persistence, files, HTTP retry policy, JSON decoding and test isolation. Existing supplied snippets remain unchanged; 22 focused excerpts are copied from the language spec, examples, runtime test apps and standard library declarations. Their inclusive source line ranges are recorded beside the snippets.

Reviewed game changes through `fd93da0`: runtime, renderer and initial iOS integration are described as development work, with remaining platform and audio work called out. The games guide now lives under In development rather than marking all game functionality as future work.

Validation for this content revision:

- `npm run check` and `npm run report:todos` pass. Seven content TODOs remain for unreleased or unverified workflows.
- All five repository examples type-check and remain formatted; all four headless app UI tests pass.
- Eight standalone documentation samples type-check. The basics statements type-check inside their documented function scope. The files example from the runtime tests also type-checks. Declaration and member excerpts are reference fragments rather than standalone programs.
- All 22 focused excerpts match their source after removal of common indentation. All 44 authored guides have resolving internal guide links, with no empty Reference details sections or prohibited dashes.
- Seven expanded guides were checked at 1440 x 1000 and 390 x 844 with no page-level horizontal overflow, unresolved status macros or browser page errors. Desktop Bindings and dark mobile HTTP screenshots were visually inspected.
- All 44 Markdown exports return HTTP 200, expand their snippets and contain no unresolved substitutions. Local search for two-way binding returns the expanded Bindings guide; its outline links resolve. The games card displays its partial implementation status.

Lighthouse scores above belong to the earlier motion revision; they were not rerun for this prose expansion. No native host build, device installation or store upload was performed for this content revision.

## Native integration and view options refresh

Fetched `origin` and reviewed the 13 commits after `1d4203b` through `c577a06` (origin/main at review time). The existing one-line working-tree edit in `docs/02-language.md` was preserved. Updated site availability, games and asset handling, native module contracts and source layout, phone APIs, native build notes, tests and driver guidance. Added Platform interactions and Device APIs guides. Root architecture, roadmap, DX and host/example documentation now describe the implemented slices without completing unrecorded device exit criteria.

Validation for this revision:

- `npm run check` passes, and the TODO report is regenerated.
- All 29 focused excerpts match their current source line ranges. The new full Payees and native Demo snippets type-check, as do their original runtime fixtures.
- All five repository examples type-check and remain formatted; all four headless example UI tests pass.
- `cargo test -p kente-runtime`: 36 passed, one existing ignored test. This includes game, native bridge, refresh, row actions, search and selection behavior.
- `cargo test -p kente-cli bindings::tests`: all three Swift/Kotlin generation and missing-implementation tests pass.
- The 46 authored guide sources have valid page references, snippet includes and navigation entries, with no prohibited dashes. `git diff --check` passes.

Browser validation used an isolated local Chrome session because the shared browser profile was busy. Checked Home, Platform interactions, Device APIs, Native modules, Games, App configuration and Driving an app at 1440 x 1000 and 390 x 844 in light and dark mode: 28 route/viewport/theme checks, no page-level horizontal overflow, unresolved substitutions or browser page errors. Header search coordinates match across routes. Local search for SoundPool finds Device APIs, the interaction outline links resolve and the native module card no longer carries a Coming later badge. All 46 indexed Markdown exports return HTTP 200 with snippets and substitutions expanded. Desktop and dark mobile screenshots were visually inspected; detailed local results are in `artifacts/refresh-browser-checks.json`.

No native release archive, custom Swift/Kotlin compilation, phone install, device performance run or store upload was performed for this documentation revision. Earlier Lighthouse and device records remain historical checks.

## Tabs, icon mapping and Bank refresh (5 December)

Reviewed local commits after `0246a58` through `affc392`: labelled Tab declarations, iOS system tab-bar layout, mapped Material glyphs on Android/web, and the roadmap's completed SwiftUI/Compose integration criterion. Fetching origin found its main branch still at `c577a06`; this revision documents the local implementation through `affc392` rather than claiming all those changes were already pushed.

Added a Tabs and icons guide, a Bank walkthrough on Examples, and `examples/bank/README.md`. Expanded app/indexed bindings and keyword theme-token explanations. Linked the real native chart implementations and corrected active status notes: the native-view criterion is recorded complete, while low-end Dodge performance remains open. The game TODO now asks only for the remaining game performance run. Existing supplied samples are unchanged. Six new Bank excerpts are verbatim slices of the recorded revision; the manifest now records a revision per excerpt.

Validation for this revision:

- `npm run check` passes, and `npm run report:todos` refreshes the seven remaining content TODOs.
- All six repository examples type-check and remain formatted. All 15 headless app UI tests pass, including Bank's 11.
- `cargo test -p kente-layout a_long_screen_in_a_tab_stays_above_the_bar` passes, including the full-height floating-bar cases and component nesting.
- `cargo test -p kente-native-tests ui_tests_pass_on_both_backends` passes for the VM and generated Rust suites, including Bank.
- All 35 focused excerpts match their exact source revision and line range. All ten documented icon names appear in the shared generator mapping. Navigation, snippet includes and guide links resolve across the 47 authored guides, and `git diff --check` passes.

An isolated Chrome production-preview check covered Home, Docs, Tabs and icons, Bindings, Native modules and Examples at 1440 x 1000 and 390 x 844 in light and dark mode: 24 route/viewport/theme checks with no page-level horizontal overflow, unresolved substitutions or browser page errors. Search coordinates remain equal across routes. Liquid Glass search results include the new guide; its outline, previous/next links and 5 December update date work. The Bank anchor resolves. All 47 indexed Markdown exports return HTTP 200 with their excerpts expanded. The desktop tab guide and dark mobile Bank section were visually inspected. Detailed local QA output is in `artifacts/tabs-browser-checks.json`.

The roadmap's phone integration result is attributed to its existing record. This documentation refresh performs no new phone installation, native chart release build, device benchmark or store upload. Earlier Lighthouse scores remain historical.

## Before public deployment

Set the real public origin in `site.config.json`. Confirm the licence. Keep the install command unset until a real installer is available. Remaining reference content is intentionally marked with TODOs, as requested. No public hosting deployment was performed.

## Commit preparation

Rechecked the production site build and all six current repository examples before this documentation commit. Updated the native fixture excerpts to `1fe045d` and the Kotlin list-binding description to match the newer generator. All 29 excerpts match their recorded source revisions; the provenance manifest pins those revisions so later edits do not invalidate its line references. Separate working-tree compiler edits are excluded from this documentation commit.
