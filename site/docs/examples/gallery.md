---
title: "Example: Gallery"
description: A photo gallery. A three-column grid from a server, kept for an hour, pull to refresh, an All and Favourites switch, a photo that flies into its own screen, pinch and double tap to zoom, photos added from the phone, and sharing.
---

# Gallery

A photo gallery. The first screen is a grid of photos, three to a row, loaded from a server and kept on the phone for an hour. Pull it down to refresh. A switch at the top shows all photos or only your favourites. Tap a photo and it flies into its own screen, where you can pinch or double tap to zoom, mark it as a favourite and share it. **Add** picks photos from the phone's library, and they show above the grid. Favourites and added photos are kept on the phone.

**Level:** next. **Files:** [`examples/gallery.twl`](%GITHUB%/blob/main/examples/gallery.twl) and [`examples/gallery.mocks.json`](%GITHUB%/blob/main/examples/gallery.mocks.json)

The photo server is made up. The mock file answers its one request with six photos; their picture addresses point at picsum.photos.

## What you'll learn

- `List(items, columns: 3)` for a grid that only builds what's on screen, with `refresh:` for pull to refresh.
- `http.get(..., cache: 3600)` to keep the server's answer for an hour.
- A segmented `Picker` bound to state, and a `derived` list that follows it.
- A stored `Set<String>` of favourites.
- `shared:` to fly a photo from the grid into its own screen.
- A component with a `bind` parameter that hears `on pinch` and `on doubleTap`.
- `Photos.pick`, `Share.text`, `Haptics` and a toast.
- Tests that open a photo, pinch it, pick photos and check the share sheet.

## Run it

From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila dev --web examples/gallery.twl
twila test examples/gallery.twl
```

```text
examples/gallery.twl
  ✓ the grid shows the photos (1 ms)
  ✓ a photo opens on its own screen, and a favourite is kept (0 ms)
  ✓ no favourites yet says what to do (0 ms)
  ✓ photos added from the phone show first (0 ms)
  ✓ sharing hands the photo to the share sheet (0 ms)
  ✓ pinch and double tap zoom the photo (0 ms)
