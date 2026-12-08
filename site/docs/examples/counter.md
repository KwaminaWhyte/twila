---
title: "Example: Counter"
description: The smallest Twila app. One piece of state, a label, two buttons and a test, in 24 lines.
---

# Counter

The smallest Twila app: a label that counts taps, a button that adds one, and a Reset button that only shows once there's something to reset. It's 24 lines, including its test.

**Level:** start here. **File:** [`examples/counter.twl`](%GITHUB%/blob/main/examples/counter.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/counter.webp" alt="The counter on the iOS simulator: Tapped 3 times, a Tap me button and a Reset link." width="390" height="246" loading="lazy"><figcaption>After three taps, on the iOS simulator.</figcaption></figure>
</div>

## What you'll learn

- An `app` with one piece of `state`.
- A `view` built from a column, a label and buttons.
- How changing state redraws the screen.
- An `if` inside a view.
- A `test` that taps buttons like a person would.

## Run it

From the repository root, with `twila` built ([Install and run](/docs/quick-start)):

```sh
twila dev --web examples/counter.twl
```

It prints `Previewing examples/counter.twl at http://localhost:7700`. Pass `--port 7710` to use another port. Open it, tap **Tap me** a few times, then **Reset**. Leave it running: when you save the file, the page updates and keeps the count.

Run the test:

```sh
twila test examples/counter.twl
```

```text
examples/counter.twl
  ✓ tapping counts, and reset starts over (0 ms)
✓ 1 passed
```

To run it on a phone, set up [Android](/docs/android) or [iOS](/docs/ios) first; [Dev mode](/docs/dev-mode) shows the commands.

## Walk through the code

### The app and its state

<<< @/snippets/examples/counter/state.twl

`app Counter` is the whole program. `state count = 0` is a value the screen shows. Twila works out its type (`Int`) from the `0`. When `count` changes, every part of the screen that reads it is drawn again. You never call a "refresh" yourself. See [State](/docs/state) and [Reactivity](/docs/reactivity).

### The view

<<< @/snippets/examples/counter/view.twl

- `Column(gap: 16, align: .center)` stacks its children with 16 points between them, centred.
- `Text("Tapped {count} times", style: .title)` puts `count` inside the text with `{...}`. Each time `count` changes, this label changes.
- `Button("Tap me") { count += 1 }`: the block after a button runs when it's tapped.
- `if count > 0 { ... }` inside a view adds the Reset button only while the count is above zero. Tap Reset and it disappears.
- `style: .plain` draws the button as a link rather than a filled button.

On a phone these are the platform's own views: on Android `Text` is a `TextView` and `Button` a Material button, on iOS a `UILabel` and a `UIButton`. See [Views and layout](/docs/views) and [Built-in views](/docs/built-in-views).

### The test

<<< @/snippets/examples/counter/test.twl

A test starts the app with `launch(Counter())`, then uses it the way a person does: `tap` a button by its label, and `waitFor(text:)` until a text shows. If the text doesn't show in time, the test fails and prints what the screen shows instead. See [Tests](/docs/tests).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `app` and `view` | The program and its screen | [Basics](/docs/basics), [Views and layout](/docs/views) |
| `state` | `count` | [State and stored state](/docs/state) |
| Text with `{...}` | `"Tapped {count} times"` | [Basics](/docs/basics) |
| `if` in a view | The Reset button | [Views and layout](/docs/views) |
| `test`, `launch`, `tap`, `waitFor` | The test at the bottom | [Tests](/docs/tests) |

## Things to try

1. **Break the test on purpose.** Change `count += 1` to `count += 2` and run `twila test examples/counter.twl`. The test fails and shows you the screen it saw:

   ```text
   counter.twl
     ✗ tapping counts, and reset starts over
       "Tapped 2 times" didn't show within 5 s
       the screen shows:
         App #1
           Counter #2 depth=1
             Column #3 align=.center gap=16
               Text #4 style=.title value="Tapped 4 times"
               Button #5 label="Tap me"
               Button #6 label="Reset" style=.plain
       in test "tapping counts, and reset starts over" (counter.twl:17)
   ✗ 1 failed, 0 passed
   ```

   Put it back to `+= 1`.
2. **Add a button that counts down.** Add `Button("Minus") { count -= 1 }` under **Tap me**. What happens to Reset when the count goes below zero? Why?
3. **Rename the button.** Change `"Tap me"` to `"Add one"` with the preview open: it changes on save and the count stays. The test now fails, because it taps a button called "Tap me". Update the test to match.

Next, [Todos](/examples/todos) adds a list, saving and a component.

## Full source

<<< @/snippets/examples/full/counter.twl
