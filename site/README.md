# Website and documentation

The landing page and documentation are one VitePress site. The visual design uses a system sans, a centered woven identity, coloured section headings, a shared cloth-inspired background and rounded documentation cards. This folder has its own npm package and does not participate in the compiler build.

## Run locally

Use Node.js 22.12 or newer.

```sh
cd site
npm install
npm run dev
```

Open the local URL printed by VitePress.

```sh
npm run check
npm run preview
```

`check` runs Vue and TypeScript checks, prepares content and builds the site. The production output is `site/.vitepress/dist`.

## Navigation and motion

The search trigger has one shared position per breakpoint across the landing page, docs, examples and blog. Keep its containing block at `.VPNavBar`; `.content` and `.content-body` must not introduce route-specific positioning. `experience.css` holds these rules and the shared visual treatment.

`useSiteMotion.ts` provides staggered scroll reveals, hero parallax, reading progress and pointer highlights. It reconnects observers after VitePress navigation, uses passive listeners and animation frames for scrolling, and cleans up on unmount. Already visible content is never delayed. Hidden reveal targets become visible on keyboard focus.

With `prefers-reduced-motion: reduce`, content stays visible and custom animation, parallax and transitions stop. Do not add motion that bypasses that preference. Inspect desktop, tablet and phone widths after changing the header, including navigation between pages with and without a sidebar.

## Configuration

Edit `site.config.json` for the name, tagline, GitHub URL, branch, install command, public URL, fallback content date, licence and shared platform status. Components read these values. Markdown uses `%PRODUCT%`, `%GITHUB%`, `%PLATFORMS%` and `%STATUS%`, replaced at render time. `installCommand` is the install script's one-liner; `public/install.sh` is a copy of the repository's `install.sh` (a test keeps them the same). The `status` block supplies the platform label, release summary and landing-page availability lists. Update it when capabilities change so the hero, page status, social card and generated AI index stay consistent.

`siteUrl` is `https://twila.dev`, the public origin. It drives canonical URLs, social metadata and the sitemap. The GitHub URL comes from this repository's remote. The edit-link branch assumes `main`.

`updated` is the fallback date for files without Git history. Committed pages use their Git modification time. Update the fallback date when editing unpublished content.

## Content

- `docs/index.md`: landing page and VitePress snippet includes.
- `docs/docs/`: documentation index and guides, including platform interactions, native modules and device APIs.
- `docs/snippets/`: original supplied samples and error message, the Notes copy, focused source excerpts and their provenance manifest. Source excerpts include runtime fixtures and Ridge Bank; their exact revisions are recorded in the snippet manifest.
- `.vitepress/navigation.json`: documentation groups, cards, descriptions and sidebar order. Page prose lives only in Markdown.
- `.vitepress/theme/`: Vue components, accessible tabs and CSS.
- `.vitepress/twila.tmLanguage.json`: the local TextMate grammar registered with Shiki.
- `notes/todos.md`: every unfinished content item, grouped by page.
- `AGENTS.md`: instructions for maintaining the site without changing language examples or compiler behaviour.

The original content and design brief is preserved in [`../website-prompt.md`](../website-prompt.md). The current visual treatment was refined after inspecting the reference pages; it keeps the supplied facts and code samples.

New documentation can draw on the pushed repository examples and implementation as well as the original brief. Record the source revision for added samples and copy them without syntax changes. Focused guide excerpts and their source line ranges are listed in `docs/snippets/README.md`. Some excerpts are function bodies or API signatures and must be read in their documented scope. Only use verified language samples. Add a TODO comment when a sample or reference detail is missing. Planned features get a Coming later badge and a page explaining their purpose and current boundary. Partially implemented features should state which pieces work and which still need implementation. Performance claims must link to an existing device record or be labelled as goals.

`npm run prepare:content` generates `public/llms.txt`, Markdown exports at `public/docs/*.md`, the SVG favicon and a local SVG social card. When a `twila` binary is at hand (`$TWILA`, or `../target/release/twila` or `../target/debug/twila`), it also writes `public/llms-full.txt` from `twila docs --llm` and links it first in `llms.txt`. Without one, as on a host that only has Node, the site builds without it and `llms.txt` doesn't link it. To publish it, build `twila` first or set `TWILA`. The site keeps its own `llms.txt` rather than the one `twila docs --llm --out` writes, because the site's lists every page. Build and dev run this step automatically. Run it again after editing docs during development to refresh raw exports. These outputs are ignored by Git and included in the production build. The index describes the documentation honestly as incomplete, not as the complete language specification.

Run `npm run report:todos` after changing TODO comments to refresh `notes/todos.md`. Check that the diff contains the intended content changes before committing.

## Deployment

Build once, then deploy `.vitepress/dist` as a static site. No backend, account integration or runtime secret is needed. This project assumes hosting at the root of a domain.

### Cloudflare Pages

Connect the repository. Set the root directory to `site`, build command to `npm run build`, output directory to `.vitepress/dist` and `NODE_VERSION` to `22`. Set the real `siteUrl` in the configuration before deploying. Use a normal static Pages deployment. No SPA catch-all redirect is needed; VitePress emits pages and a 404 page.

### Vercel (live)

The live site is https://twila-lang.vercel.app, the Vercel project `twila`. The build reads files outside `site/` (examples, the standard library), so build locally and upload the output:

```sh
cd site
vercel build --prod
vercel deploy --prebuilt --prod
```

`vercel.json` sets the output directory and clean URLs. `siteUrl` in `site.config.json` is the live address; change it when twila.dev is registered.

### Netlify

Connect the repository with base directory `site`. The included `netlify.toml` sets the build command and output directory. Use Node 22 and configure the public URL before deploying. For a manual deployment, upload the contents of `.vitepress/dist`.

`public/_headers` supplies basic response headers on both hosts, and `public/_redirects` sends moved pages to their new addresses. Preserve extensionless page routing and `.md` files so the AI documentation links work.

## Dependencies

VitePress supplies routing, search, Markdown, Shiki and the standard docs shell. Vue powers the custom sections. TypeScript, vue-tsc and Node types validate theme code. Vite is overridden to the patched 6.4 series because VitePress 1.6.4's default Vite 5 dependency has published advisories. The lockfile records the tested versions.

No external fonts, images, analytics, cookies or tracking scripts are loaded. The appearance choice uses VitePress's local storage. The social card is SVG; some social platforms require a PNG rendition before displaying a rich preview.

## Verification

See `notes/verification.md` for the build, browser and Lighthouse checks performed on this version. Lighthouse scores are local measurements and can change with hosting, devices and later content changes.
