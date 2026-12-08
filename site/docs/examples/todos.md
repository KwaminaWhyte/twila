---
title: "Example: Todos"
description: A to-do list kept on the phone, with a native recycled list, bindings, a derived count and a component.
---

# Todos

A to-do list. Type a task, tap **Add**, tick it off. The list is saved on the phone, so it's still there after the app restarts. The title bar counts what's left.

**Level:** start here. **File:** [`examples/todos.twl`](%GITHUB%/blob/main/examples/todos.twl)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/todos.webp" alt="Todos with three tasks, the first ticked and struck through, and 2 left under the title." width="390" height="389" loading="lazy"><figcaption>Three tasks, one done.</figcaption></figure>
</div>

## What you'll learn

- A `type` with default values.
- `stored state`, which is saved on the device and comes back on launch.
- `derived` values that update by themselves.
- Bindings with `$`, so a text field or checkbox can change your state.
- A native, recycled `List` with swipe to delete.
- Your own `component`, and a function on the app.

## Run it

From the repository root:

```sh
twila dev --web examples/todos.twl
twila test examples/todos.twl
```

The test prints:

```text
examples/todos.twl
  ✓ adding and finishing a task (0 ms)
✓ 1 passed
```

Add a few tasks and tick one off.

## Walk through the code

### A task is a type

<<< @/snippets/examples/todos/type.twl

`type Todo` names the data one task holds. Fields with `=` have a default, so `Todo(title: "Buy plantain")` is enough to make one: it gets a new `Id`, `done: false` and the time now. See [Types](/docs/types).

### The app's state

<<< @/snippets/examples/todos/state.twl

Three kinds of state, side by side:

- `stored state todos` is saved on the device after each change and restored on launch. The comment says so too.
- `state draft` is what's typed in the text field. It's only kept while the app runs.
- `derived left` is computed from `todos`. You never set it. When a task changes, `left` changes, and so does everything that shows it. `todos.count { !it.done }` counts the tasks where the block is true; `it` is each task.

See [State and stored state](/docs/state) and [Reactivity](/docs/reactivity).

### The input row

<<< @/snippets/examples/todos/input.twl

- `Screen(title:, subtitle:)` gives the page a native title bar. The subtitle shows `left`.
- `TextField("What needs doing?", text: $draft, grow: 1)`: the `$` passes a **binding**, so typing changes `draft`. `grow: 1` lets the field take the spare width.
- `Button("Add", enabled: ...)` is greyed out while the trimmed text is empty. Tapping it calls `add()`.

See [Bindings](/docs/bindings).

### The list

<<< @/snippets/examples/todos/list.twl

With nothing to show, a short hint takes the list's place. Otherwise `List($todos, swipeToDelete: true)` shows one row per task. Passing `$todos` (a binding) lets each row change its own task, and swiping a row removes it from `todos`. `{ $todo in ... }` names the binding for one row. A `List` is native and recycled: a `RecyclerView` on Android, a `UICollectionView` on iOS, reusing rows as you scroll. See [Lists](/docs/lists).

### Adding a task

<<< @/snippets/examples/todos/add.twl

A function inside the app can change its state. `todos.append(...)` adds a task; because `todos` is stored, that's saved too. Clearing `draft` empties the text field, since the field is bound to it.

### A component for one row

<<< @/snippets/examples/todos/row.twl

`component TodoRow(bind todo: Todo)` is a view of your own. `bind` means it gets a binding, not a copy: when the `Checkbox` changes `$todo.done`, it changes the task in the app's list. The text is struck through when the task is done. See [Your own views: components](/docs/views#your-own-views-components) and [Edit an item in a list](/docs/bindings#edit-an-item-in-a-list).

### The test

<<< @/snippets/examples/todos/test.twl

`enter(_, into:)` types into the field whose placeholder is "What needs doing?". Tapping the task's text ticks it, and the subtitle goes from "1 left" to "0 left".

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `type` with defaults | `Todo` | [Types](/docs/types) |
| `stored state` | `todos` | [State and stored state](/docs/state) |
| `derived` | `left` | [Reactivity](/docs/reactivity) |
| Bindings (`$`) | The text field, the list, the checkbox | [Bindings](/docs/bindings) |
| `List` with `swipeToDelete` | The tasks | [Lists](/docs/lists) |
| `component` with `bind` | `TodoRow` | [Views and layout](/docs/views#your-own-views-components) |
| Functions | `add()` | [Functions](/docs/functions) |
| Tests | `enter`, `tap`, `waitFor` | [Tests](/docs/tests) |

## Things to try

1. **Count the wrong thing.** Change `derived left = todos.count { !it.done }` to `todos.count { it.done }` and run the test. It fails right away, because a new task isn't done, so "1 left" never shows:

   ```text
   todos.twl
     ✗ adding and finishing a task
       "1 left" didn't show within 5 s
       the screen shows:
         App #1
           Todos #2 depth=1
             Screen #3 subtitle="0 left" title="Todos"
   ```

   (The output goes on to show the text field, the list and its one row.) Put the `!` back.
2. **Forget between launches.** Remove the word `stored` from `todos`. It still checks and its test still passes, but the list is no longer saved: on a phone, a restarted app starts empty. [Dev mode](/docs/dev-mode) explains why a hot reload doesn't show this.
3. **Add a field.** Give `Todo` a `note: String = ""` field. `twila check` still passes and so does the test: every `Todo(title: ...)` still works, because the new field has a default.

Next, [Checkout](/examples/checkout) talks to a server.

## Full source

<<< @/snippets/examples/full/todos.twl
