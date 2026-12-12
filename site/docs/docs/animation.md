---
title: "Animation"
description: "Animate a change, choose how views come and go, fly a view between screens, play Lottie, move views and respond to gestures."
lastUpdated: 1796688000000
prev: {"text":"Theming and dark mode","link":"/docs/theming"}
next: {"text":"Accessibility","link":"/docs/accessibility"}
---

# Animation

Wrap a state change in `animate` and the views it moves, resizes or recolours glide there instead of jumping; give a view `transition:` and it comes and goes its own way; give two views on two screens one `shared:` name and one flies into the other; show a `Lottie` for a designer's animation; give a component gesture handlers and it follows the finger.

Animations run on the platform's own animation system: UIKit on iOS, Android's transitions on Android and CSS transitions in the web preview.

## Animate a change

`animate` is a global function. It runs its block at once and animates the update that block makes:

<<< @/snippets/animate-api.twl

Ridge Bank's card screen keeps the card number hidden until the customer asks for it. The button flips a `state` value inside `animate(.spring)`, so the views around the number move to make room with a spring, and the number, which has `transition: .slideUp`, rises into place:

<<< @/snippets/bank-animate.twl

The block is ordinary code: set state, call a function, change a list. Twila applies the change as it would without `animate`, then tells the platform to animate that one update. A change made outside `animate` still happens at once. How a whole screen comes and goes is separate: `Screen(transition:)` picks that, as [Navigation and screens](/docs/navigation#choose-how-a-screen-is-shown) explains.

## Choose a style

The first argument is an `Animation`:

<<< @/snippets/animation-api.twl

| Style | Feel | Length when `duration` is 0 |
| --- | --- | --- |
| `.smooth` (default) | Eases in and out | 0.35 s |
| `.spring` | A spring that settles without overshooting | 0.5 s |
| `.bouncy` | A spring that overshoots a little | 0.6 s |
| `.quick` | Fast and plain, for small things | 0.2 s |

`duration:` sets the length in seconds: `animate(.spring, duration: 0.5) { open = !open }`. The default, `0`, keeps the style's own length from the table. `animate { open = !open }` with no arguments uses `.smooth`.

## What animates

The views the change moves or resizes animate to their new place and size. On iOS and Android, views the change brings in fade in where they belong, rather than growing from nothing. Each platform animates the whole update in one go:

| Platform | How the update animates |
| --- | --- |
| iOS | The update is applied inside a UIKit animation, a spring for `.spring` and `.bouncy`. New views fade in |
| Android | A transition set animates bounds, transforms and fading in. New views fade in |
| Web preview | CSS transitions on the styles the update changes. New views appear without fading |

Nothing runs in Twila per frame. The app sends the update once, marked as animated, and the platform does the rest, so an animation costs the same Twila work as the change without it.

To choose how a view comes and goes, and to animate it going, give it `transition:`, as the next section explains.

## Show and hide a view

Any view takes `transition:`, a `Transition`. When an `if` or `for` shows the view, it comes in from an offstage state; when it hides the view, the view goes back the same way and is then removed:

<<< @/snippets/transition-api.twl

| Transition | The view comes in |
| --- | --- |
| `.platform` | Fading in, the same as `.fade` |
| `.fade` | Fading in |
| `.slide` | Sliding 32 points in from the trailing edge, fading in |
| `.slideUp` | Rising 24 points from below, fading in |
| `.scale` | Growing from 85% of its size, fading in |
| `.instant` | At once, without moving |

Coming in takes 0.3 s; going out takes 0.2 s, back to the same offstage state, and the view no longer takes taps while it goes. In Ridge Bank's card screen above, the card number has `transition: .slideUp`: it rises into place when the customer taps "Show card details" and drops away when they tap "Hide details".

`transition:` works with or without `animate`. A change outside `animate` still brings the view in and out its own way; the views around it move at once. Inside `animate`, they also move to make room with the animation's style.

The transition only plays when the view joins or leaves a parent that is already on screen. Views that are part of a screen as it first appears come with the screen. Without `transition:`, a view a change removes disappears at once.

`Screen(transition:)` takes the same `Transition`, but a screen has no `.scale` animation; use `.scale` on views. How a screen comes and goes is covered in [Navigation and screens](/docs/navigation#choose-how-a-screen-is-shown).

iOS animates the view with UIKit, Android with its view animator and the web preview with the Web Animations API, so all three show the same movement.

## Move a view after layout

Any view takes four arguments that move it after layout, without moving what's around it:

<<< @/snippets/move-api.twl

`opacity` runs from 0 (invisible) to 1. `scale` grows or shrinks the view around its centre; 1 is its laid-out size. `rotation` turns it clockwise, in degrees. `offset: (x, y)` shifts it by that many points. The space the view takes in its row or column stays where layout put it, so its neighbours don't move.

Set them from state, and change that state inside `animate` to make them glide: `Column(offset: (0, y), scale: size) { ... }`. Changed outside `animate`, they jump. A parent doesn't clip a child moved past its edges.

## Fly a view between screens

Give a view on one screen and a view on the next the same name with `shared:`, and they become one view moving: when the screen goes on, the first grows or shrinks into the second, its frame and corners changing and one picture fading into the other. Going back, it flies home (ADR-031).

Ridge Bank's Cards tab shows each card in a row, named after its last four digits:

<<< @/snippets/bank-cards-shared.twl

The card's own screen names its card the same way, so tapping a card's row grows the card from the row into the detail screen:

<<< @/snippets/bank-card-detail-shared.twl

The name is any `String`; put an id in it, such as `"card {c.last4}"`, so each card has its own. `shared:` works on any view, and on a component it is the component's frame, with its one child's corners.

| The screen arriving | What happens |
| --- | --- |
| Keeps `transition: .platform` (the default) | It fades in under the flight instead of sliding |
| Names its own `transition:` | It keeps it, and the flight runs over it |
| Has `transition: .instant` | No flight |

There is no flight with reduced motion, on an edge swipe back, or when either view is out of sight (scrolled away, or under a hidden tab). When two views on one screen have the same name, the first in sight flies. The flight lasts about 0.35 s and is a picture of each end, so content that changes meanwhile, such as a video or a map, shows as it was.

| Platform | How it flies |
| --- | --- |
| iOS | Both views drawn to pictures, with one `UIView` spring over the window |
| Android | A `ValueAnimator` on a view in the host's overlay |
| Web preview | The browser's View Transitions (`view-transition-name`) |

A test sees the name, not the flight. Ridge Bank's test saves the detail screen as a [snapshot](/docs/tests#snapshots):

<<< @/snippets/bank-shared-test.twl

The snapshot shows the card with its name:

<<< @/snippets/bank-shared-snapshot.txt

## Play a Lottie animation

`Lottie(source, loops:, playing:)` is a built-in view that plays a Lottie animation, a `.json` file from the app's `assets/` folder or the web, with Airbnb's player on each platform:

| Argument | Default | Does |
| --- | --- | --- |
| `source` | | The file: `"success.json"` from `assets/`, or a web address |
| `loops` | `false` | `true` plays it again and again |
| `playing` | `true` | `false` holds it still |

It plays once when it shows. It is square unless given a `height:`, with the picture fitted inside. With reduced motion it shows its last frame. A screen reader skips it unless it has `says:`, so say what it means.

Ridge Bank's receipt plays a tick drawn in a green disc (`assets/success.json`, 120 by 120, under a second at 60 frames a second) right after a transfer goes through, and a plain icon when the receipt is opened later:

<<< @/snippets/bank-lottie.twl

The send test checks a screen reader hears it:

<<< @/snippets/bank-lottie-test.twl

| Platform | Player |
| --- | --- |
| iOS | lottie-ios 4.6.1, on its Core Animation engine |
| Android | lottie-android 6.7.1 |
| Web preview | lottie-web 5.13.0's light build (SVG, no expressions), from a CDN |

Apps without a `Lottie` don't carry the player: `twila build ios` leaves the framework out, and `twila build android` adds lottie-android only to apps that show one. An app with one is a few MB bigger on iOS and a few hundred KB on Android. The first iOS build fetches the prebuilt framework once, about 30 MB. The dev hosts always carry it.

Flights, transitions and Lottie all run on the platform, with no Twila work per frame; a runtime test fails if that changes.

## Gestures

A component hears gestures with `on` handlers, the way it hears `on tap`. This card follows the finger as it is dragged, springs back when it is let go, and grows on a double tap:

<<< @/snippets/standalone/gestures.twl

`on drag(d)` runs as the finger moves and sets `y`, which moves the card through `offset:`. `on dragEnd(d)` runs once when the finger lifts: it records how far the card was pulled, then sets `y` back to 0 inside `animate(.spring)`, so the card springs home.

| Handler | Runs |
| --- | --- |
| `on tap` | When the person taps the component |
| `on doubleTap` | On two quick taps |
| `on longPress` | When the person presses and holds |
| `on swipe(dir)` | On a quick flick; `dir` is a `Direction`: `.left`, `.right`, `.up` or `.down` |
| `on drag(d)` | Each time the finger moves while dragging; `d` is a `Drag` |
| `on dragEnd(d)` | Once, when the finger lifts after a drag; `d` is a `Drag` |
| `on pinch(p)` | Each time a two-finger pinch changes; `p` is a `Pinch` |
| `on pinchEnd(p)` | Once, when the fingers lift after a pinch |
| `on rotate(r)` | Each time two fingers turn; `r` is a `Rotate`, its `angle` in degrees, clockwise |
| `on rotateEnd(r)` | Once, when the fingers lift after a turn |

Gesture handlers go on a `component`, beside its `state`; an `app` or `screen` that declares one is E0107. To make part of a screen respond, wrap it in a component. Each handler is an ordinary [handler](/docs/glossary#handler): it changes state, and the views that read that state update.

`Drag`, `Pinch` and `Rotate` are what the handlers receive. Points are from the component's top left:

<<< @/snippets/gesture-api.twl

Use `velocity` to fling: on `dragEnd`, a large `d.velocity.y` means the person threw the view rather than placing it. A drag that is still moving fast when the finger lifts also counts as a swipe.

### Draw, turn and size

A drag's `location` is where the finger is, so a list of them is what it drew; [`Path`](/docs/views#draw-a-line) shows it. A pinch and a turn count from when the fingers went down, so keep the size and the angle when they lift: the next gesture starts again from 1 and 0.

<<< @/snippets/standalone/sketch.twl

One component can drag, pinch and turn at once. [Tearaway](/examples/tearaway) moves its stickers that way.

### How it runs

Each handler runs once per touch event the platform reports, never per frame on its own, and the platform draws the movement in between. iOS uses UIKit gesture recognizers, Android a touch listener with its gesture and scale detectors, and the web preview pointer events: drag with the mouse, double-click for `on doubleTap`, hold the button for half a second for `on longPress`, and pinch on a trackpad (or hold Ctrl and scroll) for `on pinch`.

A component with `on tap` gives under the finger: it shrinks a little and dims while it's held, and springs back when let go. There's nothing to write. A touch that turns into a scroll doesn't count, and with reduced motion it only dims (ADR-062).

A component's `on tap` runs on a real touch on iOS, Android and the web preview. Builds before `22e2d84` only ran it through `twila drive` and tests.

The press-and-hold menu that lists actions for a view is `menu:`, not a gesture handler; see [Context menus](/docs/platform-interactions#context-menus).

### Test a gesture

Tests and [drive](/docs/drive) sessions run the handlers directly, without a finger:

| In a test | With `twila drive` | Runs |
| --- | --- | --- |
| `doubleTap("Pull me")` | `doubleTap "Pull me"` | `on doubleTap` |
| `longPress("Pull me")` | `longPress "Pull me"` | `on longPress` |
| `drag("Pull me", by: (0, 120))` | `drag "Pull me" 0 120` | `on drag`, then `on dragEnd` |
| `pinch("Pull me", scale: 2)` | `pinch "Pull me" 2` | `on pinch`, then `on pinchEnd` |
| `rotate("Pull me", by: 15)` | `rotate "Pull me" 15` | `on rotate`, then `on rotateEnd` |
| `swipe("Pull me", to: .right)` | `swipe "Pull me" right` | `on swipe` |

Each finds the component showing that text. If that component has no matching handler, the call fails: ``nothing with `on longPress` shows "Pull me"``.

## Reduced motion

People who turn motion down get the change without the animation, and views with `transition:` appear and disappear at once:

| Platform | Setting | Result |
| --- | --- | --- |
| iOS | Reduce Motion | The change happens at once |
| Android | Animations off (animator duration scale 0) | The change happens at once |
| Web preview | `prefers-reduced-motion: reduce` | The change happens at once |

A [shared view](#fly-a-view-between-screens) doesn't fly, and a [`Lottie`](#play-a-lottie-animation) shows its last frame. You don't need to check the setting yourself. The state change still happens either way; only the motion is skipped.

## Tests and drive sessions

Tests and [drive](/docs/drive) sessions see the result of a change straight away, as if there were no animation. After tapping Ridge Bank's "Show card details", a test can look for the card number at once, without waiting. The same goes for `transition:`: a view an `if` hides is gone from the test's view of the screen straight away.

**Next:** make every screen work with a screen reader in [Accessibility](/docs/accessibility).
