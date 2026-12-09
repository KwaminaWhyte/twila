---
title: "Example: Quiz"
description: A five-question quiz on one screen. An enum with data picks what the screen shows, with haptics, a progress bar and a best score saved on the phone.
---

# Quiz

A quiz of five questions. Tap Start, pick an answer, see if you were right, then move on. At the end you see your score, and your best score is saved on the phone. It's all native views on one screen: no canvas, no server.

**Level:** next. **File:** [`examples/quiz.twl`](%GITHUB%/blob/main/examples/quiz.twl)

## What you'll learn

- An `enum` whose cases carry data, used as the one value that says what the screen shows.
- `match` inside a view, with a branch per case.
- `for` and `if` inside a view.
- `if` as a value, to pick a button's label.
- `Progress`, `Haptics` and a `stored state` best score.
- Tests that play a whole round.

## Run it

From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila dev --web examples/quiz.twl
```

Open the address it prints and play a round. Haptics do nothing in the browser; run it on a phone to feel them ([Dev mode](/docs/dev-mode)).

Run the tests:

```sh
twila test examples/quiz.twl
```

```text
examples/quiz.twl
  ✓ a right answer says so and counts (2 ms)
  ✓ a wrong answer shows the right one (0 ms)
  ✓ a perfect round, and the best score is kept (0 ms)
✓ 3 passed
```

## Walk through the code

### Questions and phases

<<< @/snippets/examples/quiz/types.twl

`Question` is a plain `type`: the text, the choices, and the index of the right one. `questions` is a list made once at the top of the file.

`Phase` is the heart of the app. The screen is always in exactly one of four phases, and two of them carry data: `.asking` knows which question, `.answered` also knows which choice was picked. One enum value replaces a handful of booleans and numbers that could disagree. See [Enums](/docs/enums#cases-and-their-data).

### The app and its state

<<< @/snippets/examples/quiz/state.twl

`phase` starts at `.start`. `score` counts right answers in this round. `best` is `stored state`, so it survives a restart. See [State and stored state](/docs/state).

### The view

<<< @/snippets/examples/quiz/view.twl

- `match phase` draws one branch at a time. When `phase` changes, the screen changes with it. Leave out a case and `twila check` tells you. See [Match](/docs/match).
- `.asking(index)` takes the question number out of the case. `Progress(value:)` takes a number from 0 to 1, so the ints become floats first.
- `for i in 0..<...count` makes one button per choice. Each button passes its own `i` to `pick`.
- In `.answered`, an `if` shows "Right!" or the correct answer.
- `Button(if index + 1 < questions.count { "Next question" } else { "See your score" }, ...)`: here `if` is a value. Each branch gives a text, and the button takes whichever one applies.

See [Views and layout](/docs/views#show-views-conditionally).

### Moving between phases

<<< @/snippets/examples/quiz/actions.twl

All the logic is three small functions, and each one ends by setting `phase`:

- `begin` resets the score and asks question 0.
- `pick` counts a right answer, plays a success or error haptic, and shows the answer.
- `next` asks the next question, or saves the best score with `best.max(score)` and finishes.

A haptic is a hint, not the message: the screen always says "Right!" or "Not quite" too. See [Device APIs](/docs/device-apis#haptics).

### The tests

<<< @/snippets/examples/quiz/test.twl

Each test launches the app and taps answers by their labels. The last one plays a perfect round with a `for` loop over the right answers, checks the score and the saved best, then starts again. See [Tests](/docs/tests).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `enum` with data | `Phase` | [Enums](/docs/enums) |
| `match` in a view | One branch per phase | [Match](/docs/match) |
| `for` and `if` in a view | Choice buttons, right or wrong | [Views and layout](/docs/views#show-views-conditionally) |
| `if` as a value | The Next button's label | [Functions](/docs/functions#the-last-expression-is-the-result) |
| `Progress` | How far through the round | [Charts](/docs/charts) |
| `Haptics.notify` | Right and wrong answers | [Device APIs](/docs/device-apis#haptics) |
| `stored state` | `best` | [State and stored state](/docs/state) |
| `test`, `launch`, `tap`, `waitFor` | Three tests at the bottom | [Tests](/docs/tests) |

## Things to try

1. **Add a question.** Add a sixth `Question` to the list. The counts and the progress bar follow it, but the intro still says "Five questions" and the tests now fail, because they look for "of 5". Update them to match.
2. **Add a phase.** Add a `.paused` case to `Phase` and run `twila check`. It points at the `match` that needs a new branch.
3. **Change the feel.** Swap `Haptics.notify(.error)` for `Haptics.impact(.heavy)` and run it on a phone.

## Full source

<<< @/snippets/examples/full/quiz.twl
