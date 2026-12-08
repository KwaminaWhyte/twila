---
title: "Animation"
description: "Animate a change, choose how views come and go, move views and respond to gestures."
lastUpdated: 1796601600000
prev: {"text":"Theming and dark mode","link":"/docs/theming"}
next: {"text":"Accessibility","link":"/docs/accessibility"}
---

# Animation

Wrap a state change in `animate` and the views it moves, resizes or recolours glide there instead of jumping; give a view `transition:` and it comes and goes its own way; give a component gesture handlers and it follows the finger.

Animations run on the platform's own animation system: UIKit on iOS, Android's transitions on Android and CSS transitions in the web preview.

## Animate a change

`animate` is a global function. It runs its block at once and animates the update that block makes:

<<< @/snippets/animate-api.kn

Ridge Bank's card screen keeps the card number hidden until the customer asks for it. The button flips a `state` value inside `animate(.spring)`, so the views around the number move to make room with a spring, and the number, which has `transition: .slideUp`, rises into place:

<<< @/snippets/bank-animate.kn

The block is ordinary code: set state, call a function, change a list. Kente applies the change as it would without `animate`, then tells the platform to animate that one update. A change made outside `animate` still happens at once. How a whole screen comes and goes is separate: `Screen(transition:)` picks that, as [Navigation and screens](/docs/navigation#choose-how-a-screen-is-shown) explains.

## Choose a style

The first argument is an `Animation`:

<<< @/snippets/animation-api.kn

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

Nothing runs in Kente per frame. The app sends the update once, marked as animated, and the platform does the rest, so an animation costs the same Kente work as the change without it.

To choose how a view comes and goes, and to animate it going, give it `transition:`, as the next section explains.

## Show and hide a view

Any view takes `transition:`, a `Transition`. When an `if` or `for` shows the view, it comes in from an offstage state; when it hides the view, the view goes back the same way and is then removed:

<<< @/snippets/transition-api.kn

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

<<< @/snippets/move-api.kn

`opacity` runs from 0 (invisible) to 1. `scale` grows or shrinks the view around its centre; 1 is its laid-out size. `rotation` turns it clockwise, in degrees. `offset: (x, y)` shifts it by that many points. The space the view takes in its row or column stays where layout put it, so its neighbours don't move.

Set them from state, and change that state inside `animate` to make them glide: `Column(offset: (0, y), scale: size) { ... }`. Changed outside `animate`, they jump. A parent doesn't clip a child moved past its edges.

## Gestures

A component hears gestures with `on` handlers, the way it hears `on tap`. This card follows the finger as it is dragged, springs back when it is let go, and grows on a double tap:

<<< @/snippets/standalone/gestures.kn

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

Gesture handlers go on a `component`, beside its `state`; an `app` or `screen` that declares one is E0107. To make part of a screen respond, wrap it in a component. Each handler is an ordinary [handler](/docs/glossary#handler): it changes state, and the views that read that state update.

`Drag` and `Pinch` are what the handlers receive, in points from the component's top left:

<<< @/snippets/gesture-api.kn

Use `velocity` to fling: on `dragEnd`, a large `d.velocity.y` means the person threw the view rather than placing it. A drag that is still moving fast when the finger lifts also counts as a swipe.

Each handler runs once per touch event the platform reports, never per frame on its own, and the platform draws the movement in between. iOS uses UIKit gesture recognizers, Android a touch listener with its gesture and scale detectors, and the web preview pointer events: drag with the mouse, double-click for `on doubleTap`, hold the button for half a second for `on longPress`, and pinch on a trackpad (or hold Ctrl and scroll) for `on pinch`.

A component's `on tap` runs on a real touch on iOS, Android and the web preview. Builds before `22e2d84` only ran it through `kente drive` and tests.

The press-and-hold menu that lists actions for a view is `menu:`, not a gesture handler; see [Context menus](/docs/platform-interactions#context-menus).

### Test a gesture

Tests and [drive](/docs/drive) sessions run the handlers directly, without a finger:

| In a test | With `kente drive` | Runs |
| --- | --- | --- |
| `doubleTap("Pull me")` | `doubleTap "Pull me"` | `on doubleTap` |
| `longPress("Pull me")` | `longPress "Pull me"` | `on longPress` |
| `drag("Pull me", by: (0, 120))` | `drag "Pull me" 0 120` | `on drag`, then `on dragEnd` |
| `pinch("Pull me", scale: 2)` | `pinch "Pull me" 2` | `on pinch` |
| `swipe("Pull me", to: .right)` | `swipe "Pull me" right` | `on swipe` |

Each finds the component showing that text. If that component has no matching handler, the call fails: ``nothing with `on longPress` shows "Pull me"``.

## Reduced motion

People who turn motion down get the change without the animation, and views with `transition:` appear and disappear at once:

| Platform | Setting | Result |
| --- | --- | --- |
| iOS | Reduce Motion | The change happens at once |
| Android | Animations off (animator duration scale 0) | The change happens at once |
| Web preview | `prefers-reduced-motion: reduce` | The change happens at once |

You don't need to check the setting yourself. The state change still happens either way; only the motion is skipped.

## Tests and drive sessions

Tests and [drive](/docs/drive) sessions see the result of a change straight away, as if there were no animation. After tapping Ridge Bank's "Show card details", a test can look for the card number at once, without waiting. The same goes for `transition:`: a view an `if` hides is gone from the test's view of the screen straight away.

**Next:** make every screen work with a screen reader in [Accessibility](/docs/accessibility).
