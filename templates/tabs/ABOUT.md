A Twila app with a native tab bar: native on iPhone and Android from one codebase.
Three tabs: **Discover** lists short guides with search, **Saved** keeps the ones you
save (with a count on the tab), and **Settings** holds choices kept on the phone.
Tapping a guide pushes its own screen over the tabs; back brings the tab back as it was.

## Make it yours

- **Your content.** `Guide` in `app/model.twl` is one item; `app/sample.twl` is the
  list it starts with. Rename them for what your app lists (products, places, lessons),
  then show the new fields in `app/components/guide-row.twl` and `app/screens/guide.twl`.
- **From a server.** Put the calls in a new `app/api.twl` and load `app.guides` in the
  app's `on appear`; canned answers for `twila dev` and `twila test` go in `mocks/`.
- **Another tab.** Write a `component` with a `Screen` in `app/screens/`, then add a
  `Tab("Title", icon: "star") { MyTab() }` to `app/screens/main.twl`. Icons are SF Symbol
  names; Android draws the matching Material icon.
- **Keep the bar under pushed screens.** `Tabs(selection: $app.tab, stacks: true)` gives each
  tab its own navigation stack.
- **Settings** are `stored state` on the app (`app/app.twl`), so they survive restarts.
