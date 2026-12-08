A Twila app: one codebase, native on iPhone and Android. It starts as a small list
you add to, with a screen for each item, so you can see every part of a Twila app
working before you make it your own.

## Make it yours

- The list lives in `app/app.twl` (`state items`). Make it `stored state items` and it's
  kept on the phone between launches.
- `Item` in `app/model.twl` is what one row holds: add a field, then show it in
  `app/components/item-row.twl` and `app/screens/detail.twl`.
- New screens go in `app/screens/`, one per file; `go MyScreen()` opens one.
- Each screen's tests sit at the bottom of its file. `twila test` runs them all.
