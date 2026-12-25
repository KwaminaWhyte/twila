# Verification

## 25 December 2026: plain landing page, theme and docs copy

The landing page, theme and docs index were rewritten, and the prose of about 100 docs and example pages was line-edited. Code samples, snippets and command output were kept, checked against git by script. Facts found wrong on the way were corrected against the code: 56 MCP tools, 7 files in Natter, 6 tutorial steps, 12 Home tests in Ridge Bank, and what the contact picker returns.

- `npm run check` passes: 518 excerpts match, types check, the site builds. All 10,139 internal links and anchors in the built pages resolve.
- Looked at `/`, `/examples`, `/examples/ridge-bank`, `/docs/`, `/docs/state`, `/docs/introduction` and the 404 page at 1280, 820, 390 and 360 wide, light and dark. None scrolls sideways. The code tabs work with the arrow keys.
- axe (WCAG 2 A and AA, 2.1 AA) reports nothing on `/`, `/docs/`, `/docs/state`, `/docs/cli`, `/examples`, `/examples/todos` and the 404 page, light and dark.
- Not rerun: Lighthouse. The results below are for the earlier design.

## Earlier design

Verification records from 4 and 5 December 2026 use Node.js 24.13.0, VitePress 1.6.4 and local Chrome. Compiler and native host code were not changed by this website task. Website verification and repository checks are recorded separately below.

## Visual revision

Inspected the live Elysia landing page and table of contents in a browser. Revised the system sans stack, heading weights and spacing, centered hero, woven ribbon emblem, quiet section dividers, rounded cards and documentation introduction panels. Twila copy and code samples remain unchanged.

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

- Counter, Todos, Checkout and the E0204 text match the supplied brief exactly. Notes matches `examples/notes.twl` at pushed commit `f1febfd` exactly.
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
cargo run -p twila-cli -- check examples/
cargo run -p twila-cli -- fmt --check examples/
```

At the initial website commit, all four root examples type-checked and were formatted. Workspace tests passed, including the VM and generated Rust test suites. Cargo reported an existing output filename collision between the syntax and MIR `dump` examples; it did not prevent the tests from passing. No new device or native performance measurements were performed for that commit.

## Documentation refresh after the Notes pushes

Fetched `origin` and reviewed pushed commits `6f2e409` and `f1febfd`. The docs now cover launch-specific ID seeding, API redirects before Android's first screen, the offline Notes retry loop and device-driver commands. The S24 demo result is attributed to the existing device record; the Pixel 8a exit check remains open.

The existing local compiler checked and formatted all five root examples, and all four UI tests passed, including the Notes test with its companion mock. `npm run check` passed after the documentation changes. The Lighthouse and browser results above now describe the later motion and navigation revision. The Notes text update itself did not require a new visual audit. No new phone run was performed.

## Platform and build documentation refresh

Reviewed the pushed source through `50163f3`, including iOS dev mode, native UI tests, platform-aware driving, app metadata and App Store export/upload options. The site now labels Android and iOS as available in development. The platform summary and availability lists live in `site.config.json`; the hero, docs status, social card and AI index read that shared status.

Added app-configuration and E0708 guides, expanded the iOS, testing and CLI guides, and corrected Android-only crash collection. The TOML snippet is copied exactly from the iOS host README. The original Twila samples are unchanged. Navigation metadata no longer duplicates the Markdown page prose.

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
- `cargo test -p twila-runtime`: 36 passed, one existing ignored test. This includes game, native bridge, refresh, row actions, search and selection behavior.
- `cargo test -p twila-cli bindings::tests`: all three Swift/Kotlin generation and missing-implementation tests pass.
- The 46 authored guide sources have valid page references, snippet includes and navigation entries, with no prohibited dashes. `git diff --check` passes.

Browser validation used an isolated local Chrome session because the shared browser profile was busy. Checked Home, Platform interactions, Device APIs, Native modules, Games, App configuration and Driving an app at 1440 x 1000 and 390 x 844 in light and dark mode: 28 route/viewport/theme checks, no page-level horizontal overflow, unresolved substitutions or browser page errors. Header search coordinates match across routes. Local search for SoundPool finds Device APIs, the interaction outline links resolve and the native module card no longer carries a Coming later badge. All 46 indexed Markdown exports return HTTP 200 with snippets and substitutions expanded. Desktop and dark mobile screenshots were visually inspected; detailed local results are in `artifacts/refresh-browser-checks.json`.

No native release archive, custom Swift/Kotlin compilation, phone install, device performance run or store upload was performed for this documentation revision. Earlier Lighthouse and device records remain historical checks.

## Tabs, icon mapping and Bank refresh (5 December)

Reviewed local commits after `0246a58` through `affc392`: labelled Tab declarations, iOS system tab-bar layout, mapped Material glyphs on Android/web, and the roadmap's completed SwiftUI/Compose integration criterion. Fetching origin found its main branch still at `c577a06`; this revision documents the local implementation through `affc392` rather than claiming all those changes were already pushed.

Added a Tabs and icons guide, a Bank walkthrough on Examples, and `examples/bank/README.md`. Expanded app/indexed bindings and keyword theme-token explanations. Linked the real native chart implementations and corrected active status notes: the native-view criterion is recorded complete, while low-end Dodge performance remains open. The game TODO now asks only for the remaining game performance run. Existing supplied samples are unchanged. Six new Bank excerpts are verbatim slices of the recorded revision; the manifest now records a revision per excerpt.

Validation for this revision:

- `npm run check` passes, and `npm run report:todos` refreshes the seven remaining content TODOs.
- All six repository examples type-check and remain formatted. All 15 headless app UI tests pass, including Bank's 11.
- `cargo test -p twila-layout a_long_screen_in_a_tab_stays_above_the_bar` passes, including the full-height floating-bar cases and component nesting.
- `cargo test -p twila-native-tests ui_tests_pass_on_both_backends` passes for the VM and generated Rust suites, including Bank.
- All 35 focused excerpts match their exact source revision and line range. All ten documented icon names appear in the shared generator mapping. Navigation, snippet includes and guide links resolve across the 47 authored guides, and `git diff --check` passes.

An isolated Chrome production-preview check covered Home, Docs, Tabs and icons, Bindings, Native modules and Examples at 1440 x 1000 and 390 x 844 in light and dark mode: 24 route/viewport/theme checks with no page-level horizontal overflow, unresolved substitutions or browser page errors. Search coordinates remain equal across routes. Liquid Glass search results include the new guide; its outline, previous/next links and 5 December update date work. The Bank anchor resolves. All 47 indexed Markdown exports return HTTP 200 with their excerpts expanded. The desktop tab guide and dark mobile Bank section were visually inspected. Detailed local QA output is in `artifacts/tabs-browser-checks.json`.

The roadmap's phone integration result is attributed to its existing record. This documentation refresh performs no new phone installation, native chart release build, device benchmark or store upload. Earlier Lighthouse scores remain historical.

## Navigation presentation, screen results and leave guards (7 December)

Documented commits `97d7f16`, `6515cec` and `47baac1`: `Screen(presentation:, transition:)` and `go ... as`, `screen ... returns T` with `back with` and `await go`, and `Screen(confirmLeave:)` with `TestApp.goBack()`, `TestApp.dismiss()`, `twila drive back` and `twila drive dismiss`. Updated Navigation and screens, Async, Tests, Driving an app, Built-in views, Platform interactions and the error index, and added E0306 and E0307 pages.

Validation for this revision:

- Five new Bank excerpts are verbatim slices of `47baac1`; `twila check examples/` passes (20 files) and Bank's 18 headless tests pass, including "leaving a half-typed payment asks first".
- `e0306-home.twl` and `e0307-pick.twl` are whole apps; `twila check` reports exactly the stored E0306 and E0307 output, and each checks clean once fixed as the page says.
- A scratch app using every documented form (`presentation:`, `transition:`, `go ... as .fullScreen`, `returns`, `back with`, `await go`, `confirmLeave:`) type-checks, and its tests using `goBack()`, `dismiss()`, Discard and Keep editing pass. The documented `twila drive back` / `dismiss` sequence was run against it in a headless session.
- `npm run check` passes; the new anchors resolve in the built pages and `llms.txt` lists the two new error pages.

Not checked: a browser or device pass of the rendered pages. `twila drive help` does not list `back` and `dismiss` yet; the Drive page says so.

## Tab selection, tab badges and drive commands (7 December)

Documented commit `3b9c21f`: `Tabs(selection: Binding<Int>?)`, `Tab(badge: String?)`, tapping the tab showing to scroll back to the top, `twila drive help` listing back, dismiss, refresh and swipe, refresh and swipe in headless and web preview sessions, and E0306 for `await go` no longer offering a fix-it. Updated Navigation and screens, Tabs and icons, Built-in views, Tests, Driving an app, Platform interactions and E0306. This supersedes the drive help note in the previous entry.

Validation for this revision:

- Every `twila` result below comes from a release build of a clean `git archive` of `3b9c21f`. The repository's own `target/release/twila` predated the commit, and its working tree had uncommitted compiler changes, so it was not used for the final run.
- Four new Bank excerpts (`bank-main-tabs.twl`, `bank-app-tab.twl`, `bank-manage-cards.twl`, `bank-badge-test.twl`) are verbatim slices of `3b9c21f`; `twila check examples/` passes (20 files), `twila fmt --check examples/` passes, and Bank's 19 headless tests pass, including "a frozen card shows on the Cards tab and Home links to it".
- `twila check` on `e0306-home.twl` reports exactly the updated `e0306.txt`, with no `help: remove await` block. Removing `await` still checks clean; `let rate = go Rates()` fails with E0126, as the page says.
- A scratch app using `Tabs(selection: $app.tab)`, `Tab(badge:)` with a `String?` function returning `none`, and a button setting the binding type-checks; its tests confirm that setting the binding switches tab and that tapping a tab sets the binding.
- `twila drive help` lists `back`, `dismiss`, `refresh` and `swipe`. In a headless session on the Payees fixture, `twila drive refresh`, `swipe "Kofi" "Star"` and `swipe "★ Kofi" "Delete"` succeed.
- `npm run check` passes; the new Tabs and icons and Tests anchors render, and the built E0306 page no longer shows the fix-it.

Not checked: a browser or device pass of the rendered pages, the tap-to-top scroll and badge appearance on a phone or in the web preview, and drive refresh and swipe through a running web preview. `bank-tabs.twl` (`affc392`) stays in the manifest but no page includes it now.

## Screen bar buttons and bar styles (7 December)

Documented commit `2e637d7`: `Screen(leading:, trailing:)` for your own buttons at either end of the screen's bar, and `Screen(bar:)` with the `ScreenBar` enum (`.standard`, `.large`, `.hidden`, `.transparent`). Added "Shape the screen's bar" to Navigation and screens, Screen rows and a `ScreenBar` table to Built-in views, and "Tap a bar button" to Tests.

Validation for this revision:

- HEAD was `2e637d7` with no working-tree changes outside `site/`, so the repository's `target/release/twila` (rebuilt with `cargo build --release -p twila-cli`, already current) was used.
- Three new Bank excerpts (`bank-bar-trailing.twl`, `bank-bar-large.twl`, `bank-bar-test.twl`) match `git show 2e637d7:examples/bank/screens/payments.twl` at the recorded lines; `twila check examples/` passes (20 files), `twila fmt --check examples/` passes, and Bank's 20 headless tests pass, including "the bar's Add starts a new recipient".
- A scratch app using `bar:` with all four values, `leading:` and `trailing:` type-checks, and its test confirms a trailing button whose label reads state re-renders after a tap and that a leading button can be tapped by label.
- `npm run check` passes; the `#shape-the-screen-s-bar` and `#tap-a-bar-button` anchors render and the links to them from Built-in views and Tests resolve.

