---
title: "Example: News"
description: A small news reader. A paged list of stories that loads the next page at the end, and stories whose HTML shows as the app's own views, with links routed in the app.
---

# News

A small news reader. **Top stories** lists headlines from a newsroom's API, eight at a time, and loads the next page as the reader nears the end. Tap a story and it opens with its HTML shown as the app's own text, headings, quote, picture, table and list. Links to other stories open in the app; the rest open in the browser.

**Level:** next. **Files:** [`examples/news.kn`](%GITHUB%/blob/main/examples/news.kn) and [`examples/news.mocks.json`](%GITHUB%/blob/main/examples/news.mocks.json)

The newsroom is made up. The mock file answers every request, with three pages of stories and two articles.

<div class="example-shots">
<figure class="example-shot"><img src="/examples/news-list.webp" alt="Top stories: a list of headlines, each with a two-line summary under it." width="390" height="848" loading="lazy"><figcaption>Top stories, the first page. The next loads as you near the end.</figcaption></figure>
<figure class="example-shot"><img src="/examples/news-story.webp" alt="A story: the headline, By Akosua Mensah, a paragraph with the word unanimous in bold, an italic quote with a green bar, a Background heading, a paragraph with an underlined green link, and an image with its caption." width="390" height="848" loading="lazy"><figcaption>A story body from HTML, drawn as the app's own views.</figcaption></figure>
</div>

## What you'll learn

- `List(items, more:)` to load the next page at the end, and `refresh:` to start again.
- Decoding a paged API's answer, in the shape Laravel sends.
- `RichText` to show an article's HTML in the app's own fonts.
- `open:` to route a tapped link: the app's own stories in the app, the rest in the browser.
- Tests that scroll to the end, read an article and tap its links.

## Run it

```sh
kente dev --web examples/news.kn
kente test examples/news.kn
```

```text
examples/news.kn
  ✓ the list loads the next page at its end (1 ms)
  ✓ a story shows its HTML as the app's own views (0 ms)
  ✓ a link in a story opens the newsroom's own story in the app (0 ms)
  ✓ a link to another site opens in the browser (0 ms)
✓ 4 passed
```

