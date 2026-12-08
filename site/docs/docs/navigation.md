---
title: "Navigation and screens"
description: "Move between screens, show sheets and hand values back."
lastUpdated: 1796688000000
prev: {"text":"Charts, rings and QR codes","link":"/docs/charts"}
next: {"text":"Tabs and icons","link":"/docs/tabs-icons"}
---

# Navigation and screens

A [screen](/docs/glossary#screen) is a page the person moves to and back from; `go` opens one and `back` closes it. The Checkout example starts on a screen and passes it data:

<<< @/snippets/shop-start.twl

The screen is declared `screen Checkout(cart: List<Product>)`. Its parameters are checked like a function's, and inside the screen `cart` is available to its view and functions.

## Two kinds of Screen

The lowercase `screen` declaration owns a page's state, parameters and functions. The capitalized `Screen(title: ...)` inside its view is a view: it draws the native title bar and says how the page is shown. Every screen's view usually starts with one.

An app can have its own `view`, as Counter does, and `go` from it opens a screen on top; `back` returns to the app's view. Once the app has several screens of its own, give it a starting screen with `start` instead, as Checkout and the [tutorial](/docs/tutorial#_5-add-a-second-screen) do.

## Move through the stack

| Write | What happens |
| --- | --- |
| `go Checkout(cart: cart)` | Opens a screen on top of this one |
| `go Accounts() as .fullScreen` | Opens it a different way, this time only |
| `replace GameOver(score: 3)` | Swaps the current screen for another |
| `back` | Closes the current screen |
| `back to Menu` | Closes screens until a `Menu` is on top |
| `back with payee` | Closes the screen and hands `payee` to whoever opened it |
| `await go PickPayee()` | Opens a screen and waits for what it hands back |

Use `go` when the person should be able to come back, and `replace` when the current step is finished. The screen underneath stays as it was: its state, its chosen tab and its scroll position.

Every screen above the first gets a back button without you writing one: a chevron on iOS, which also goes back on a swipe from the leading edge, and Material's up arrow on Android, beside the system back gesture. A screen above the first also covers the tab bar, the usual structure for an app with tabs; going back brings the bar back. With [a stack per tab](/docs/tabs-icons#a-stack-per-tab) instead, a pushed screen opens inside the tab showing, with the bar under it, and `back`, `back to`, `replace` and `await go` work on that tab's stack.

## Choose how a screen is shown

A screen says how it comes on with `Screen(presentation:)`:

| Presentation | What the person sees | How it closes |
| --- | --- | --- |
| `.push` (default) | Slides in from the trailing edge, with a back button | Back button, edge swipe, system back |
| `.modal` | A card from the bottom over the dimmed screen below | Drag down, or its close mark |
| `.fullScreen` | Covers everything | Its close mark |
| `.sheet` | Covers the lower part of the screen | Drag down, its close mark, or a tap outside it |

A sheet with `expands: true` rests at the half stop, drags up to full height and back, and closes on a drag down from half. The web preview gives it a grabber to drag or tap.

`transition:` picks the animation: `.platform` (the default: a slide for a push, up from the bottom for the rest), `.slide`, `.fade`, `.slideUp` or `.instant`. Ridge Bank's Activity screen fades in with `transition: .fade`.

One `go` can show a screen another way. Accounts is normally pushed, but this Home shortcut covers the whole screen with it:

<<< @/snippets/bank-go-as.twl

`Screen(presentation: .sheet)` is a whole screen on the stack, with its own state, opened with `go`. The `Sheet` view is different: it's part of the current screen and shows while its `isPresented` binding is true.

## Hand a value back

A screen that picks something says what it hands back in its header, and closes with `back with`. Ridge Bank's recipient picker:

<<< @/snippets/bank-pick-payee.twl

The screen that opens it waits with `await go`:

<<< @/snippets/bank-await-payee.twl

`PickPayee` returns `Payee`, so `await go PickPayee()` gives a `Payee?`. It's `none` when the screen closes any other way: `back`, the close mark, a drag down or the system back. Tests and the dev loop don't wait for a person to choose.

`await go` on a screen with no `returns` is [E0306](/docs/e0306), and `back with` in a screen with no `returns` is [E0307](/docs/e0307).

## Ask before leaving

A half-filled form can ask before the person loses it. Set `confirmLeave:` to the question, and only when there is something to lose:

<<< @/snippets/bank-confirm-leave.twl

Every way out then shows the platform's own dialog with **Discard** and **Keep editing**: the back button, the edge swipe, a drag down, a tap outside a sheet, the system back and `twila drive back`. A `back` in your code doesn't ask, because the program chose to leave.

Tests go back the way a person would, and tap the dialog's buttons by name:

<<< @/snippets/bank-leave-test.twl

`goBack()` asks first, like the back button. `dismiss()` closes the modal or sheet showing, like its close mark. The method is `goBack` because `back` is a keyword.

## Shape the screen's bar

The bar holds the title and back button. `leading:` and `trailing:` add your own buttons at either end; they stay put while the content scrolls and update when the state they read changes:

<<< @/snippets/bank-bar-trailing.twl

`bar:` picks the bar's look:

| Bar | What the person sees |
| --- | --- |
| `.standard` (default) | The title in the bar |
| `.large` | A big title under the bar, as a top-level screen often has |
| `.hidden` | No bar; the content starts at the top. Back still works by gesture |
| `.transparent` | The bar floats over the content with nothing behind it, for a photo or a map |

Ridge Bank's Payments tab uses `Screen(title: "Payments", bar: .large)`. Tests tap a bar button by its label, like any other button.

## More ways in

- **Tabs** hold the top-level screens, and can keep a stack each: see [Tabs and icons](/docs/tabs-icons).
- **Links** such as `ridge://card/9967` can open a screen: see [Links](/docs/links).
- **Search** in the title bar: see [Search, refresh and input](/docs/platform-interactions#search).

## Who owns what

State declared in a screen belongs to that screen, and its tasks are cancelled when it closes, so a late reply can't write to a page that's gone. Use `on appear` for work tied to the screen's life. Shared data goes on the `app`, read as `app.name` from any screen; see [State](/docs/state#share-state-across-screens).

**Next:** give the app top-level destinations with [Tabs and icons](/docs/tabs-icons).