✓ 6 passed
```

`gallery.mocks.json` sits beside `gallery.twl`, so `twila dev` and `twila test` load it by themselves. In the web preview, **Add** opens a file chooser, and pinching works on a trackpad, or hold Ctrl and scroll ([Gestures](/docs/animation#gestures)).

## Walk through the code

### A photo and the server

<<< @/snippets/examples/gallery/types.twl

`use http` brings in requests. A `Photo` has the fields the server sends: an id, the picture's address, who took it, and its size. `api` is where the server lives.

### The app

<<< @/snippets/examples/gallery/app.twl

The app holds the two things that outlive a restart. `favourites` is a `Set<String>` of photo ids: a set holds each id at most once, so a photo can't be a favourite twice. `mine` is the list of paths to photos added from the phone. Both are `stored state`, so they are saved on the phone. See [State and stored state](/docs/state) and [Set](/docs/standard-library#set).

### The grid

<<< @/snippets/examples/gallery/grid.twl

- `showing` is `"All"` or `"Favourites"`. The `Picker` with `style: .segmented` shows both side by side and binds to it with `$showing`. See [Segments and menus](/docs/platform-interactions#segments-and-menus).
- `shown` is a `derived` list: every photo, or only those whose id is in `app.favourites`. Flip the switch, or change a favourite on the next screen, and the grid follows.
- The view picks one of four things: a `Banner` with **Try again** when loading failed, a loading line, a line saying there's nothing yet (worded for the filter), or the grid.
- `List(shown, columns: 3, gap: 2)` lays the photos three to a row and builds only the rows on screen. `refresh:` runs `load()` when the grid is pulled down. See [Grids](/docs/lists#grids) and [Refresh and swipe actions](/docs/lists#refresh-and-swipe-actions).
- Photos added from the phone have their own grid above, under **From your phone**, in the All view only.

### Loading and adding

<<< @/snippets/examples/gallery/load.twl

- `on appear` loads the photos the first time the screen shows.
- `cache: 3600` keeps the server's answer for an hour. Within that hour, a load or a pull to refresh gets the kept answer at once, with no request. After it, the kept answer still shows at once, and if the server's new answer differs, the lines after `await` run again with it. Offline, the kept answer comes instead of an error. See [Cached answers](/docs/realtime#cached-answers).
- Each `catch` sets `problem` to a message the user can act on, and `return`s. See [HTTP and JSON](/docs/http-json).
- `add()` opens the phone's photo picker for up to five pictures. An empty list means the user closed it. Otherwise the new paths go in front of `mine`, and a toast says how many, with `if` as a value picking "photo" or "photos". See [Photos, files and the camera](/docs/location-media#photos-files-and-the-camera).

### A tile

<<< @/snippets/examples/gallery/tile.twl

`Tile` is a component so it can hear `on tap`, which pushes the photo's own screen. Its `Image` has `description:` for screen readers (and for tests, which find it by that text), `aspectRatio: 1` for a square, and `shared: "photo {photo.id}"`.

### The photo's screen

<<< @/snippets/examples/gallery/photo.twl

- The big photo inside `Zoomable` has the same `shared:` name as the tile, so on a push the tile grows into it, and going back it flies back to the grid. See [Fly a view between screens](/docs/animation#fly-a-view-between-screens).
- `zoom` belongs to this screen. `Zoomable(zoom: $zoom)` gets a binding to it, and the caption under the photo reads it.
- `favourite` is `derived` from `app.favourites`. `toggle()` adds or removes the id, and plays a success haptic when it adds. Because the set is stored, the favourite is still there after a restart. See [Haptics](/docs/device-apis#haptics).
- `share()` opens the share sheet with a line of text and the photo's link. See [Share](/docs/device-apis#share).

### Pinch and double tap

<<< @/snippets/examples/gallery/zoom.twl

`bind zoom: Float` means `Zoomable` changes its caller's value, not a copy, so the screen's caption updates as you pinch. See [Bindings](/docs/bindings).

- `on pinch(p)` sets `zoom` from the pinch's scale, kept between 1 and 4 with `clamp`. `p.scale` counts from where each pinch started, so each pinch starts from the fitted photo.
- `on doubleTap` goes to 2 times, or back to 1, with a spring.
- The `Image` takes `scale: zoom`, and its `aspectRatio` comes from the photo's own size.

See [Gestures](/docs/animation#gestures).

### The tests

<<< @/snippets/examples/gallery/test.twl

The tests find photos by their descriptions, such as `"Photo by Ama Owusu"`. The second taps `"Favourites"`, an option of the segmented `Picker`, by its text. `willPick` says what the photo picker gives, `handedOff()` lists what went to the share sheet, and `pinch` and `doubleTap` run the gesture handlers without a finger. See [Tests](/docs/tests#what-a-test-can-do).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `List(columns:, refresh:)` | The photo grid | [Lists](/docs/lists#grids) |
| `http.get(cache:)`, `json<T>()`, `catch` | Loading the photos | [Cached answers](/docs/realtime#cached-answers) |
| `Picker(style: .segmented)` | All or Favourites | [Segments and menus](/docs/platform-interactions#segments-and-menus) |
| `stored state` with a `Set` | `favourites` | [State and stored state](/docs/state) |
| `derived` | `shown`, `favourite` | [State and stored state](/docs/state) |
| `shared:` | Tile to photo screen | [Animation](/docs/animation#fly-a-view-between-screens) |
| `bind` parameter | `Zoomable(zoom:)` | [Bindings](/docs/bindings) |
| `on pinch`, `on doubleTap` | Zooming | [Gestures](/docs/animation#gestures) |
| `Photos.pick` | **Add** | [Photos, files and the camera](/docs/location-media#photos-files-and-the-camera) |
| `Share.text`, `Haptics.notify` | Share, Favourite | [Device APIs](/docs/device-apis) |
| `Banner`, `toast` | A failed load, photos added | [Views and layout](/docs/views#toasts) |
| `willPick`, `pinch`, `doubleTap`, `handedOff()` | Tests | [Tests](/docs/tests#what-a-test-can-do) |
| Mocks | `gallery.mocks.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |

## Things to try

1. **Zoom further.** Change `clamp(1.0..4.0)` to `clamp(1.0..6.0)` and run the tests. The last one fails: it pinches by 10 and waits for `Zoomed 4.0×`, and now sees `Zoomed 6.0×`.
2. **A denser grid.** Change `columns: 3` to `columns: 4` in both grids.
3. **Watch the flight.** Run it on a phone and tap a photo, then take `shared:` off the `Image` in `Zoomable` and try again: the screen slides in without the photo flying.

## Full source

<<< @/snippets/examples/full/gallery.twl

::: details gallery.mocks.json
<<< @/snippets/examples/full/gallery.mocks.json
:::
