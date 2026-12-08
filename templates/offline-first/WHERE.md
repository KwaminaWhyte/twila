- `app/app.twl`: the theme, and the sync engine: `derived waiting` (changes not on the server),
  `state problem` (what went wrong last), the `on appear` loop, `sync()`, `send(t)` and `pull()`.
  Screens call `app.sync()` and `app.pull()`.
- `app/model.twl`: `stored entity Todo` (kept in SQLite; `synced` and `deleted` drive the queue) and
  `TodoJson`, what the server sends and takes.
- `app/api.twl`: `fetchTodos`, `pushTodo`, `pushDelete`, through `http.client(base: env.apiBase)`.
- `app/screens/todos.twl`: `Todos`, the list: add, tap to tick, swipe to delete, pull to refresh. Every
  change writes the record at once and sets `synced = false`.
- `app/components/todo-row.twl`: `TodoRow`, one to-do with a "Waiting to sync" clock.
- `app/components/sync-bar.twl`: `SyncBar`, the offline, problem and syncing banners.
- `mocks/todos.json`: the server's answers in dev and tests. Tests cut the connection with
  `goOffline()`, bring it back with `goOnline()`, and let time pass with `wait(seconds)`.
- Never write to the server from a screen directly: change the record, and let `sync()` send it.
