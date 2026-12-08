---
title: "Ridge Bank: cards"
description: The Cards tab and one card's screen. A paging row of cards, toggles bound to one card in the app's list, a stepper, a spring animation, a card that turns over with a tap and a card that flies between screens.
---

# Cards

The Cards tab shows each prepaid card as a card face you can swipe through, with a row for each below. Tapping a row opens that card: freeze it, turn online payments on or off, change its daily limit, or show its number. Tapping the card turns it over. The card face flies from the tab into the card's screen.

**Files:** [`screens/cards.twl`](%GITHUB%/blob/main/examples/bank/app/screens/cards.twl), `CardFace` in [`components.twl`](%GITHUB%/blob/main/examples/bank/app/components.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-cards.webp" alt="The Cards tab: a dark card face for Visa prepaid 9967 marked Active, the edge of a second card, a hint, and a row for each card with its balance." width="390" height="848" loading="lazy"><figcaption>The Cards tab.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-card-detail.webp" alt="One card&#39;s screen: the card marked Frozen, Freeze card and Online payments switched on, Daily limit GHS 1000 with minus and plus, a note that payments are declined until it is unfrozen, and Show card details." width="390" height="848" loading="lazy"><figcaption>A frozen card. Back on the Cards tab, its icon shows a badge.</figcaption></figure>
</div>

## The Cards tab

<<< @/snippets/examples/bank-cards/cards-tab.twl

- `Scroll(.horizontal, paging: true)` swipes one card at a time.
- `CardFace(card: c, width: 320, shared: "card {c.last4}")`: `width:` works on any view, components too. `shared:` names the view for the flight below.
- Each `ServiceRow` opens `CardDetail` with the card's `id`, not a copy of the card. The detail screen then reads and changes the card in `app.cards` itself.

## The card face

<<< @/snippets/examples/bank-cards/card-face.twl

A component that only shows a card. The colors and radius are theme tokens from `app.twl` (`.ink`, `.onInk`, `.card`, `.gutter`), so changing the theme restyles every card. `Badge(...)` is a small label; its text comes from an `if` expression.

## One card's screen

<<< @/snippets/examples/bank-cards/card-detail.twl

<<< @/snippets/examples/bank-cards/indices.twl

This is the key idea of the page. `indices()` finds where the card with this `cardId` sits in `app.cards`. The `for i in indices()` loop runs once (or not at all, if the card is gone), and inside it every control binds to one field of that one card:

- `Toggle("Freeze card", on: $app.cards[i].frozen)`
- `Toggle("Online payments", on: $app.cards[i].online)`
- `Stepper(..., value: $app.cards[i].dailyLimit, range: 100..5000, step: 100)`

Flipping a toggle changes the card in the app's list, so the Cards tab, Home's frozen banner and the tab's badge all update at once. See [Bind app state and one field of one item](/docs/bindings#bind-app-state-and-one-field-of-one-item) and [Steppers and sliders](/docs/views#steppers-and-sliders).

**Show card details** flips `showNumber` inside `animate(.spring) { ... }`, and the number line comes in with `transition: .slideUp`. See [Animate a change](/docs/animation#animate-a-change) and [Show and hide a view](/docs/animation#show-and-hide-a-view).

## The card turns over

On the card's screen the card is a `TurnCard`: a tap turns it to its back, with the full number, and another tap turns it to its face again.

<<< @/snippets/examples/bank-cards/turn-card.twl

- `on tap` makes the whole component tappable; `hint:` tells a screen reader what a tap does.
- The change happens inside `animate(.spring) { ... }`, and each side has `transition: .scale`: one side shrinks away as the other grows in, on the phone's own animation system.
- The `shared:` name now sits on `TurnCard`, so the flight from the tab lands on it.

## The card flies between screens

The card face on the tab and the one on the card's screen have the same `shared:` name, `"card 9967"`. When the card's screen opens, the phone grows one into the other; going back, it flies home. On the web preview the browser's View Transitions do the same. Nothing else is needed. See [Fly a view between screens](/docs/animation#fly-a-view-between-screens).

## The frozen badge

In `screens/main.twl`, the Cards tab counts frozen cards:

<<< @/snippets/examples/bank-cards/badge.twl

`frozenBadge()` gives `"1"` when one card is frozen and `none` when none are, so the badge disappears.

## The tests

<<< @/snippets/examples/bank-cards/tests.twl

`tap("•••• •••• •••• 9967")` taps the card's face to turn it over, and the test sees the back at once. `enter("1100", into: "Daily limit")` sets the stepper. A test can't see the flight, but `snapshot("card detail")` saves the screen as text, `shared` name included, and later runs compare against it:

<<< @/snippets/examples/bank-cards/snapshot.txt

And in `screens/main.twl`, the frozen banner on Home links back here:

<<< @/snippets/examples/bank-cards/test-frozen.twl

```sh
twila test examples/bank/app/screens/cards.twl
```

```text
examples/bank/app/app.twl
  screens/cards.twl
    ✓ a card turns over with a tap, and back (8 ms)
    ✓ a card's daily limit goes up in steps (3 ms)
    ✓ a card freezes in one tap (5 ms)
    ✓ a card flies from the Cards tab into its own screen (0 ms)
✓ 4 passed
```

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `Scroll(.horizontal, paging: true)` | The card row | [Search, refresh and input](/docs/platform-interactions) |
| Bindings to `$app.cards[i].field` | Toggles and stepper | [Bindings](/docs/bindings#bind-app-state-and-one-field-of-one-item) |
| `Stepper` | Daily limit | [Views and layout](/docs/views#steppers-and-sliders) |
| `animate(.spring)`, `transition:` | Card details, the card turning over | [Animation](/docs/animation) |
| `on tap` on a component | `TurnCard` | [Gestures](/docs/animation#gestures) |
| `shared:` | The flying card | [Animation](/docs/animation#fly-a-view-between-screens) |
| `Tab(badge:)` | Frozen count | [Tabs and icons](/docs/tabs-icons) |
| `snapshot` | The detail screen | [Tests](/docs/tests#snapshots) |
| Theme tokens | `CardFace` | [Theming and dark mode](/docs/theming) |

## Things to try

1. **Show more of the next card.** Change `width: 320` to `280` on the tab's `CardFace`.
2. **Change the limit's step** to `500`. The limit test still passes (1100 is in range), but the snapshot test fails: the saved screen has `step=100`. A snapshot catches changes no `waitFor` looks at.
3. **Rename one shared name.** Change the detail screen's `shared:` to `"a card {app.cards[i].last4}"`. The two names no longer match, so there'd be no flight, and the snapshot says what changed:

   ```text
   ✗ a card flies from the Cards tab into its own screen
     the screen isn't the snapshot "card detail" (screens/snapshots/cards/a card flies from the Cards tab into its own screen - card detail.txt):
     line 6:
     - TurnCard gestures="tap" shared="card 9967"
     + TurnCard gestures="tap" shared="a card 9967"
     (if this change is meant: `twila test --update`)
   ```

## Full source

::: details screens/cards.twl
<<< @/snippets/examples/full/bank/app/screens/cards.twl
:::
