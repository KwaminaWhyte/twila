- `app/app.twl`: the theme and the app's shared state: `guides`, `tab` (the tab showing), and the
  `stored state` settings (`saved`, `showSummaries`, `sortBy`, `reminders`). `app.toggleSaved(id)` saves or unsaves.
- `app/model.twl`: the `Guide` type. `app/sample.twl`: the guides it starts with.
- `app/screens/main.twl`: `Main`, the `Tabs` with three `Tab`s. The Saved tab's badge counts `app.saved`.
- `app/screens/discover.twl`: `DiscoverTab`, every guide, sorted by `app.sortBy`, with the screen's search field.
- `app/screens/saved.twl`: `SavedTab`, the saved guides, swipe to remove, an empty state that switches tab.
- `app/screens/settings.twl`: `SettingsTab`, toggles and a picker bound to `$app.…`, and a clear-all that asks first.
- `app/screens/guide.twl`: `GuideScreen(guideId:)`, one guide, pushed over the tabs, with Save in the bar.
- `app/components/guide-row.twl`: `GuideRow`, one guide in a list; tapping it goes to `GuideScreen`.