Not checked: a browser or device pass of the rendered pages, and how each bar style looks on iOS, Android or the web preview.

## Links that open the app (7 December)

Documented commit `dfdd9d5`: `scheme` and `domains` in twila.toml, the app's `on open(link)` with `Link` (`url`, `path`, `query`), text patterns in `match` (`"card/{last4}"`), E0131, checked `app.fn(...)` calls from screens, `TestApp.open(url)` and `twila drive open URL`. Added a Links page (in the sidebar after Tabs and icons, linked from Navigation and screens) and an E0131 page; updated Match, App configuration, Tests, Driving an app, the error index and the `llms.txt` overview.

Validation for this revision:

- Every `twila` result below comes from a release build of a clean `git archive` of `dfdd9d5`. The repository's `target/release/twila` was current at the start, but uncommitted compiler and example changes appeared in the working tree during this work (Bank's payments.twl then failed with E0202 for `expands:`), so they were kept out of the final run.
- Six new excerpts (`bank-open-link.twl`, `bank-link-signin.twl`, `bank-link-test.twl`, `bank-twila.toml`, `link-api.twl`, `links-match.twl`) match `git show dfdd9d5` at the recorded lines. `links-match.twl` is the language reference's fragment and calls a `showCard` it does not declare, so it is not checked on its own; the Bank excerpts are checked as part of Bank.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 21 headless tests pass, including "a card link waits for sign-in, then opens the card".
- `e0131-links.twl` is a whole app; `twila check` reports exactly the stored `e0131.txt` (both E0131 cases, nothing else), and with the two patterns fixed as the page says it checks clean. Both files are formatted.
- A scratch app's test confirms the documented behaviour: a plain text pattern (`"settings"`), `https://shop.example/card/9967/` giving path `card/9967`, `card/` falling through to `_`, `%20` decoding and `link.query["ref"]`. A text `match` without `_` reports E0209. A scratch screen calling `app.add("two")` and `app.missing()` fails the check with E0201 and E0102.
- The documented drive sequence (`launch examples/bank/bank.twl`, `open "ridge://card/9967"`, PIN, Sign in, `wait "Freeze card"`) passes in a headless session. `twila drive open` on an app without `on open(link)` fails with "the app has no `on open(link)` to open a link with". `twila drive help` lists `open <url>`.
- `npm run check` passes; the Links and E0131 pages build, the `#open-a-link`, `#match-text-with-a-pattern`, `#route-with-a-text-pattern` and `#open-the-app-from-links` anchors render, and `llms.txt` lists E0131 and Links. `git diff --check` passes.

Not checked: a browser or device pass of the rendered pages; a link opening a built app on iOS or Android; `twila drive open` against a web preview or phone dev host; and the generated plist, entitlements and manifest, which are described from the `dfdd9d5` builder source rather than a release build.

## Expanding sheets and Android drag to close (7 December)

Documented commit `35148c0`: `Screen(presentation: .sheet, expands: true)`, a sheet that rests at the half stop, drags up to full height and back, and closes on a drag down from half (iOS, Android, and a grabber in the web preview that is dragged or tapped). Android modals and sheets now drag down to close as on iOS, and a `confirmLeave:` guard still asks first. Updated the presentation table and added an expanding sheet paragraph in Navigation and screens, added the `expands: Bool` row and mention in Built-in views, and updated the drag behaviour per platform in Platform interactions.

Validation for this revision:

- HEAD was `35148c0` with no working-tree changes outside `site/`, so the repository's `target/release/twila` (`cargo build --release -p twila-cli`, already current) was used.
- `bank-pick-payee.twl` was re-sliced from `git show 35148c0:examples/bank/screens/payments.twl` lines 61-70 (same range, the Screen line now ends `expands: true) {`) and its manifest revision updated. All 53 manifest excerpts match their recorded revisions and line ranges. The excerpt is included by Navigation and screens, E0306 and E0307.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 21 headless tests pass.
- `e0306-home.twl`, `e0307-pick.twl` and `e0131-links.twl`, each checked alone under its stored file name, report exactly the stored diagnostics apart from the trailing summary line.
- `npm run check` passes; the built Navigation, Built-in views and Platform interactions pages and the `public/docs/navigation.md` export contain the new `expands` text and the updated excerpt.

Not checked: a browser or device pass of the rendered pages, and the drag behaviour itself on iOS, Android or the web preview, which is described from the `35148c0` commit, language reference and `core.twl` comments.

## Animation (7 December)

Documented commit `027dd1c`: `animate(style: Animation = .smooth, duration: Float = 0) { change }` and the `Animation` styles `.smooth`, `.spring`, `.bouncy` and `.quick`. Added an Animation page (in the sidebar after Reactivity, before State and stored state) covering the call, the styles and their default lengths, what animates on each platform, what is not available yet (disappear transitions, appear and disappear transitions for `if` and `for` views, single-property animation, gestures on any view), reduced motion, and tests. Linked it from Built-in views and Reactivity, and updated the Reactivity and State prev/next links.

Validation for this revision:

- Every `twila` result below comes from a release build of a clean `git archive` of `027dd1c`. The repository's `target/release/twila` was current, but the working tree had uncommitted compiler and host changes (a `transition:` view argument and `Transition.scale` in `core.twl`, plus iOS and Android renderer edits), so they were kept out of the run.
- Three new excerpts (`bank-animate.twl`, `animation-api.twl`, `animate-api.twl`) match `git show 027dd1c` at the recorded lines; all 56 manifest excerpts match their recorded revisions and line ranges.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 21 headless tests pass.
- A scratch app using `animate { }` with no arguments, all four styles, `duration: 0.5` and `duration: 0` checks clean and is formatted; its headless test confirms the state change and the view it brings in are visible straight after each tap. `animate(.slow)` fails with E0210 (`Animation` has no case `.slow`).
- The default lengths (0.35, 0.5, 0.6 and 0.2 seconds), the per-platform behaviour, new views fading in on iOS and Android only, and the reduced-motion settings are read from the `027dd1c` iOS, Android and web preview host source.
- `npm run check` passes; the Animation page builds, `llms.txt` and the docs index list it, and the links from Built-in views, Reactivity and State resolve. `git diff --check` passes.

Not checked: a browser or device pass of the rendered pages, and the animations themselves on iOS, Android or the web preview, including reduced motion.

## View transitions (7 December)

Documented commit `d10075a`: `transition:` on any view (`.platform`, which is a fade for a view, `.fade`, `.slide`, `.slideUp`, `.scale`, `.instant`) and the new `Transition.scale`. Moved appear and disappear transitions out of "Not yet" on the Animation page and added a "Show and hide a view" section: the offstage states (fade, 32 pt from the trailing edge, 24 pt up, 85% scale), 0.3 s in and 0.2 s out, with or without `animate`, only for a parent already on screen, and reduced motion. Added an "Any view" `transition:` row to the Built-in views argument table (there is no separate shared view arguments table) and corrected its "Views take no animation argument" line; added a pointer from Navigation and screens; updated the Animation description in the sidebar and `llms.txt`.

Validation for this revision:

- HEAD was `d10075a` with no working-tree changes outside `site/`, so the repository's `target/release/twila` (`cargo build --release -p twila-cli`, already current) was used.
- `bank-animate.twl` was re-sliced from `git show d10075a:examples/bank/screens/cards.twl` lines 44-49 (same range; the card number `Text` now ends `transition: .slideUp)`). New excerpt `transition-api.twl` is `enum Transition` from `core.twl` lines 333-347 at `d10075a`. All 57 manifest excerpts match their recorded revisions and line ranges.
- `.scale` on screens: `Screen(transition: .scale)` type-checks, but the iOS and Android screen code (`style()` and the push and pop animations) and the web preview's screen CSS only handle `.platform`, `.slide`, `.fade`, `.slideUp` and `.instant`; `.scale` falls through to their default. The pages therefore say `.scale` is for views.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 21 headless tests pass.
- A scratch app giving `transition:` with all six cases to `Text`, a `Stack` and `for` rows checks clean; its headless test confirms shown views are visible and hidden ones are gone straight away, both with and without `animate(.spring)`. `transition: .bounce` fails with E0210 (`Transition` has no case `.bounce`).
- The offsets, durations, the parent-on-screen condition and the reduced-motion checks are read from the `d10075a` iOS (`UIKitRenderer.swift`), Android (`ViewRenderer.kt`) and web preview (`web.html`) source.
- `npm run check` passes; the `#show-and-hide-a-view` anchor renders and the links to it from Built-in views and Navigation and screens resolve; `public/docs/animation.md` contains the updated excerpt. `git diff --check` passes.

Not checked: a browser or device pass of the rendered pages, and the transitions themselves on iOS, Android or the web preview, including reduced motion.

## Docs overhaul: structure, wording and checked samples (7 December)

Rewrote every docs page against `22e2d84` for a learning path: Get started (What is Twila?, Install and run, a new five-step tutorial), the language, building UI, data and network, test and debug, ship, games and native code, reference, agents, coming later and community. Each page opens with its purpose and an example and ends with a Next link; prev and next links follow the sidebar order. Merged `key-ideas` into the introduction, `llms` into agents and `github` into contributing, and removed them. Added a glossary and a standard library reference; built-in views and the standard library tables were checked by hand against `crates/twila-types/std/core.twl`. The error index lists all 57 `twila explain` codes. The home page gained a build, run, test section.