`news.mocks.json` sits beside `news.kn`, so `kente dev` and `kente test` load it by themselves. In the preview, scroll down: pages 2 and 3 come half a second after the end shows (the mock's `delay`). Then tap **Court upholds election result**.

## Walk through the code

### Types for the API

<<< @/snippets/examples/news/types.kn

A `Page` is what the API sends for one page of stories: the stories in `data`, and where it is in `meta`. The field names follow the JSON, so `current_page` keeps its underscore. An `Article` is one story with its `body` as HTML. See [Types](/docs/types) and [Decode JSON](/docs/http-json).

<<< @/snippets/examples/news/app.kn

### The list, and loading more

<<< @/snippets/examples/news/stories.kn

The screen keeps the stories loaded so far, the last page it loaded, the number of the last page there is, and a problem to show if a page fails.

`List(stories, refresh: ..., more: ...)` gives two things for free:

- `more:` runs when the reader nears the end: on a phone, when one of the last three rows shows. A spinner shows under the rows while it runs, and it never runs twice at once.
- `refresh:` adds pull to refresh, which starts again from the first page.

The banner's **Try again** calls the same `next()`. See [Load more at the end](/docs/lists#load-more-at-the-end).

<<< @/snippets/examples/news/appear.kn

### One page at a time

<<< @/snippets/examples/news/next.kn

`next()` asks for the page after `page`, unless that was the last. A failed request or an answer in another shape sets `problem` and stops; the stories already loaded stay. Otherwise it adds the new stories and keeps `current_page` and `last_page` from `meta`. Reaching the end of the last page calls `next()` again, which returns at once: the list never decides there's no more, the app does.

The mock's first page:

<<< @/snippets/examples/news/page-mock.json

### A row

<<< @/snippets/examples/news/row.kn

`StoryRow` is a component with `on tap`, so the whole row opens the story. `lines: 2` cuts a long excerpt short with "…".

### The story

<<< @/snippets/examples/news/reader.kn

The reader loads one article, then shows its title, its author and `RichText(a.body, ...)`. The body is HTML from the newsroom. `RichText` turns it into the app's own views: paragraphs with bold and italic words, a quote, `h2` headings, a picture with its caption, a table that scrolls sideways, a list and a video card. Its script tag is dropped. See [Articles from HTML](/docs/rich-text).

- `base:` is the story's own address, so a relative link like `/articles/commission-publishes-final-count` becomes `https://news.example.com/articles/commission-publishes-final-count`.
- `open:` gets each tapped link as a `Link`. `match target.path` takes the newsroom's article links apart with a text pattern and opens them in another `Reader`; anything else goes to `Link.open`, the phone's browser. See [Route with a text pattern](/docs/links#route-with-a-text-pattern).

### The tests

<<< @/snippets/examples/news/test-more.kn

`scrollToEnd()` scrolls the list to its end, so its `more:` runs. Page 2 isn't there before it, and is after.

<<< @/snippets/examples/news/test-html.kn

The article's words show and its tags don't. `spoken()` checks a screen reader hears "Background" as a heading.

<<< @/snippets/examples/news/test-links.kn

A test taps a link by its words. The newsroom's own link opens the other story in the app; the court's link is handed to the phone, and `handedOff()` shows it.

## Drive it

The same steps work on a running app. In one terminal run `kente dev --web examples/news.kn`; in another:

```sh
kente drive wait "Court upholds election result"
kente drive scrollToEnd
kente drive wait "Cocoa farmers get a better price"
kente drive tap "Court upholds election result"
kente drive tap "full judgment"
kente drive handedOff
```

`tap "full judgment"` answers `tapped the link https://judiciary.example.gov/judgments/2026-14`, and `handedOff` then prints `opened https://judiciary.example.gov/judgments/2026-14`. See [Driving an app](/docs/drive).

## Kente features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `List(more:)`, `refresh:` | Top stories | [Lists](/docs/lists#load-more-at-the-end) |
| `http.get`, `json<T>()`, `catch` | Pages and articles | [HTTP and JSON](/docs/http-json) |
| `RichText(base:, open:)` | The story | [Articles from HTML](/docs/rich-text) |
| `match` with a text pattern | Routing links | [Links](/docs/links#route-with-a-text-pattern) |
| `Link.open` | Links to other sites | [Permissions and hand-offs](/docs/permissions#hand-off-to-the-phone) |
| `component` with `on tap` | `StoryRow` | [Views and layout](/docs/views#your-own-views-components) |
| `Banner` with a button | A page that failed | [Views and layout](/docs/views) |
| `scrollToEnd()`, `spoken()`, `handedOff()` | Tests | [Tests](/docs/tests#what-a-test-can-do) |
| Mocks | `news.mocks.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |

## Things to try

1. **Reach the last page.** With the preview running, `kente drive logs` once to clear it, then `kente drive scrollToEnd` four times, waiting a moment after each, and `kente drive logs` again. Only pages 2 and 3 were asked for: at the end of page 3, `next()` returns before asking.
2. **See a page fail.** With the preview running, `kente drive offline on`, then `kente drive refresh` pulls the list down, and a banner with **Try again** shows. `kente drive offline off` and **Try again** load it.
3. **Open every link in the app.** Change `_ => Link.open(target.url)` to `_ => await Browser.open(target.url)`, which shows the page over the app ([Show a page over the app](/docs/payments#show-a-page-over-the-app)). The last test now fails, because `handedOff()` says `browsed https://judiciary.example.gov/judgments/2026-14` instead of `opened ...`.

## Full source

<<< @/snippets/examples/full/news.kn

::: details news.mocks.json
<<< @/snippets/examples/full/news.mocks.json
:::
