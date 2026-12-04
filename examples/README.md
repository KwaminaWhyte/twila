# Examples: the target programs

These programs define what Kente v0 must accept **exactly as written**. They're the acceptance tests for the compiler: CI type-checks them from Phase 1, runs them headless from Phase 2 and on devices from Phase 3.

| File | Exercises |
|---|---|
| `counter.kn` | `app`, `state`, `view`, string interpolation, `if` in views, buttons |
| `todos.kn` | `type` with defaults, `stored state`, `derived`, bindings (`$`), `component` with `bind`, native recycled `List`, methods |
| `checkout.kn` | `use`, `enum` with payloads, typed errors (`!`, `try`, `catch`), `async` handlers, `match` in views, `screen` params, `start`, `back` |
| `notes.kn` | offline-first sync: `stored state` as a queue, `http.post` with `catch`, a retry loop in `on appear`, `if let` |
| `dodge.kn` | `game`, `canvas`, `on tick`, entities (`Sprite`), `Timer`, `input.tilt`, `Sound`, app-wide `stored state`, `go`, `replace`, mixing native screens with a game |

## To add in Phase 0

- [ ] `login.kn`: form validation, secure text field, focus handling
- [ ] `tabs.kn`: native tab bar with three screens
- [ ] `settings.kn`: toggles, pickers, theme switching, dark mode
- [ ] `gallery.kn`: image grid, image loading and caching, `background {}` thumbnails
- [ ] `chat.kn`: the benchmark app (message list, incoming message every second)
- [ ] `quiz.kn`: a casual game using only native views (no canvas)

Changing an example after Phase 0 means changing the language. Record why in `docs/08-decisions.md`.
