---
title: "Articles from HTML"
description: "RichText shows an article's HTML as the app's own views: paragraphs, headings, links, quotes, lists, pictures, tables and video cards, in the theme's fonts and colors."
lastUpdated: 1796688000000
prev: {"text":"Lists","link":"/docs/lists"}
next: {"text":"Charts, rings and QR codes","link":"/docs/charts"}
---

# Articles from HTML

News and content apps get their articles as HTML from a CMS. `RichText(html)` shows that HTML as the app's own views, not a web page. The words use the theme's fonts and colors, the article scrolls with the rest of the screen, screen readers read it, and tests can see and tap it.

<<< @/snippets/standalone/article.twl

The runtime reads the HTML once, in Rust, and turns it into ordinary views: `Column`, `Row`, `Text`, `Image`, `Divider` and `Scroll`. It reads it again only when `html`, `base:` or what `open:` reads changes.

## What it shows

| In the HTML | Shows as |
| --- | --- |
| `p`, `br`, `div`, `span` | Paragraphs of text |
| `strong`, `b`, `em`, `i`, `u`, `s`, `code`, `mark`, `small`, `sub`, `sup` | Bold, italic, underlined, struck or code words inside a paragraph |
| `h2` to `h6` | Headings. A screen reader says "heading" after each |
| `a href` | A link inside the paragraph. Only `http`, `https`, `mailto`, `tel` and relative addresses are kept |
| `blockquote`, `q`, `cite` | A quote with a bar beside it |
| `ul`, `ol`, `li` | Bulleted and numbered lists |
| `img`, `figure`, `figcaption` | A picture, with its caption under it |
| `table` and its rows | A table that scrolls sideways when it's wide |
| `pre` | A block of code |
| `hr` | A divider |
| `iframe`, `embed` from YouTube or Vimeo | A card with the video's picture and a play mark; a tap opens the video |

Scripts, styles and forms are dropped with what's inside them. Tags it doesn't know keep their words. `style=` and `class=` are ignored, because the app's [theme](/docs/theming) decides the look. Headings use the theme's text tokens `h2` to `h6` when it has them, as `text h2 = 20 semibold` does above. Without those tokens, headings are bold and sized by level.

## The declaration

<<< @/snippets/richtext-api.twl

## Links

Without `open:`, a tapped link opens in the phone's browser or the app it belongs to, as [`Link.open`](/docs/permissions#hand-off-to-the-phone) does. With `open:`, your code decides. It gets a [`Link`](/docs/links), so it can read `path` and `query`, or open `url`.

`base:` is the address the article came from. Relative links and pictures (`/articles/...`, `media/court.jpg`) are read against it.

The [News example](/examples/news) opens its own stories and YouTube videos in the app and the rest in the browser:

<<< @/snippets/examples/news/reader.twl

`match target.path` takes the newsroom's article links apart with a text pattern, as [links into the app](/docs/links) do. A tap on "the electoral commission's statement" opens that story's `Reader`. The video card links to YouTube's `watch?v=...`, so a tap on it opens a `Watch` screen that plays the embed in a [`WebView`](/docs/views#web-pages). A tap on "full judgment" leaves for the court's site.

## Test it

Tests see an article's words, tap a link by its words, and hear its headings:

<<< @/snippets/examples/news/test-html.twl

<<< @/snippets/examples/news/test-links.twl

A link the phone opens shows in `handedOff()` as `opened https://...`. `twila drive tap "full judgment"` does the same in a [driven app](/docs/drive), and answers `tapped the link https://judiciary.example.gov/judgments/2026-14`.

## What it doesn't do yet

- Words in a paragraph can't be selected or copied.
- A picture inside a paragraph shows as its own block after the paragraph.
- A table column's width is estimated from the number of characters in its longest cell.
- A paragraph with any bold words is measured as bold, which can leave a little room at the end of its lines.

For a whole web page with its own scripts and styles, such as a help center, use [`WebView`](/docs/views#web-pages) or [`Browser.open`](/docs/payments#show-a-page-over-the-app).

**Next:** draw values and codes with [Charts, rings and QR codes](/docs/charts).