- Samples: every whole program under `snippets/standalone/` and `snippets/tutorial/` passes `twila check` and `twila fmt --check` alone in its own temporary folder, and those with tests pass `twila test`. The tutorial steps are slices of `tutorial/final.twl`, whose test passes. Other whole programs (counter, todos, checkout, notes, themed app, background app, payees, native demo) pass `twila check`; the three error samples give their recorded codes.
- Excerpts: all 51 manifest rows match their recorded revisions with common indentation removed. Ten unused excerpts were removed.
- Text: no em or en dashes in `site/docs`, the theme or the scripts; filler words removed.
- Links: 3,604 internal links and anchors in the built site resolve.
- Build: `npm run check` passes; `npm run report:todos` refreshed `TODOS.md`.
- Visual: the home page build, run, test section at 1280 px, the docs index at 1280 px, and the tutorial at 390 px in dark mode, with no horizontal overflow (`.playwright-mcp/docs-overhaul-*.png`).

Not documented on purpose: gestures (`Drag`, `Pinch`, the TestApp gesture methods and drive gesture commands from `22e2d84`) have a placeholder section in Animation and TODO comments; `opacity`, `scale`, `rotation` and `offset` appear only in the view arguments table. Found while checking, outside the site: `go` from an app's own `view` replaces the root, so `back` doesn't return; `.with(...)` checks but fails at run time; `?.` method calls fail with E0203; `Map` count, isEmpty, keys and values give `none`; `crypto.sha256` isn't available headless; `x == none` is E0205; `docs/02-language.md` uses `app` as a test variable name, which is E0126.

## Gestures, moving views and context menus (7 December)

