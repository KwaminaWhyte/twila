# Verification

Checked on 4 December 2026 with Node.js 24.13.0, VitePress 1.6.4 and local Chrome. Compiler and native host code were not changed by this website task. Website verification and repository checks are recorded separately below.

## Visual revision

Inspected the live Elysia landing page and table of contents in a browser. Revised the system sans stack, heading weights and spacing, centered hero, woven ribbon emblem, quiet section dividers, rounded cards and documentation introduction panels. Kente copy and code samples remain unchanged.

## TypeScript and production build

`npm run check` passes. The production site renders all pages, the search index and sitemap into `.vitepress/dist`. `npm run dev` starts successfully and returns HTTP 200. `npm audit` reports zero known vulnerabilities for the installed dependency tree.

## Lighthouse

Production preview at `http://localhost:4173`, default simulated mobile and the desktop preset:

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

Axe WCAG 2 A/AA and WCAG 2.1 AA checks report no violations on `/`, `/docs/` and `/docs/state` in light and dark mode. Checks ran after theme transitions completed. Dark syntax blocks retain their background in both modes. Comment colors were adjusted for contrast.

Checked at 390 x 844 and 1440 x 1000. No page-level horizontal overflow. Code blocks scroll within their window. Mobile sidebar menu opens. Appearance switch changes theme. Reduced-motion preferences disable custom animation and smooth scrolling.

Automated checks do not replace a full manual accessibility audit.

## Browser interactions

- Local search for stored state returns results.
- The to-do and test tabs change panels. Arrow keys switch tabs and move focus.
- Docs outline, previous and next links, GitHub edit links and visible last-updated dates work.
- The production landing page has a main landmark and no nested links or hydration errors.

## Content and exports

- Counter, Todos, Checkout and the E0204 text match the supplied brief exactly. Notes matches `examples/notes.kn` at pushed commit `f1febfd` exactly.
- The extra to-do snippet files are verbatim excerpts for the tabs.
- All 42 docs pages have generated Markdown exports.
- All 42 Markdown URLs in `llms.txt` return HTTP 200 and Markdown content.
- Authored Markdown has no em or en dashes. Vue components have no hardcoded product name.
- 39 content TODO comments are listed by page in `TODOS.md`. Configuration placeholders are listed separately.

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

The existing local compiler checked and formatted all five root examples, and all four UI tests passed, including the Notes test with its companion mock. `npm run check` passed after the documentation changes. The earlier Lighthouse and browser results above describe the visual revision; those audits were not rerun for this text update. No new phone run was performed.

## Before public deployment

Set the real public origin in `site.config.json`. Confirm the licence. Keep the install command unset until a real installer is available. Remaining reference content is intentionally marked with TODOs, as requested. No public hosting deployment was performed.
