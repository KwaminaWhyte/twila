- `app/app.twl`: the app. Its `state items` is shared by every screen as `app.items`. `start Home()` is the first screen.
- `app/model.twl`: the `Item` type.
- `app/screens/home.twl`: `Home`, the list. Its own `state draft` is the text being typed; `derived left` counts what's not done.
  Tapping a row (`ItemRow`) goes to `Detail`.
- `app/screens/detail.twl`: `Detail(itemId:)`, one item: mark it done, or delete it and go back.
- `app/components/item-row.twl`: `ItemRow`, one item in the list; tapping it goes to `Detail`.
- The list of items is a sample. Building something else? Delete the files you don't keep, so none
  still uses `Item` after you change `model.twl`.