Documented commits `22e2d84` (gesture handlers on components; `opacity:`, `scale:`, `rotation:` and `offset:` on any view; a component's `on tap` now runs on a real touch, not only through `twila drive`) and `d1ef21e` (`menu:` on any view). Animation gained "Move a view after layout" and filled "Gestures" (handler table, `Drag` and `Pinch`, platform behaviour, a "Test a gesture" table), with a new whole program `standalone/gestures.twl`: a card that follows a drag, springs back on `dragEnd` and grows on a double tap. Search, refresh and input gained "Context menus" with Ridge Bank's `TxnRow` and its menu test. Updated the argument tables in Built-in views and Views and layout (`menu`, links for the four movement arguments), the component paragraph in Views and layout, the standard library (a Gestures section for `Drag`, `Pinch`, `Direction`; six new `TestApp` rows), Tests (five rows), Driving an app (six commands and a "Gestures and menus" section) and the CLI drive row. Sidebar and `llms.txt` descriptions for Animation and Search, refresh and input name the new topics. The four gesture TODO comments the overhaul left (Animation, Built-in views, standard library, drive) are gone.

Validation for this revision:

- HEAD was `d1ef21e`. Uncommitted compiler edits (`twila-mir`, `twila-types`, `twila-vm`) appeared in the working tree during the run, so every `twila` result below was rerun with a release build of a clean `git archive` of `d1ef21e`, and matched the repository build.
- Four new excerpts (`gesture-api.twl`, `move-api.twl` from `core.twl`; `bank-txn-menu.twl` from `examples/bank/components.twl` lines 32-50; `bank-menu-test.twl` from `examples/bank/screens/activity.twl` lines 62-68), all at `d1ef21e`. All 55 manifest excerpts match their recorded revisions and line ranges with common indentation removed.
- `standalone/gestures.twl`, alone in a temporary folder, passes `twila check`, `twila fmt --check` and `twila test`. Every other standalone and tutorial program still checks and is formatted (`tutorial/final-test.twl` is a test-only slice, as before), and every standalone test passes.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 22 headless tests pass, including the new menu test.
- Drive verbs were run against the gestures sample and scratch apps: `drag "Pull me" 0 120` then `wait "Last pull: 120"`, `doubleTap`, `pinch`, `swipe <text> right`, `menu Rent Copy`; the error texts quoted on the pages (``nothing with `on longPress` shows "Pull me"``, `the menu of "Rent" has "Copy", "Delete", not "Share"`) are copied from real runs. `on drag` in an `app` gives E0107.
- Platform behaviour (UIKit recognizers, Android detectors, web preview pointer events with a 500 ms long press and Ctrl plus wheel for pinch, fast drag end as a swipe; iOS context menu, Android popup menu, web popup on right-click or long press) is read from the two commits and `web.html`.
- `npm run check` passes; `npm run report:todos` refreshed `TODOS.md`; 3,212 internal links and anchors in the built site resolve; no em or en dashes in `site/docs`, the navigation or this file; `git diff --check` passes.

Found while checking, outside the site, and noted on the pages with TODO comments:

- `app.swipe("Card", to: .right)` (the form in `docs/02-language.md` and `core.twl`) fails with `no list row shows "Card"`; only `swipe("Card", action: "", to: .right)` reaches `on swipe`. The pages show the working form and say why. `twila drive swipe <text> <dir>` works.
- `twila test` panics in taffy (`taffy_tree.rs:800`, `Option::unwrap()` on `None`) when a menu button removes a `Text` that has its own `menu:` from a `for`. The same menu on a `Row` around the `Text` works. Context menus advises a container.

Not checked: a browser or device pass of the rendered pages, and the gestures, movement and menus themselves on iOS, Android or the web preview.

## Optional calls, `with`, maps, hashes, gesture fixes and sizing (7 December)

Documented commits `6071751` (`x?.method()`, `x == none`, `.with(field:)` on a type, Map `count`, `isEmpty`, `keys` and `values`, `crypto.sha256`, `back` to an app's own `view`), `57a0be5` (a `menu:` on a `Text` in a `for` can delete it; `swipe(label, to:)` without `action:`) and `c0cb673` (`place:` and `Place`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight`, `aspectRatio`, `Row(wrap:)`, `Text(lines:)`, `Stack` children in one cell). Views and layout gained "Size and place a view" with a new whole program `standalone/placing.twl` (a card with a count badge in its corner, wrapping tags, a 16:9 banner, a trailing button) and four argument rows; its sidebar and `llms.txt` description name sizing and placing. Built-in views gained `Row(wrap:)`, `Text(lines:)`, the `Stack` note, five shared argument rows and `Place`. The standard library gained a Layout section for `Place`, a Map example and a `crypto.sha256` example, and lost the `action: ""` advice. Optionals now shows `?.` method calls (the sample's `reach` uses `c.email?.lowercase()`) and a "Check for `none`" section. Types uses `todo.with(done: true)` for a changed copy. Navigation says `go` from an app's own view can come `back`. Animation and Tests use `swipe("Pull me", to: .right)`. Context menus no longer warns about a menu on a `Text`. All seven TODO comments these fixes answered are gone.

Validation for this revision:

- HEAD was `c0cb673`; `cargo build --release -p twila-cli` built the CLI used below.
- A scratch app and test confirmed each fix before it was documented: `?.lowercase()` and `?.trim()` on present and missing values, `== none` and `!= none`, `with(done: true)` leaving the original as it was, Map `count`, `isEmpty`, `keys` (in insertion order on the headless host) and `values`, `crypto.sha256("abc").hex`, `swipe("Swipe me", to: .right)` reaching `on swipe`, a `Text` menu's Delete removing it from a `for`, and `go` then `goBack()` from an app's own `view`.
- Every program under `snippets/standalone/` (13, including the new `placing.twl` and the changed `optionals.twl`) passes `twila check` and `twila fmt --check` alone in its own temporary folder, and the 11 with tests pass `twila test`. The tutorial steps and `tutorial/final.twl` check and are formatted, and the final test passes.
- No new excerpts; all 55 manifest excerpts match their recorded revisions and line ranges with common indentation removed.
- `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 24 headless tests pass.
- `npm run check` passes; `npm run report:todos` refreshed `TODOS.md`; 3,628 internal links and anchors in the built site resolve; no em or en dashes in `site/docs`, the navigation or this file; `git diff --check` passes.

Found while checking, outside the site:

- `aspectRatio: 16 / 9`, the form in `docs/02-language.md` and the `core.twl` comment, is E0201 ("this should be a `Float`, but it's an `Int`"), and its fix-it suggests `16 / 9.toFloat()`. The pages write `16.0 / 9.0`.

Not checked: a browser or device pass of the rendered pages, and how `place:`, wrapping, size limits and `lines:` draw on iOS, Android or the web preview.

## Gradients, material, markdown text, text size and `16 / 9` (7 December)

Documented commit `7aa91d7`. Theming gained "Gradients and material" (`gradient(from, to:, toward:)` with any `Place`, theme colors in it; `.material`, blurred on iOS and the web preview, a see-through surface on Android), "Markdown text" (the five marks, a tap opens the first link, tests match the words as shown) and "Text size" (dynamic type on iOS and Android, live, layout makes room). It now says `.onPrimary`, `.surface`, `.background`, `.line` and `.text` resolve on every host; its sidebar and `llms.txt` description name the new sections. The new whole program `standalone/colors/colors.twl`, in its own folder, shows a gradient card with a `.material` balance chip in a corner and a markdown line. Built-in views gained `Text(markdown:)` and the gradient and material note on `background`; the standard library gained `gradient`. Views and layout, Built-in views and `standalone/placing.twl` now write `aspectRatio: 16 / 9`, and Views and layout says why it's a `Float`.

Validation for this revision:

- HEAD was `7aa91d7`; `cargo build --release -p twila-cli` built the CLI used below.
- Every program under `snippets/standalone/` (14, including the new `colors/colors.twl` and the changed `placing.twl`) passes `twila check` and `twila fmt --check` alone in its own temporary folder, and the 12 with tests pass `twila test`. The colors test fails, as it should, when it looks for the line with its `**` marks.
- A scratch app with `Column(aspectRatio: 16 / 9) {}` checks without errors, so the E0201 noted in the previous entry is fixed.
- No new excerpts; the manifest is unchanged.
- `twila check examples/` passes (20 files) and `twila fmt --check examples/` passes.
- `npm run check` passes; `npm run report:todos` refreshed `TODOS.md`; 4,034 internal links and anchors in the built site resolve; no em or en dashes in `site/docs`, the navigation or this file; `git diff --check` passes.
- Gradient directions per host (CSS `linear-gradient`, Android `GradientDrawable.Orientation`, an iOS `CAGradientLayer`) and the material fallback on Android are read from the commit.

Not checked: a browser or device pass of the rendered pages, and how gradients, material, markdown text and large text sizes draw on iOS, Android or the web preview.

## Your own fonts, E0132 and `onPrimary` (7 December)

Documented commit `21c22a6`. Theming gained "Your own fonts": a `text` token names a font file after its size (`text brand = 30 Fraunces` uses `assets/Fraunces.ttf` or `.otf`, the `assets` folder beside the app's `.twl` files), the name matches the file exactly, one face per file with bold and italic made up when asked, a separate file (`FrauncesBold`) for a real bold, on iOS, Android and the web preview. The token table points to it, a line says text tokens' size, weight and italic show on the web preview too, and `onPrimary` is back in the list of colors that restyle the built-in controls. The new whole program `standalone/fonts/fonts.twl` has a folder of its own; the page shows the `assets` folder it needs instead of shipping font files. The new page E0132 (sample `e0132-theme.twl`, output `e0132.txt`) sits between E0131 and E0204 in the error pages' previous and next links, the error index and `llms.txt`. The sidebar and `llms.txt` description of Theming name fonts.

Validation for this revision:

- HEAD was `21c22a6`; `cargo build --release -p twila-cli` built the CLI used below.
- Every program under `snippets/standalone/` (15, including the new `fonts/fonts.twl`) passes `twila check` and `twila fmt --check` alone in its own temporary folder, and the 13 with tests pass `twila test`. `fonts.twl` was checked with macOS's Georgia and Georgia Bold copied in as `assets/Fraunces.ttf` and `assets/FrauncesBold.ttf`; without them it reports three E0132s, and with `Fraunces.otf` in place of `.ttf` it checks.
- `e0132.txt` is the real output of `twila check theme.twl` on `e0132-theme.twl`, with `assets/Fraunces.ttf` present, without the summary line. Changing `bodl` to `bold` checks without errors; removing the font file then reports E0132 for `Fraunces` with "add `assets/Fraunces.ttf` or `.otf`".
- Scratch checks: `Fruances` and `fraunces` each suggest `Fraunces`; `28 Fraunces bold` (font before weight) checks.
- `twila check examples/` passes (20 files) and `twila fmt --check examples/` passes.
- `npm run check` passes; `npm run report:todos` refreshed `TODOS.md`; 4,106 internal links and anchors in the built site resolve; no em or en dashes in `site/docs`, the navigation, the scripts or this file.
- How fonts load on each host (CoreText registration on iOS, a `Typeface` on Android, an `@font-face` in the web preview) and the `onPrimary` button change are read from the commit.

Found while checking, outside the site: `text d = 28 Fraunces FrauncesBold` checks without a word, and the runtime uses only the first font; a second font name could be an error.

Not checked: a browser or device pass of the rendered pages, and how the app's own fonts draw on iOS, Android or the web preview.

## Responsive layouts (7 December)

Documented commit `55ca02c`. Views and layout gained "Fit the screen: tablets and turned phones": `device.window()` with its four fields, views showing again when the window changes, Ridge Bank's one-argument `Grid(columns:)`, and a new whole program `standalone/window.twl` (a contact list beside a chat when `wide`, the list alone on a phone, with a test that resizes). App configuration gained `orientation` and `tablets` rows and a "Turning and tablets" section with `snippets/orientation.toml`. Tests gained a `resize` row and "A wider window" (the 390 by 844 headless default, skipped on a phone, the `N passed, M skipped` line) with the Bank excerpt `bank-resize-test.twl`. Dev mode gained "Turn the phone" (the web preview's Turn button; dev hosts always turn; the iOS dev host runs on iPad). Device APIs gained "The window"; the standard library gained `window()`, `Window` and the `resize` `TestApp` row. Sidebar and `llms.txt` descriptions of Views and layout and App configuration name the new topics.

Validation for this revision:

- HEAD was `55ca02c`; the release CLI built from it was used below.
- `standalone/window.twl`, alone in a temporary folder, passes `twila check`, `twila fmt --check` and `twila test` (2 passed). Every other standalone program still checks and is formatted.
- `bank-resize-test.twl` matches `examples/bank/screens/accounts.twl` lines 27-31. `twila check examples/` passes (20 files), `twila fmt --check examples/` passes and Bank's 26 headless tests pass.
- `orientation.toml` uses the keys and values `crates/twila-cli/src/config.rs` accepts; `twila check` doesn't read twila.toml, so it was not run through a release build.
- `npm run check` passes; the four new anchors resolve in the built pages; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, the Turn button, or a turned phone or iPad.

## Badge and Link (7 December)

Documented commit `779e7ed`. Views and layout gained "Badges and links": `Badge` in the theme's `primary` color, `background:` and `color:`, as wide as its words in a `Column`, `place: .topTrailing` over an icon in a `Stack`; `Link(..., to:)` opening web, `mailto:` and `tel:` links in the phone's own app, and the web preview following only `http`, `https`, `mailto` and `tel`. It shows a new whole program `standalone/badges.twl` and the Bank excerpts `bank-card-badge.twl` and `bank-help-links.twl`. Built-in views gained `Badge` and `Link` rows under Content. Driving an app says a tapped tab also switches in the `twila dev --web` preview. The sidebar and `llms.txt` description of Views and layout name badges and links.

Validation for this revision:

- HEAD was `779e7ed`; the release CLI built from it was used below.
- `standalone/badges.twl`, alone in a temporary folder, passes `twila check`, `twila fmt --check` and `twila test` (1 passed).
- `bank-card-badge.twl` matches `examples/bank/components.twl` lines 64-68 and `bank-help-links.twl` matches `examples/bank/screens/profile.twl` lines 18-21, with common indentation removed.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, and how badges and links draw on iOS, Android or the web preview.

## Toast, list refresh and icon variants (7 December)

Documented commit `526fbcf`. Views and layout gained "Toasts": `toast("Saved")` from any handler, above a tab bar, gone after 2 seconds plus a little per word (6 seconds at most), replaced by a newer toast, read out by screen readers, and a `Banner` for things the person must act on. It shows a new whole program `standalone/toasts.twl` and the Bank excerpt `bank-refresh-toast.twl`. The standard library lists `toast` under Global functions, and the `Banner` row in Built-in views points to it. Tests shows `bank-toast-test.twl`. Search, refresh and input says rows added above show when the person is at the top and stay out of view when they've scrolled down, with `anchor: .bottom` lists unchanged. Tabs and icons says a missing variant draws as its base name on Android and the web (`doc.text` as `doc`). The sidebar and `llms.txt` description of Views and layout name toasts.

Validation for this revision:

- HEAD was `526fbcf`; the release CLI built from it was used below.
- `standalone/toasts.twl`, alone in a temporary folder, passes `twila check`, `twila fmt --check` and `twila test` (1 passed). With the `toast` call removed, its test fails, so the `waitFor` sees the toast.
- `bank-refresh-toast.twl` matches `examples/bank/screens/activity.twl` line 46 and `bank-toast-test.twl` matches lines 61-65, with common indentation removed.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, and how toasts, refreshed lists and icon variants look on iOS, Android or the web preview.

## Maps and HTTP clients (8 December)

- `standalone/map.twl` and `standalone/rates/rates.twl` (with `rates.mocks.json`) were each checked with no errors or warnings, formatted and tested from their own empty folders with a release build at `71a5d5c`. The rates retry test fails when `retries: 3` is changed to `retries: 0`, so it exercises the 503 mock.
- `bank-api-client.twl`, `bank-forex-retry.twl` and `bank-offline-test.twl` match their recorded `6d761d6` lines, with common indentation removed.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, and how maps look on iOS, Android or the web preview.

## Secure storage, localization and device services (8 December)

- `standalone/secure.twl`, `standalone/handoffs.twl` and `standalone/greeting/greeting.twl` (with its `locales/fr.json` and `locales/ar.json`) were each checked with no errors or warnings, formatted and tested from their own empty folders with a release build at `9aa2c53`. The greeting tests fail without the `locales` folder; the handoffs resume test fails without `on resume`.
- `twila drive locale`, `twila drive permission notifications denied` and `twila drive handedOff` were run against the samples, and their output matches the Drive page.
- The twelve new Ridge Bank excerpts match their recorded `9aa2c53` lines, with common indentation removed. The E0133 output on the Secure storage page is what `twila check` prints for `tests/diagnostics/E0133_secure_without_stored.twl`.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, real permission prompts, Face ID, and how right-to-left screens look on iOS, Android or the web preview.

## A stack per tab (8 December)

Documented commits `43a55e6`, `ffad10a` and `3fc26a3`: `Tabs(stacks: true)`. Tabs and icons gained "A stack per tab" (pushes inside the tab showing, each stack kept, tapping the tab showing goes back to its first screen, modals and sheets still cover the bar, setting `selection:` brings its stack, per-platform table) and a test excerpt; Navigation and screens, Built-in views (`stacks:` row) and Tests point to it. The README status line now says C1 is done.

- `standalone/tabstack.twl` was checked with no errors or warnings, formatted and tested (4 passed) from its own empty folder with a release build at `3fc26a3`. With `stacks: true` removed, all four tests fail.
- `bank-main-tabs.twl` and the new `bank-tab-stacks-test.twl` match `examples/bank/screens/main.twl` at `43a55e6`, lines 6-29 and 67-78.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, and the tab stacks on iOS, Android or the web preview.

## Realtime, local database and release tooling (8 December)

New pages: Realtime and offline, Local database, Environments and secrets, Analytics and flags; Crash reports became Crash reports and logs. HTTP and JSON, Storage and files, State, App configuration (`icon`, `background`, `logo`, `[env]`, `[secrets]`), Tests, Driving an app (`pass`, `receive`), CLI (`build --env`), Standard library, Glossary and the Error index (E0214-E0217, E0220) were updated. `bank-check-alerts.twl` now matches `examples/bank/bank.twl` lines 68-81 at `605f8f5`.

- `standalone/chat`, `outbox`, `contacts`, `settings`, `reports` and `flags` were each checked with no errors or warnings, formatted and tested from their own empty folders with a release build at `605f8f5`. The chat tests fail without `chat.mocks.json`.
- `e0217.txt` and `e0220.txt` are what `twila check` prints for the changes recorded in the snippet manifest. The `twila drive` output on the Crash reports and Realtime pages was taken from runs of `reports.twl` and `chat.twl`.
- The new Ridge Bank excerpts match their recorded `605f8f5` lines, with common indentation removed.
- `twila drive flags` isn't accepted by the headless driver at `605f8f5`, so the pages don't mention it.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, sockets, the queue and the cache on iOS or Android, and the splash screen and adaptive icon on a phone.

## Shared views, Lottie, location, pickers, scanning and audio (8 December)

Documented ADR-031 and ADR-032 at `f4f94a2`, with `a80b049` (`twila drive tracked` and `flags` in dev sessions) and `ddd9093` (the web preview in the app's theme, and a labelled placeholder for an `extern component`). New page: Location, photos, scanning and audio. Animation gained "Fly a view between screens" and "Play a Lottie animation". Built-in views, Standard library, Tests, Driving an app, App configuration, Device APIs, Permissions, Dev mode, Native modules, Analytics and flags, Links, Views, CLI and the Glossary were updated. The README status line now says C2 is done and lists what C5 has.

- `standalone/nearby.twl`, `attach.twl`, `tickets.twl` and `voice.twl` were each checked with no errors or warnings, formatted and tested from their own empty folders with a release build at `f4f94a2`. `attach.twl`'s filming test fails when its expected `handedOff()` lines change.
- `standalone/device.twl` failed its cancelled-photo test at `f4f94a2`, because the camera's stand-in now gives a sample photo; it calls `willPick([])` first and passes again. Every other standalone sample still checks and passes.
- The 14 new Ridge Bank excerpts match `f4f94a2` at their recorded lines, with common indentation removed.
- The `twila drive scan`, `tap`, `wait`, `handedOff`, `flags` and `location` lines were run against a copy of Ridge Bank.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, flights, Lottie, the scanner, pickers, location and audio on iOS or Android, and the web preview's file chooser and location.

## Packages, over-the-air updates, push and background refresh (8 December)

Documented ADR-034 and ADR-035 at `30ab6cc` (the push and package branches merged at `4f5ede1`, then `feat/auth`). New pages: Packages, Over-the-air updates, and Push and background refresh. Modules, App configuration, CLI, Tests, Driving an app, Standard library, Glossary, the Error index (E0231 to E0235), Links and Device APIs were updated, and the navigation and previous and next links follow the new pages. The README status line now says C4 is done, lists push under C5, and lists packages and updates under C6. `site.config.json` lists the three features as working today.

- `standalone/courier/courier.twl` (push and background refresh) and `standalone/split/split.twl` with the package `standalone/tally` were checked with no errors or warnings, formatted and tested from copies in empty folders with a release build at `30ab6cc`. A fresh `twila add tally --path ../tally` writes `split/twila.toml` and `split/twila.lock` byte for byte. Without `on backgroundRefresh`, the courier's refresh test fails.
- `e0231.txt` and `e0232.txt` are the exact `twila check` output for the variants listed in `snippets/README.md`. `e0233.txt` and the git-registry behaviour were checked with a local index folder and a local git repository tagged `v1.0.0` and `v1.1.0`.
- The `twila publish-update` and `twila updates` output on the Over-the-air updates page was produced by running those commands on a copy of `split`. E0234 is shown from `twila explain E0234`; no store build record was made, so no real E0234 run was performed.
- The 15 new Ridge Bank and `ghphone` excerpts match `30ab6cc` at their recorded lines, with common indentation removed. The `twila drive push open`, `push tap`, `wait` and `backgroundRefresh` lines were run against Ridge Bank and the courier sample. Ridge Bank's push, refresh and package tests pass, `twila check examples/` and `twila fmt --check examples/` pass, and every standalone sample still checks and passes.
- `npm run check` passes, and every `/docs/...#anchor` link in the docs resolves in the built site. No em or en dashes in the changed files.
- E0226 to E0230 don't exist at `30ab6cc` (`twila explain` has no entry and no code reports them), so the Error index doesn't list them. `on push` on a screen is reported as E0107.

Not checked: a browser or device pass of the rendered pages, real APNs or FCM delivery, background refresh on a phone, a release build with `[updates]`, or a phone taking an update.

## Sign-in with Apple, Google and OAuth (8 December)

Documented ADR-033 (commit `bd4694a`, merged at `30ab6cc`), checked again at `6c2de3f`. New page: Sign-in with Apple, Google and OAuth, between Secure storage and Time and money. App configuration, Tests, Driving an app, CLI, Standard library, Glossary, Permissions, Secure storage and the Error index (E0221) were updated, with the navigation and previous and next links. The README status line now links the page, and `site.config.json` lists sign-in as working today.

- `standalone/club/club.twl`, with its `twila.toml`, was checked with no errors or warnings, formatted and tested (7 passed) from a copy in an empty folder with a release build at `6c2de3f`. Every other standalone sample still checks and passes, and `twila check examples/`, `twila fmt --check examples/` and Ridge Bank's 84 tests pass, including its five sign-in tests.
- `e0221.txt` is the exact `twila check` output for the variant listed in `snippets/README.md`. The twila.toml error line is what `twila check` printed for `[auth.google]` with `secret` in place of `client`.
- The `twila drive willSignIn`, `tap`, `wait` and `handedOff` lines were run against a copy of the club sample.
- The seven new Ridge Bank excerpts match `6c2de3f` at their recorded lines, with common indentation removed.
- E0222 to E0225 don't exist at `6c2de3f` (`twila explain` has no entry and no code reports them), so the Error index doesn't list them.
- On the iOS simulator, tapping Ridge Bank's "Continue with Google" showed the system prompt '"Twila Dev" Wants to Use "accounts.google.com" to Sign In', and Cancel returned quietly to the sign-in screen. This was a hand check reported with the task, not run for this commit.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, a completed sign-in with real client ids, Sign in with Apple's sheet, a Custom Tab on Android, and the web preview's popup.

## In-app purchases, contacts and calendar (8 December)

Documented ADR-036 (commits `e8458d2` and `7c3e692`, merged at `6c2de3f`) and the masked-field fix at `5991af4`. New page: In-app purchases, contacts and calendar, after Push and background refresh. App configuration, Tests, Driving an app, CLI, Standard library, Glossary, Permissions, Device APIs and Search, refresh and input (`mask:` now shapes text the app sets) were updated, with the navigation and previous and next links. The README status line now links the page and says only geofencing and background location are left in C5, and `site.config.json` lists purchases, contacts and calendar as working today.

- All checks below used a release build of `5991af4` made from `git archive` in a scratch folder, because another merge was in progress in the main checkout.
- `standalone/cookbook/cookbook.twl`, with `cookbook.mocks.json`, and `standalone/supper.twl` were checked with no errors or warnings, formatted and tested (5 and 3 passed) from copies in empty folders. With `on purchase(t)` removed, the cookbook's approval test fails. Every other standalone sample still checks and passes, except `fonts`, which needs its font files as before. `twila check examples/`, `twila fmt --check examples/` and Ridge Bank's 84 tests pass, including its five purchase, contact and calendar tests.
- The `twila drive willBuy`, `wait`, `tap`, `completePurchase`, `willPickContact` and `handedOff` lines were run against a copy of the cookbook sample, and `willPickContact`, `tap` and `tree` against `supper.twl`: a picked `5555648583` showed as `text="555 564 8583"` with the state still `5555648583`.
- The twelve new Ridge Bank excerpts match `5991af4` at their recorded lines, with common indentation removed.
- E0241 to E0245 don't exist at `5991af4` (`twila explain` has no entry and no code reports them), so the Error index is unchanged.
- On the iOS simulator, Ridge Bank's "Choose from contacts" opened the system contact picker, and picking Kate Bell's mobile showed "555 564 8583" in the masked field. This was a hand check reported with the task, not run for this commit.
- `npm run check` passes; no em or en dashes in the changed files.

Not checked: a browser or device pass of the rendered pages, a real purchase (it needs products in App Store Connect or the Play Console, or a StoreKit configuration file), the Android contact picker and calendar editor, and the iOS event editor.

## Editor support, twila mcp and agent tools (8 December)

Documented ADR-038 and ADR-039 at `3aae898`. New page: The MCP server. Editor support lost its Coming later badge and was rewritten for `twila lsp` and the VS Code extension. Using Twila with an agent now covers `twila new`, `AGENTS.md`, `twila docs --llm`, `twila fix` and MCP. The CLI, Install and run, Glossary, Driving an app and What is Twila? pages, the landing page's diagnostics note and `site.config.json` were updated. The "For AI agents" and "Coming later" groups became one "Editors and agents" group. The README status line mentions Phase 7, and a new "Editor and agent tools" section lists the tools.

`scripts/prepare.mjs` now writes `public/llms-full.txt` from `twila docs --llm` when a `twila` binary is at hand (`$TWILA`, `../target/release/twila` or `../target/debug/twila`) and links it first in `llms.txt`. Without one, it builds without the file and without the link. The site keeps its own `llms.txt`, which lists every page, rather than the one `--out` writes.

- Every command and output on the changed pages came from a release build of `3aae898` (`cargo build --release -p twila-cli`): `twila help`, `twila new market-list`, then `check`, `fmt --check`, `test` (2 passed) and `run --headless` in it; `twila fix` and `twila fix --all [--json]` on a copy with `gap: "12"` and `Txt(` put in; `twila drive launch`, `type`, `tap`, `wait`, `tree`, `state` and `stop`; `twila docs --llm` (85,757 bytes) and `--out` (about 21440 tokens); `twila lsp --bench` (median 15.7 ms, p95 17.1 ms on 10,314 lines).
- `twila mcp` was driven over stdin in the new app's folder: `initialize`, `tools/list` (41 tools; the page's tables follow their schemas), and `check`, `run`, `drive_type`, `drive_tap`, `drive_wait`, `drive_tree`, `screenshot` on a headless session, `docs_search`, `explain` and `bench`. The session was gone once the server exited.
- The VS Code extension was built from a `git archive` copy of `editors/vscode`: `npm ci`, `npm run compile`, `npm test` (25 files tokenized) and `vsce package`, and installed with `code --install-extension` into a scratch extensions folder, not the user's.
- The only Twila on the new pages is the deliberately broken `Row` in the fix example and the generated app's `AGENTS.md`; the generated app itself checks, is formatted and passes its tests.
- `npm run check` passes. Every `/docs/...` link and anchor in the built site resolves. `/docs/mcp`, `/docs/editor`, `/docs/agents` and `/` have no page-level horizontal overflow at 390 pixels. With `TWILA=/usr/bin/false`, prepare warns, removes `llms-full.txt` and drops the link. No em or en dashes in the changed files.

