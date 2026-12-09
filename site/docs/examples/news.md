---
title: "Example: News"
description: A small news reader. A paged list of stories that loads the next page at the end, a search that waits for the reader to stop typing, and stories whose HTML shows as the app's own views, with links and YouTube videos kept in the app.
---

# News

A small news reader. **Top stories** lists headlines from a newsroom's API, eight at a time, and loads the next page as the reader nears the end. Its search field asks the newsroom once the reader stops typing. Tap a story and it opens with the day it was published and its HTML shown as the app's own text, headings, quote, picture, table and list. Links to other stories open in the app, a YouTube video plays in the app, and the rest open in the browser.

**Level:** next. **Files:** [`examples/news.twl`](%GITHUB%/blob/main/examples/news.twl) and [`examples/news.mocks.json`](%GITHUB%/blob/main/examples/news.mocks.json)

The newsroom is made up. The mock file answers every request, with three pages of stories, a search and two articles.

<div class="example-shots">
<figure class="example-shot"><img src="/examples/news-list.webp" alt="Top stories: a list of headlines, each with a two-line summary under it." width="390" height="848" loading="lazy"><figcaption>Top stories, the first page. The next loads as you near the end.</figcaption></figure>
<figure class="example-shot"><img src="/examples/news-story.webp" alt="A story: the headline, By Akosua Mensah, a paragraph with the word unanimous in bold, an italic quote with a green bar, a Background heading, a paragraph with an underlined green link, and an image with its caption." width="390" height="848" loading="lazy"><figcaption>A story body from HTML, drawn as the app's own views.</figcaption></figure>
</div>

## What you'll learn

- `List(items, more:)` to load the next page at the end, and `refresh:` to start again.
- `on change(query)` to search as the reader types, and wait for them to stop.
- Decoding a paged API's answer, in the shape Laravel sends, with a JSON key that's a Twila keyword (`type`).
- `date.format(.long)` for the day a story was published.
- `RichText` to show an article's HTML in the app's own fonts.
- `open:` to route a tapped link: the app's own stories and YouTube videos in the app, the rest in the browser.
- `WebView(headers:)` to play a YouTube embed.
- Tests that scroll to the end, search, read an article and tap its links.

## Run it

```sh
twila dev --web examples/news.twl
twila test examples/news.twl
```

```text
examples/news.twl
  ✓ the list loads the next page at its end (1 ms)
  ✓ search waits for the reader to stop typing (0 ms)
  ✓ a story says its kind in the JSON key type (0 ms)
  ✓ a story shows its HTML as the app's own views (0 ms)
  ✓ a link in a story opens the newsroom's own story in the app (0 ms)
  ✓ a video in a story plays in the app (0 ms)
  ✓ a link to another site opens in the browser (0 ms)
✓ 7 passed
```

