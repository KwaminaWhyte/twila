An offline-first Twila app, native on iPhone and Android from one codebase: a to-do
list that saves every change on the phone first and syncs with a server when it can.
With no connection it keeps working. Changes wait in a queue, the screen says so
(an offline banner, a count in the title, a clock on each waiting row), and they go
up by themselves when the connection is back, even after a restart. Pull down to
read the server's list again.

Built for patchy networks anywhere: a train through a tunnel, a basement, a cheap
data plan that runs out.

## How it syncs

- Each to-do is a `stored entity Todo` (SQLite on the phone). `synced` is false while
  the server hasn't seen its latest change, so the queue is just
  `Todo.filter { !it.synced }`. A delete keeps a tombstone (`deleted`) until the server
  hears about it.
- The app's `on appear` loop (`app/app.twl`) sends what's waiting every couple of
  seconds while online, oldest first, and backs off after a failure. Each send is a
  `PUT` of the whole to-do, which is safe to repeat if an answer gets lost.
- A 5xx or no answer keeps the change for later; a 4xx means the server won't take
  it, so the app says so and stops retrying it.
- Pulling keeps this phone's version of anything not yet sent, and takes the server's
  for the rest.

## Make it yours

- **Point it at your server**: `apiBase` in `twila.toml`; the calls are in `app/api.twl`.
  `mocks/todos.json` answers them in `twila dev` and `twila test`. Its `"request"` entries
  give two titles their own answers, so you can see the unhappy paths: add a to-do called
  "Test a server error" (a 503, three times, then it syncs) or "Test a refusal" (a 422).
- **Your data**: add fields to `Todo` in `app/model.twl` and to `TodoJson`, the shape the
  server sends. `twila check` keeps `stored.lock` so records saved on phones move over
  to the new fields.
- **Simpler writes**: for fire-and-forget writes, `api.post(path, json: x, queue: true)`
  queues and retries on its own; `http.queued()` says how many wait.
- Try it: `twila dev --web`, then `twila drive offline on` in another terminal; add a few
  to-dos, then `twila drive offline off` and watch them sync.