Not checked: `claude mcp add` itself (it would change the user's Claude Code settings), the extension running inside VS Code, the LSP in another editor, `build` and `screenshot` on a phone or simulator. The iOS simulator run on the MCP page (Ridge Bank's `run`, `drive_type`, `drive_tap` and `screenshot`) was a hand check reported with the task, not run for this commit.

## A guide per example (8 December)

Examples moved from one page to an index at `/examples` and a page per example: Counter, Todos, Checkout, Offline Notes, Dodge and the ghphone package, plus a Ridge Bank overview and twelve Ridge Bank pages (sign-in, home, sending money, cards, payments and activity, branches, premium, push and background, packages, localization, tests, native chart). The sidebar comes from `.vitepress/examples.json`; the cards come from `ExampleCards.vue`. `scripts/prepare.mjs` exports every example page as Markdown and lists them in `llms.txt`.

- 198 excerpts in `docs/snippets/examples/` are byte-for-byte copies of `examples/` at `7f54ec4`, checked by script against the source lines in the manifest. Every excerpt file is used by a page.
- Every command and output came from a release build of `7f54ec4`: `twila check examples/` (24 files), `twila fmt --check examples/`, `twila test` for each example and each Ridge Bank file (86 passed for `bank.twl`), `twila add ghphone --path ../packages/ghphone` and E0602 in a copy without it, `twila i18n extract` in a copy, and each "Things to try" that names a result (changed PIN: 9 failed; no `stacks: true`: 3 failed; no background handler: 1 failed; card limit step: the snapshot diff shown; renamed label: 3 failed). Edits were made in scratch copies, never in `examples/`.
- Screenshots are from `twila dev --web` on port 7710, driven with `twila drive --port 7710` (`type`, `tap`, `wait`, `offline`, `locale fr`, `locale ar`, `flags savingsGoals=on`, `open ridge://card/9967`). Dodge's image is composed from its art, and its caption says so; the preview doesn't run games.
- `npm run check` passes. A script over `.vitepress/dist` found every internal link, anchor and image (7372 links). All 20 example pages have no horizontal overflow at 390 pixels, prev and next follow the sidebar, and the pages were looked at in light and dark mode. No em or en dashes in the changed files.