`news.mocks.json` sits beside `news.twl`, so `twila dev` and `twila test` load it by themselves. In the preview, scroll down: pages 2 and 3 come half a second after the end shows (the mock's `delay`). Type `cocoa farm` in the search field, clear it, then tap **Court upholds election result**.

## Walk through the code

### Types for the API

<<< @/snippets/examples/news/types.twl

A `Page` is what the API sends for one page of stories: the stories in `data`, and where it is in `meta`. The field names follow the JSON, so `current_page` keeps its underscore. An `Article` is one story with its `body` as HTML, and the time it was `published`, if the newsroom says.

Each story has a `"type"` in the JSON, `"news"` or `"video"`. `type` is a Twila keyword, so the field is `type_`: a keyword with a `_` after it is the field `type`. JSON decodes it from and encodes it to the key `"type"`, code reads it as `story.type`, and `Story(type: "video", ...)` makes one. It defaults to `"news"`, so stories without the key still decode. See [Types](/docs/types#field-types) and [Decode JSON](/docs/http-json#decoding).

<<< @/snippets/examples/news/app.twl

### The list, and loading more

<<< @/snippets/examples/news/stories.twl

The screen keeps the stories loaded so far, the last page it loaded, the number of the last page there is, and a problem to show if a page fails.

`List(stories, refresh: ..., more: ...)` gives two things for free:

- `more:` runs when the reader nears the end: on a phone, when one of the last three rows shows. A spinner shows under the rows while it runs, and it never runs twice at once.
- `refresh:` adds pull to refresh, which starts again from the first page.

The banner's **Try again** calls the same `next()`. See [Load more at the end](/docs/lists#load-more-at-the-end).

`search: $query` gives the screen the phone's own search field, bound to `query`. While a search has results in `found`, a plain `List` of them shows instead of the paged one.

### Search as you type

<<< @/snippets/examples/news/search.twl

`on change(query)` runs each time the search field changes `query`. An empty search sets `found` back to `none`, so the paged stories show again.

Otherwise it sleeps for 0.3 seconds first. A keystroke during that sleep changes `query` again, which cancels the run still waiting and starts a new one, so only the last keystroke reaches the newsroom: typing `cocoa farm` sends one request, not ten. `q.urlEncoded()` escapes the words for the address, so the space goes as `%20`. A failed search leaves the results as they were. See [React to a change](/docs/state#react-to-a-change).

<<< @/snippets/examples/news/appear.twl

### One page at a time

<<< @/snippets/examples/news/next.twl

`next()` asks for the page after `page`, unless that was the last. A failed request or an answer in another shape sets `problem` and stops; the stories already loaded stay. Otherwise `stories += p.data` adds the new stories to the end, and it keeps `current_page` and `last_page` from `meta`. Reaching the end of the last page calls `next()` again, which returns at once: the list never decides there's no more, the app does.

The mock's first page:

<<< @/snippets/examples/news/page-mock.json

### A row

<<< @/snippets/examples/news/row.twl

`StoryRow` is a component with `on tap`, so the whole row opens the story. A video story says **Video** above its title. `lines: 2` cuts a long excerpt short with "…".

### The story

<<< @/snippets/examples/news/reader.twl

The reader loads one article, then shows its title, its author, the day it was published and `RichText(a.body, ...)`. `day.format(.long)` writes the date in full, as the app's language does: "Tuesday, 8 December 2026", or "mardi 8 décembre 2026" in French. See [Write a date for people](/docs/time-money#write-a-date-for-people). The body is HTML from the newsroom. `RichText` turns it into the app's own views: paragraphs with bold and italic words, a quote, `h2` headings, a picture with its caption, a table that scrolls sideways, a list and a video card. Its script tag is dropped. See [Articles from HTML](/docs/rich-text).

- `base:` is the story's own address, so a relative link like `/articles/commission-publishes-final-count` becomes `https://news.example.com/articles/commission-publishes-final-count`.
- `open:` gets each tapped link as a `Link`. `match target.path` takes the newsroom's article links apart with a text pattern and opens them in another `Reader`. The video card's link is YouTube's `watch?v=...`, so `"watch"` opens the `Watch` screen with the video's ID from `target.query["v"]`. Anything else goes to `Link.open`, the phone's browser. See [Route with a text pattern](/docs/links#route-with-a-text-pattern).

### A video in the app

<<< @/snippets/examples/news/watch.twl

`Watch` plays the video in a `WebView` of YouTube's embed page. YouTube refuses to play an embed whose request has no `Referer` (its error 153), so `headers:` sends the newsroom's address with each page it opens on YouTube's site, on iOS and Android. The web preview can't set an iframe's headers; it sends the preview's address instead, which YouTube takes. See [Web pages](/docs/views#web-pages).

### The tests

<<< @/snippets/examples/news/test-more.twl

`scrollToEnd()` scrolls the list to its end, so its `more:` runs, and page 2 shows. On a phone tall enough to show all of page 1, its end is already on screen, so page 2 may come before you scroll.

<<< @/snippets/examples/news/test-search.twl

The test types `coc`, then `cocoa farm`, as a person would, and waits for a story only the search finds. The mock answers `search?q=cocoa%20farm` and nothing for `coc`. Clearing the field brings the paged stories back.

<<< @/snippets/examples/news/test-type.twl

The second story in the mock has `"type": "video"`, so its row says **Video**. A `Story` made in code with `type:` encodes back to the key `"type"`.

<<< @/snippets/examples/news/test-html.twl

The article's words show and its tags don't. `spoken()` checks a screen reader hears "Background" as a heading.

<<< @/snippets/examples/news/test-links.twl

A test taps a link by its words. The newsroom's own link opens the other story in the app. **Watch on YouTube**, the video card, opens `Watch` with nothing handed to the phone. The court's link is handed to the phone, and `handedOff()` shows it.

## Drive it

The same steps work on a running app. In one terminal run `twila dev --web examples/news.twl`; in another:

```sh
twila drive wait "Court upholds election result"
twila drive scrollToEnd
twila drive wait "Cocoa farmers get a better price"
twila drive type "Search" "cocoa farm"
twila drive wait "Cocoa farms brace for a dry season"
twila drive type "Search" ""
twila drive tap "Court upholds election result"
twila drive wait "Tuesday, 8 December 2026"
twila drive tap "full judgment"
twila drive handedOff
```

The search field is called `Search`. `tap "full judgment"` answers `tapped the link https://judiciary.example.gov/judgments/2026-14`, and `handedOff` then prints `opened https://judiciary.example.gov/judgments/2026-14`. See [Driving an app](/docs/drive).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `List(more:)`, `refresh:` | Top stories | [Lists](/docs/lists#load-more-at-the-end) |
| `Screen(search:)`, `on change`, `urlEncoded()` | Search | [React to a change](/docs/state#react-to-a-change) |
| `+=` on a list | Adding a page | [Lists](/docs/lists#change-the-collection) |
| A keyword field, `type_` | `Story` | [Types](/docs/types#field-types) |
| `date.format(.long)` | The story's day | [Time and money](/docs/time-money#write-a-date-for-people) |
| `WebView(headers:)` | `Watch` | [Views and layout](/docs/views#web-pages) |
| `http.get`, `json<T>()`, `catch` | Pages and articles | [HTTP and JSON](/docs/http-json) |
| `RichText(base:, open:)` | The story | [Articles from HTML](/docs/rich-text) |
| `match` with a text pattern | Routing links | [Links](/docs/links#route-with-a-text-pattern) |
| `Link.open` | Links to other sites | [Permissions and hand-offs](/docs/permissions#hand-off-to-the-phone) |
| `component` with `on tap` | `StoryRow` | [Views and layout](/docs/views#your-own-views-components) |
| `Banner` with a button | A page that failed | [Views and layout](/docs/views) |
| `scrollToEnd()`, `spoken()`, `handedOff()` | Tests | [Tests](/docs/tests#what-a-test-can-do) |
| Mocks | `news.mocks.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |

## Things to try

1. **Reach the last page.** With the preview running, `twila drive logs` once to clear it, then `twila drive scrollToEnd` four times, waiting a moment after each, and `twila drive logs` again. Only pages 2 and 3 were asked for: at the end of page 3, `next()` returns before asking.
2. **See a page fail.** With the preview running, `twila drive offline on`, then `twila drive refresh` pulls the list down, and a banner with **Try again** shows. `twila drive offline off` and **Try again** load it.
3. **See the search wait.** With the preview running, `twila drive logs` once to clear it, type `cocoa farm` in the search field, then `twila drive logs` again: one `GET https://news.example.com/api/search?q=cocoa%20farm`. Delete the `await time.sleep(0.3)` line, save and type again: each keystroke now sends its own request.
4. **Open every link in the app.** Change `_ => Link.open(target.url)` to `_ => await Browser.open(target.url)`, which shows the page over the app ([Show a page over the app](/docs/payments#show-a-page-over-the-app)). The last test now fails, because `handedOff()` says `browsed https://judiciary.example.gov/judgments/2026-14` instead of `opened ...`.

## Full source

<<< @/snippets/examples/full/news.twl

::: details news.mocks.json
<<< @/snippets/examples/full/news.mocks.json
:::