Not checked: the examples on a phone or simulator (in use for other work), the native chart in a release build, and Offline Notes against a real server from the web preview (it didn't sync; offline was shown with `twila drive offline`). Found along the way: the bank's `locales` miss 63 strings `twila i18n extract` reports, and in the web preview list rows can sit over the tab bar and take its taps.

## Before public deployment

Set the real public origin in `site.config.json`. Confirm the licence. Remaining reference content is intentionally marked with TODOs, as requested. No public hosting deployment was performed.

## Commit preparation

Rechecked the production site build and all six current repository examples before this documentation commit. Updated the native fixture excerpts to `1fe045d` and the Kotlin list-binding description to match the newer generator. All 29 excerpts match their recorded source revisions; the provenance manifest pins those revisions so later edits do not invalidate its line references. Separate working-tree compiler edits are excluded from this documentation commit.

## Watching places (8 December)

New page `/docs/geofencing` for ADR-037: `Location.watch`, `Region`, `Location.watching()`, `on region(crossing)`, `.locationAlways`, `[background] location = true`, and testing crossings. Linked from the sidebar (after Location, photos, scanning and audio), Ridge Bank's branches page (its TODO removed), the drive command table, Permissions, App configuration and the standard library.

- Four new excerpts in `docs/snippets/location-watch/` are byte-for-byte copies of `crates/twila-types/std/core.twl` and `examples/bank/screens/branches.twl` at `78f691c`, checked with `cmp`. The reused `examples/bank-branches/` excerpts still match their source lines.
- `twila test examples/bank/` (86 passed) and `twila test examples/bank/screens/branches.twl` (6 passed) at `78f691c`. The `twila drive` sequence and its `handedOff`, `region leave` and unknown-region error output were run headless from a copy of `examples/bank` in a scratch folder, so no other session's `.twila/drive-port` was touched.
- The `xcrun simctl location booted set` and `adb shell cmd location providers ...` steps are the ones checked by hand on the iOS simulator and the Android emulator on 8 December (the "You're near Osu branch" toast on iOS, the notification on Android). They were not run again for this commit.
- `npm run check` passes. No em or en dashes in the changed files.

## Screens past the tabs cover the bar (8 December)

Documented `ba962d4` (Ridge Bank drops `Tabs(stacks: true)`) and re-synced the bank excerpts changed by `4459da9` and `ac090ae` (row padding 16, "Choose a photo" with `grow: 1`, Activity's refresh keeps payments newest first).

- Tabs and icons, Navigation, Built-in views, Tests and Ridge Bank's Home and Tests pages now present the default as the usual structure: a screen opened from a tab covers the bar, and going back brings it back. `stacks: true` stays documented as the option, shown with `standalone/tabstack.twl`.
- `bank-tab-stacks-test.twl` became `bank-tab-cover-test.twl`. Every excerpt re-synced here was copied from `ac090ae` by script, and every bank row in `docs/snippets/README.md` matches its recorded revision and lines.
- `twila test examples/bank/` at `ac090ae`: 85 passed (pages said 86). `screens/main.twl` has 4, `screens/signin.twl` 19; the Sign-in page's output was rerun. With `stacks: true` added back in a scratch copy, only "a receipt covers the tab bar, as every screen past the tabs does" fails, as the Home page's "Things to try" says.
- `npm run check` passes. No em or en dashes in the changed files.

Not checked: the detail screenshots (`bank-send.webp`, `bank-amount.webp`, `bank-review.webp`, `bank-receipt.webp`, `bank-card-detail.webp`, `bank-activity.webp`, `bank-branches.webp`) were taken with the tab bar under them and need retaking. The receipt shot also predates "Choose a photo" filling its row, and the card shot's alt text mentions the Cards tab badge.

## Articles, paging, charts, payments, eSIMs and visits (8 December)

Documented ADR-040 to ADR-044 at `8e13c72`: `RichText`, `List(items, more:)` with `scrollToEnd`, `Chart`, `Progress(style: .ring)`, `QRCode`, `Browser.open` and `Browser.checkout`, `Pay.available` and `Pay.request` with `[pay]`, `Share.image` and `Share.file`, `ESim`, and `Location.watchVisits` with `on visit`.

- New pages: `/docs/rich-text`, `/docs/charts`, `/docs/payments`, `/docs/esim`, `/examples/news`, `/examples/ridge-bank/charts` (replaces `native-chart`; `public/_redirects` sends the old address there on Cloudflare Pages and Netlify) and `/examples/ridge-bank/travel`. Checkout's page covers its three ways to pay.
- Every excerpt row in `docs/snippets/README.md` was re-checked by script: bank and checkout rows were moved to `8e13c72` and match it byte for byte; the older root excerpts still match their recorded revisions. The chart, native view and `fr-empty.json` excerpts were removed.
- At `8e13c72` with a release build: `twila check examples/` (25 files, no errors), `twila test examples/bank/` 95 passed (home 11, accounts 4, send 17, travel 5), `examples/checkout.twl` 6, `examples/news.twl` 4. Each page's "Things to try" was run on a scratch copy and its output pasted.
- The `twila drive` sequences on the News, Payments, Charts and Travel pages were run headless from scratch copies. A headless `drive visit` is only heard after `twila drive permission locationAlways granted`; the pages say so.
- `twila mcp` lists 46 tools.
- `npm run check` passes, links and anchors in the build resolve, and the changed files have no em or en dashes.

Not checked: nothing ran on a phone or simulator (in use). Screenshots still needed: News, Ridge Bank Charts (chart, ring, QR) and Travel, Home (shows the old chart placeholder), the receipt, and Checkout (shot predates the card and wallet buttons).

Found along the way: `docs/02-language.md` says the ring is spoken "3.1 GB left, 62%", but it's "3.1 GB left, progress, 62%". `twila drive help` doesn't list `visit` or `willInstallESim`, though both work. `docs/02` shows `app.visit("Lisbon", ...)` positionally, while the test API is `visit(city:, country:, countryCode:)`.

## Widgets and Live Activities (8 December)

Documented ADR-045 at `1bf44b6`: new pages `/docs/widgets` (sidebar after Push and background refresh) and `/examples/ridge-bank/widgets`; Building for iOS and Android, Tests, Driving an app, The MCP server (48 tools), Built-in views, Standard library, Glossary, Error index (E0236 to E0238), Device APIs, Push, Realtime and the Ridge Bank pages updated. Ridge Bank is now 18 files and 97 tests.

- New and refreshed excerpts were copied from `1bf44b6` by script. Every row in `docs/snippets/README.md` matches its recorded revision byte for byte (examples) or with common indentation removed (root excerpts). Rows whose lines only moved in `33e75f3` were re-pinned to `1bf44b6`; older rows pinned at earlier revisions whose text has since changed (for example `bank-open-link.twl`, `bank-uses.twl`) were left at their revisions. `bank-stored-lock.txt` lost a trailing blank line so it matches.
- At `1bf44b6` with a release build: `twila check examples/` (26 files, no errors), `twila check examples/bank/bank.twl` (20 files), `twila test examples/bank/bank.twl` 97 passed (home 12, send 18), the `--filter` runs on the pages, and `twila mcp` lists 48 tools.
- E0236, E0237 and E0238 outputs were made by checking `e0236-widget.twl`, `e0237-widget.twl` and `e0238-update.twl` alone in empty folders; `twila fix --all` makes each check. `standalone/roam.twl` checked, formatted and tested (2 passed); without its `at:` line one test fails.
- The `twila drive` runs (`widget`, `liveActivities`, the send flow) were headless from a scratch copy of `examples`. Ridge's "Things to try" were run on a scratch copy.
- `twila build ios bank/bank.twl --simulator` from a scratch copy of `examples` made `Widgets/TwilaWidgetList.swift` (Balance and the Live Activity), `TwilaPlaceholders.json`, the App Group in both entitlements and `NSSupportsLiveActivities`. It printed that it installs on a booted simulator if one runs. `twila build android examples/bank/bank.twl --out <scratch>` from the repository root built the APKs with `TwilaWidget_Balance`, its info XML and receiver. Run from a folder without a `Cargo.toml`, the Android build fails at `cargo ndk` ("Failed to load Cargo.toml in current directory").
- `npm run check` passes, internal links and anchors in the build resolve, and the changed files have no em or en dashes.

Not checked: nothing shown on a phone's home screen or lock screen. Screenshots needed: `/docs/widgets` and `/examples/ridge-bank/widgets` (Balance small and medium, Transfer on the lock screen and Dynamic Island), from a `twila build` with a paid team.

Found along the way: `twila drive help` doesn't list `widget` or `liveActivities`. `core.twl` says Live Activities need iOS 16.1; the iOS host checks for 16.2 (the pages say 16.2). `Widget`'s comment in `core.twl` mentions `background:`, which isn't in its signature.

## twila new layout, mocks/, [ios] team (8 December)

Checked against a release build of `89b92f1` (`03019a8` and `89b92f1`).

- `twila new todos` and `twila new market-list` in a scratch folder wrote 11 files; the Quick start, Agents and MCP pages quote that output and its `AGENTS.md`. In `market-list`, `twila check` printed `✓ checked 5 files: no errors` and `twila test` passed 2. The `twila fix` outputs on the Agents page came from a copy with the two mistakes put in `components/item-row.twl`. The `drive` tree and state, and the MCP `bench` result (`lines` 103), came from the new folder; `tools/list` still has 48 tools.
- `[ios] team = "abc"` and `[ios] signer = "x"` stop `twila build ios` with the errors the App configuration page shows; `twila check` doesn't read `[ios]`.
- `twila drive help` now lists `willInstallESim`, `visit`, `widget` and `liveActivities`. The Driving an app table was missing `biometrics`, which help lists; it has a row now.
- Not run here: the locked iPhone wait (text from `run.rs`), `mocks/` merging (from `build.rs` and its test), and an Android release build from outside the repo.
- `npm run check` passes, the new anchors resolve in the build, and the changed files have no em or en dashes.

## on change, date styles, dark assets, dev host stamps (8 December)

Checked against a release build of `9646ccf` (`cdd2877` to `252b718`: ADR-047 and ADR-048).

- News excerpts and the full `news.twl` and `news.mocks.json` were copied from `0ee4c94` by script, with two new excerpts (`search.twl`, `watch.twl`) and two new test excerpts (`test-search.twl`, `test-type.twl`); `test-links.twl` now starts at its `test` line and takes in the video test. `bank-call-test.twl`, `bank-tests/handed-off.twl`, `bank-home/test-copy.twl` and the full Ridge `accounts.twl` and `profile.twl` were re-pinned to `c653361`. Other rows keep their recorded revisions.
- `twila test examples/news.twl`: 7 passed, as the News page shows. The `twila drive` runs on the News page (search, the published date, Watch's `WebView` with `headers="Referer: https://news.example.com"`, `logs` with one search request, and two once the sleep is deleted) were headless.
- Date styles, relative time, `urlEncoded()`, `List + List`, `+=`, `Duration.days` and `format()`, a bare `with(...)`, a `type_` field, `PermissionStatus` and `TextStyle` annotations, `on change` on two values and on a component's parameter, `Share.text` in `handedOff()`, finding a view by `says:` (test and `twila drive tap`), and a `List` in a component, in a `Column(grow: 1)` and in a plain `Column` (the failure note quoted on the Lists page) were run in scratch files. French date output came from `launch(..., locale: "fr")`.
- E0107 output: `tests/diagnostics/E0107_change_binding.twl` checked alone in a scratch folder.
- Dark twin: `twila dev --web --port 7791` on a scratch app with `assets/logo.png` and `assets/logo~dark.png`; `POST /dark` then `twila drive tree` printed `source="logo~dark.png"`.
- `twila test --ios --simulator` on a one-test file passed against the installed simulator dev host. Not run: the stale host warning (text from `stale_host` in `session.rs`), the 3-minute wait's progress lines (from `test.rs`), `twila test --android` (port 7700 was busy) and `hosts/android/devhost/build.sh`.
- `npm run check` passes, internal anchors in the build resolve, and the changed files have no em or en dashes.

Found along the way: `Duration.format()` is English in every language ("2 days" with `locale: "fr"`). On Android and the web, `newspaper` and `newspaper.fill`, `play.rectangle` and its `.fill`, and `video` and `video.fill` draw the same glyph. The commits for dark assets and the dl-news gaps say ADR-046; the records are ADR-047 and ADR-048.

## Ridge Bank in app/, Duration.format in the phone's language, WhatsApp chat (8 December)

Checked against a release build of `0155d61` (the examples' move to the `app/` layout, on top of `89b52cd`).

- 277 Ridge Bank rows in `snippets/README.md` matched the moved files by script (dedented for the first table, byte-for-byte for the guides) and were re-pinned to `0155d61` with their new paths; `bank-resize-test.twl`, `bank-premium-test.twl`, `bank-home/test-wide.twl`, `bank-premium/tests.twl` and `bank-charts/test-qr.twl` got their current line ranges. `bank-call-test.twl`, `bank-tests/handed-off.twl`, `bank-travel/screen.twl` and the full `profile.twl` and `travel.twl` were copied again (the WhatsApp test, and a comment that now says `app.twl`). The full Ridge files moved to `examples/full/bank/app/` and `examples/full/bank/mocks/bank.json`.
- 16 rows still don't match today's files and stay at their old revisions and paths: `bank-app-bindings.twl`, `bank-pin-test.twl`, `bank-pick-payee.twl`, `bank-open-link.twl`, `bank-link-signin.twl`, `bank-uses.twl`, `bank-txn-menu.twl`, `bank-help-links.twl`, `bank-forex-load.twl`, `bank-api-client.twl`, `bank-forex-retry.twl`, `bank-check-alerts.twl`, `bank-signin-fr-test.twl`, `bank-live-test.twl`, `bank-seed-payees.twl` and `bank-find-nearest.twl`. They drifted before this change.
- `twila check examples/` (26 files), `twila fmt --check examples/`, `twila test examples/` (113 passed), `twila check examples/bank` (20 files), `twila test examples/bank` (97 passed), `twila test examples/bank/app/screens/cards.twl` and `--filter "Face ID"`: the test output now heads with `examples/bank/app/app.twl`.
- In a scratch copy of `examples`: `twila i18n extract bank --locale fr` (the Localization guide's new output), the E0602 and E0603 outputs (now at `app/model.twl`), `twila add ghphone --path ../packages/ghphone` then `twila check app/app.twl` (20 files), and `twila drive launch` with no file in the project folder.
- `Duration.format()` in a scratch app under `locale:`: "2 days", "1 h 5 min", "45 s", "1 day 2 h" in English; "2 jours", "1 jour 2 h" in French; "siku 2", "saa 1 dakika 5" in Swahili; "2 Tage", "1 Std. 5 Min." in German; English for `ja`.
- Not run: phone tests and the dev host stamp (the unit test files rule is from `hosts/build_stamp.rs`). The MCP page's iOS simulator record still names `bank.twl`, the file it ran then.
- `npm run check` passes and the changed files have no em or en dashes.


## Image surface, WebView size, drive's no-session hint (8 December)

Checked against a release build of `c2bf9e2` (`5cc9b00` and `c2bf9e2`).

- The Views and layout video embed (a `WebView` with `headers:` and `aspectRatio: 1.78` above a `Scroll`) was checked with no errors, formatted and tested (1 passed) in a scratch folder; `twila drive tree` showed `WebView #4 aspectRatio=1.78`. The size it keeps is from `style()` in `twila-layout` and its tests; not seen on a phone.
- The Driving an app hint is `twila drive tree` run in a scratch folder with no session.
- The Image surface rule is from `UIKitRenderer.swift` and `ViewRenderer.kt`; not seen on a phone. The web preview's `.k-Image` keeps `var(--surface)` behind a loaded picture, and its `.k-WebView` has `flex: 1`, so there a `WebView` with `height:` or `aspectRatio:` may still grow. The pages say iOS and Android.
- `npm run check` passes and the changed files have no em or en dashes.

## Every excerpt current, a checked manifest, clock ticks, WebView headers per site (8 December)

- 19 excerpts that no longer matched today's sources were copied again: the 16 Ridge Bank rows listed above (`bank-pin-test.twl` and `bank-forex-load.twl`, used by no page, are gone), and `file-api.twl`, `device-api.twl` and `live-activity-api.twl`. Where the lines are no longer one block, the excerpt split in two: `bank-follow-link.twl`, `bank-check-alerts-fn.twl`, `bank-nearest-distance.twl` and `notifications-api.twl` are new. 14 rows whose lines only moved got their new ranges, and the 17 News rows pinned at `0ee4c94` were re-pinned to `9646ccf`, where they match. The prose around each changed excerpt was read again: Views and layout (Profile's help rows), Links (the link waits for `Main`), HTTP (the `[env]` address, cached rates), Storage (`files.pick`), Modules, Device APIs.
- `npm run check` now starts with `scripts/check-excerpts.mjs`: it fails while any row in the two tables doesn't match its file today, and says where lines that only moved are now. 389 excerpts match.
- The web preview's Image and WebView rules now match the phones; checked in Chrome with Playwright on a scratch app: a loaded asset picture has no background, a failed one keeps the surface, and `WebView`s with `aspectRatio: 1.78` and `height: 100` were 358x201 and 358x100 with `flex: 0 0 auto`. The pages say all three.
- Relative time and `WebView(headers:)` follow ADR-050. Headers were checked on the iOS simulator and the Android emulator against a local server that logs them: the first page and a same-site page carry `X-Twila`, a page on `127.0.0.1` doesn't. On Android a page a script opens without a tap goes without them; the pages say so.

## Install page, install.sh on the site (8 December)

- New Install page (curl | sh, Homebrew, from source, what a release holds); Install and run now points to it. `public/install.sh` is a copy of the root `install.sh` (a cargo test checks they match), served as text/plain.
- `npm run check` passes. The Install page was looked at in Chrome (Playwright) at desktop width; the built site serves `install.sh` byte for byte.
- install.sh was run end to end against `python3 -m http.server` serving a locally built tarball (`TWILA_DOWNLOAD_URL`), under dash, zsh and bash rc files, with a bad checksum and a missing file.

## Agent evals page (8 December)

- The Agent evals page's scores are the tables in `evals/results/` from the runs on 8 December 2026 (`2026-12-08-claude-haiku-5-5`, `-after`, `-after2` and `2026-12-08-claude-sonnet-5-5`). The fixes it lists are in the snapshot tests in `tests/diagnostics/` and the check test `errors_in_files_the_app_left_behind_say_so`.
- `npm run check` passes and the changed files have no em or en dashes.

## Performance and benchmarks page (8 December)

- Every number on the page is from `bench/results/scorecard.md`, the median of three `bench/compare.sh` rounds on the Android emulator (`emulator-5554`, Android 14) and the iPhone 17 Pro simulator; raw output under `bench/results/raw/2026-12-08-*`. The page says they are not phone numbers.
- `twila bench` was run on the emulator (`bench/chat.twl --android --no-build --runs 3`) and the simulator (`examples/counter.twl --simulator --runs 3`). Not run on a phone: an iPhone was connected, so the run used `--simulator` to leave it alone.

## Quiz example page (9 December)

- New Quiz guide from `examples/quiz.twl` at `22bfafe`: five excerpts and the full file, pinned in `docs/snippets/README.md`. `twila check` and `twila test` output on the page are from that file (3 passed). The E0209 in Things to try was seen by adding a `paused` case in a scratch copy. Not run on a phone; the page has no screenshot.

## Gallery and Habits example pages (9 December)

- New Gallery and Habits guides from `examples/gallery.twl` (with `gallery.mocks.json`) at `bd996ef` and `examples/habits.twl` at `a2c8173`: eight excerpts each and the full files, pinned in `docs/snippets/README.md` at those revisions. `a2c8173` changed the reminder to keep the next seven evenings scheduled; the Habits excerpts and its reminder text were redone from that version. `twila check` and `twila test` output on the pages are from a release build with those files (6 and 5 passed). Things to try were seen in scratch copies: Gallery 1 fails the zoom test with `Zoomed 6.0×`; Habits 1 fails the streak test waiting for `1 day`, and Habits 3 fails the reminder test, which expects 7. `tap` on a segmented `Picker` option by its text, added to the Tests page, is what Gallery's second test does. Not run on a phone; the pages have no screenshots.

## Daily habit reminder, Notifications every:, dev error box (9 December)

- `examples/habits.twl` at `15c1b223` keeps one reminder, `Notifications.schedule(..., every: .day)` at 8:00 in the evening, in `stored state reminder: String?`. `docs/snippets/examples/full/habits.twl` and the habits excerpts were copied again and their rows in `docs/snippets/README.md` pinned at `15c1b223` (events 92-106, actions 108-136, row 139-163, test 165-212; the rest kept their lines). The Habits page's reminder text, What you'll learn, features table and Things to try were rewritten for it.
- Things to try were run in scratch copies with a release build of `twila-cli` (`target/release/twila test`): the file as is passes 5; Habits 1 (`step` always `0`) fails the streak test; Habits 2 (`8 * 60` for the morning) still passes 5; Habits 3 (`every: .week`) fails the reminder test, which looks for `Your habits (every day)`.
- `f755598b` added `enum Repeat` and `every: Repeat? = none` to `Notifications.schedule` in `crates/twila-types/std/core.twl`, moving later lines down by 9. `notifications-api.twl` now takes lines 1233-1250 (with `Repeat`); `animate-api`, `widget-size-api`, `widgets-api`, `live-activity-api` and `widget-test-api` are unchanged text at their new lines, all pinned at `f755598b`. Other pages that use `Notifications.schedule` schedule once and still agree.
- Dev mode page: a save that doesn't build prints its error and "The app keeps running the last code that built." (`e6387b6b`, `crates/twila-cli/src/session.rs`), and the new Errors on the phone section follows the error box in `514efad1` (Android `TwilaActivity.kt`, iOS `TwilaViewController.swift`). Read from the code; not seen on a phone.

## Two-name for, if let patterns, throw and list helpers (9 December)

- Pages brought up to date with `693e1a38` (ADR-054) and `f005e5cc` (ADR-055): Basics, Match, Optionals, Errors, Lists, Standard library, Tests and Error index. New samples `standalone/loops.twl`, `iflet.twl`, `signup.twl` and `collections.twl`, and `basics.twl` now uses `max()`; each was checked, formatted and tested from a copy in an empty folder with a release build of `f005e5cc`.
- Diagnostics named on the pages were seen in scratch files with that build: `for (i, x)` is E0134 with a fix that removes the brackets; two names over a range or a set is E0201; `throw` in a function that can't fail is E0303 with a fix that adds `! E`; `raise` is E0134 with a fix to `throw`; `fold`, `distinct`, `flatten`, `maxBy` and `firstIndex` are E0203 with `reduce`, `unique`, `flatMap`, `max` and `indexOf`; `enumerated` is E0203 with a note about two names; `max()` on records is E0204 with a fix that compares by a field. `let throw = 1` still checks. `expect(xs.first != none)`, `expect(list == [])`, `expect(status == .paid)` and the same with the sides swapped check and pass.

## Bluetooth, Pulse, Dodge on a phone, phone results, alpha.2 post (11 December)

Checked against a release build of `4ad8f10a` (`target/release/twila`, `twila 0.1.0-alpha.2 (4ad8f10)`); every new or re-copied excerpt is pinned there in `docs/snippets/README.md`.

- Device APIs, Bluetooth: the inline samples were replaced by excerpts: `bluetooth-api.twl` (the `extern module bluetooth` in `core.twl`), and `bluetooth-found.twl`, `bluetooth-strap.twl` and `bluetooth-test.twl` from `examples/pulse/app/app.twl`. The prose follows ADR-056 and `crates/twila-runtime/src/bluetooth.rs`: 10 second connect, the scan stopping when nothing showing has `on found`, `disconnected from ...` in `handedOff()`, ids per platform, what's left out. Drive's commands match `bluetooth::drive` and `twila drive --help`.
- New Pulse guide, listed in `examples.json` and on Examples. `twila check examples/pulse` (1 file) and `twila test examples/pulse` (4 passed) are the page's output. Things to try, in scratch copies: `scan(services: [heartRate])` fails the first test at `expect(pulse.sees("Front door"))`; deleting `.failed` from `said` is E0209 with a fix; a Reset button writing `[1]` to `2A39` checks, and the first test's last line then fails with `wrote 01 to 2A39 on Polar H10` as a fourth hand-off. Not run on a phone; no screenshot.
- Dodge guide rewritten for `a6508dab` (store, coins, finger steering, `Drift` in the menu): ten excerpts and the full file re-copied; `twila check` and `twila test examples/dodge.twl` (1 passed) are its output. Things to try (`Timer(every: 0.3)`, `coins * 2`, `* 20` for the finger) check and pass in a scratch copy. The three screenshots are from the Galaxy SCG25 run (`bench/results/raw/2026-12-11-galaxy-scg25-dodge/screens/08-menu-after.png`, `12-round-5.png`, `10-store-coins.png`), status bar cropped off, made with `cwebp`; they replace the old iOS simulator pictures. Looked at in Chrome (Playwright), desktop and 390 px, dark mode.
- Games: Android tilt is the gravity sensor, falling back to the accelerometer (`TwilaCanvas.kt`). The covered-game pause is Android only (`TwilaCanvasView`); the shared GPU device is on both hosts (`hosts/ios/ffi/src/game.rs`). Particles not seen on a phone, iOS not run: both said.
- Performance page: new On a phone and A game on a phone sections from `bench/results/2026-12-11-galaxy-scg25-android.md`, `2026-12-11-galaxy-scg25-dodge.md` and `scorecard.md`. The Galaxy S24 is labelled a fast phone, not the low-end one; Dodge's 141-146 MB is marked as missing the 60 MB goal. The landing page's goals note now points at those results; `llms.txt`'s line on numbers says measured ones name their device.
- 0.1.0-alpha.2 post (`blog/alpha-2.md`) and its entry on the blog page. Its language samples are verbatim lines of `standalone/loops.twl`, `iflet.twl` and `signup.twl`; Bluetooth and the phone runs are said to be on `main`, after alpha.2.
- Re-pinned to `4ad8f10a` where Bluetooth moved `core.twl` lines: `animate-api`, `widget-size-api`, `widgets-api`, `live-activity-api`, `widget-test-api`; `dodge-play.twl` to 68-128. `npm run check` passes (481 excerpts match), and the changed files have no em or en dashes.

## Tearaway example, drawing, camera, pictures, calendar (12 December)

Checked against a debug build of `abebebf0`. These features are on `main`, after 0.1.0-alpha.3; Install now says the docs follow `main`.

- New Tearaway guide from `examples/tearaway`, listed in `examples.json` and on Examples: 19 excerpts and 17 full files, pinned in `docs/snippets/README.md`. `twila test examples/tearaway` (8 passed) is the page's output. Things to try, in a scratch copy: `t.y < -240` fails the first page test; keeping what's dropped and a fourth pen both check and pass. The three screenshots are the iPhone 17 simulator.
- New samples `standalone/sketch.twl`, `days.twl`, `sticker.twl` and `agenda.twl`, each checked, formatted and tested. The inline `confirm` and `Path` lines on Views, and `.month` in French, were run in a scratch app.
- Pages brought up to date: Animation, Lists, Time and money, Views, Device APIs, Location and media, Purchases (it said the app can't read the calendar), Widgets, Permissions, App configuration, Tabs and icons, Tests, Drive, MCP (54 tools, and the Bluetooth ones it left out), Built-in views, Standard library. `Share.image` no longer gives up on pictures after 150 ms: it waits for them, five seconds at most.
- `core.twl` moved: 19 excerpts re-pinned; `file-api`, `device-api` and `gesture-api` copied again, `picture-api` added.
- `npm run check` passes. Every `#anchor` link on the changed pages was checked against the built HTML. The guide, Examples, Views and Device APIs were looked at in headless Chromium at 1280 and 390 wide, light and dark; ten other changed pages were loaded at 390 with no sideways scroll or errors.
- Not checked: two-finger gestures by real fingers, the iPhone camera and the widgets on an iPhone.

## alpha.8 on a phone (25 December)

- Performance page, alpha.8 post and landing page: numbers from `bench/results/2026-12-25-galaxy-scg25-alpha8.md` (Galaxy SCG25, 25 Dec, charging and warm). React Native's earlier first frame and the list change alpha.8 still did slowly are both said.
- The alpha.8 post's workaround (change a local copy, set the list once) was timed in alpha.8's release code on a Mac with `twila-native-tests`: its suite took 0.66 s with the local copy, 1.94 s with the direct form and 0.64 s with neither.
- Agent reference page: `twila docs --llm` prints about 24994 tokens on alpha.8.
