You are building the website and documentation site for **Twila**, a new programming language for native mobile apps and games. Build the whole thing: landing page, docs site, and everything needed to run and deploy it. Give me every file in full, ready to run with `npm install && npm run dev`.

# 1. What Twila is (use only these facts)

Twila is one language for native mobile apps and games. Beautiful to write, kind when you make mistakes, built for AI agents, and fast on a cheap Android phone.

- Code compiles ahead of time to native machine code. UI becomes real platform views (`TextView`, `RecyclerView` on Android; `UILabel`, `UIButton` on iPhone). No JavaScript, no virtual DOM, no WebView.
- Files use the `.twl` extension. The command line tool is `twila`.
- It's built for developers shipping apps in markets like Ghana, Nigeria and Kenya, where phones are cheap, RAM is tight and data is expensive. Also for AI agents building apps from a prompt, beginners who need errors that teach, and indie game makers who also need real app screens.
- "Twila" is a working name (after the woven cloth: apps and games woven from the same threads). It may change before the alpha, so put the name, tagline, GitHub URL and install command in ONE config file and read them everywhere. No hardcoded "Twila" strings in components.

Ranked principles (show these on the landing page):
1. **Truly native.** Real platform views, native machine code, platform conventions respected.
2. **Fast on cheap phones.** Every feature is measured on a low-end Android device before it ships.
3. **Reliable by default.** No null, no data races, no unhandled errors, no updates to dead screens.
4. **Errors that teach.** Every error says what happened, why, and exactly how to fix it.

Language highlights (for feature cards):
- `state`, `stored state` (saved on the device, survives a crash or kill mid-write), `derived` values that update on their own
- Reactivity worked out at compile time: a change updates only the views that read it
- Typed errors the compiler makes you handle (`try`, `catch`, `!`); no null (`?` optionals, `none`)
- `async`/`await` with tasks tied to their screen; `background { }` is the only way onto another thread, so data races are impossible
- Exhaustive `match` over enums with data
- Built-in `test` blocks that drive the app like a user (`tap`, `enter`, `waitFor`)
- Native lists that never show blank rows while scrolling
- Theming and dark mode built in
- Standard library: `http` (timeouts, retries, offline detection), typed `json`, SQLite `storage`, `files`, `time`, `money`
- AI-native: short spec that fits in a model's context, machine-readable errors (`twila check --json`), `twila drive` lets an agent see and use the running app

# 2. Status: be honest on every page

Works today (Android first):
- `twila check`, `twila fmt`, `twila test`, `twila explain <code>`, `twila doctor`
- `twila dev --web app.twl` (browser preview, edits show on save, state kept) and `twila dev --android app.twl` (phone or emulator, hot reload)
- `twila run --headless`, `twila drive` (drive a running app like a user)
- `twila build android app.twl [--aab]` (release APK per ABI, with a size report)
- `twila mock-server mocks.json`, `twila crashes`

Not built yet (label these "Coming later" with a badge; short pages only, no invented details):
- iOS (`twila build ios`)
- Games (`game` construct, canvas, audio)
- Native modules (`extern module`)
- Editor support (language server, VS Code extension)
- `twila mcp`, `twila new`, `twila bench`, install script and Homebrew

There is no public release yet. The primary button says "Read the docs" and a secondary says "Star on GitHub". Show the install command as "Coming with the alpha" until the config file sets a real one.

**No benchmark claims.** Show the targets below as "Goals", clearly labelled, with "Results will be published with the alpha, with methods and raw data." Never write "X times faster than".

| Metric | Goal |
|---|---|
| Time to content, Pixel 8a | 70 ms or less |
| Time to content, iPhone | 90 ms or less |
| Chat app size, Android / iPhone | 12 MB / 15 MB or less |
| Memory after 60 s, Pixel | 110 MB or less |
| Blank rows while scrolling | zero, always |

# 3. Twila code: never invent syntax

You don't know this language. Every Twila code sample on the site must be copied from the samples below, or be a short excerpt of one. Don't write new Twila code, don't "improve" these, don't mix in Swift, Kotlin or JavaScript syntax. Put each sample in its own file under `docs/snippets/*.twl` and include it with VitePress's `<<< @/snippets/file.twl` so I can replace them later, and mark any page that needs a sample you don't have with `<!-- TODO: Twila sample needed: <what it shows> -->`.

**counter.twl** (hero sample)
```twl
app Counter {
  state count = 0

  view {
    Column(gap: 16, align: .center) {
      Text("Tapped {count} times", style: .title)
      Button("Tap me") { count += 1 }
    }
  }
}
```

**todos.twl** (stored state, bindings, native list, derived values, a test)
```twl
// Offline-first to-do list: stored state, bindings, a native recycled list, derived values.

type Todo {
  id: Id = Id.new()
  title: String
  done: Bool = false
  created: Date = Date.now()
}

app Todos {
  stored state todos: List<Todo> = []   // saved on the device, restored on launch
  state draft = ""
  derived left = todos.count { !it.done }

  view {
    Screen(title: "Todos", subtitle: "{left} left") {
      Row(gap: 8, padding: 16) {
        TextField("What needs doing?", text: $draft, grow: 1)
        Button("Add", enabled: !draft.trim().isEmpty) { add() }
      }

      if todos.isEmpty {
        Text("Nothing yet. Add your first task above.", style: .muted, padding: 32)
      } else {
        List($todos, swipeToDelete: true) { $todo in
          TodoRow($todo)
        }
      }
    }
  }

  fn add() {
    todos.append(Todo(title: draft.trim()))
    draft = ""
  }
}

component TodoRow(bind todo: Todo) {
  view {
    Row(gap: 12, padding: 12) {
      Checkbox(checked: $todo.done)
      Text(todo.title, strike: todo.done)
    }
  }
}

test "adding and finishing a task" {
  let todos = launch(Todos())
  todos.enter("Buy plantain", into: "What needs doing?")
  todos.tap("Add")
  todos.waitFor(text: "1 left")
  todos.tap("Buy plantain")
  todos.waitFor(text: "0 left")
}
```

**checkout.twl** (networking, typed errors, enums driving UI)
```twl
use http
use money

type Product {
  id: Id
  name: String
  price: Money
}

type PayRequest {
  items: List<Id>
  total: Money
}

type Receipt {
  id: String
  total: Money
}

enum PayStatus {
  idle
  paying
  paid(receipt: Receipt)
  failed(message: String)
}

fn pay(cart: List<Product>) async -> Receipt ! HttpError {
  let request = PayRequest(items: cart.map(.id), total: cart.sum(.price))
  let res = try await http.post("https://api.example.com/pay", json: request)
  try res.json<Receipt>()
}

screen Checkout(cart: List<Product>) {
  state status: PayStatus = .idle
  derived total = cart.sum(.price)

  view {
    Screen(title: "Checkout") {
      List(cart) { item in
        Row(padding: 12) {
          Text(item.name)
          Spacer()
          Text(item.price.format())
        }
      }

      Divider()

      Row(padding: 16) {
        Text("Total", style: .headline)
        Spacer()
        Text(total.format(), style: .headline)
      }

      match status {
        .idle => Button("Pay {total.format()} with MoMo", style: .primary) { await submit() }
        .paying => Spinner(label: "Approve the payment on your phone…")
        .paid(receipt) => Column(gap: 8, align: .center) {
          Icon("checkmark.circle", color: .success, size: 48)
          Text("Paid ✓  Receipt {receipt.id}")
          Button("Done") { back }
        }
        .failed(message) => Banner(message, kind: .error) {
          Button("Try again") { await submit() }
        }
      }
    }
  }

  fn submit() async {
    status = .paying
    let receipt = await pay(cart) catch e {
      status = .failed(message: e.message)
      return
    }
    status = .paid(receipt: receipt)
  }
}
```

**An error message** (for the "Errors that teach" section; show it in a terminal-style block, exactly as written)
```
error[E0204]: `count` is a number, but this adds text to it

   ┌─ counter.twl:7:16
   │
 3 │   state count = 0
   │         ───── `count` is an Int (declared here)
   ·
 7 │       count += "1"
   │                ─── this is a String
   │
help: remove the quotes to add the number 1
   │
 7 │       count += 1
   │
   = more: twila explain E0204
```

Syntax highlighting: write a small TextMate grammar for `twl` and register it with VitePress's Shiki config. Keywords: `app screen component game test type enum entity interface theme fn let var state stored derived view on use pub extern if else match for in while break continue return try catch async await background go replace back fail true false none it self`. Also highlight strings with `{interpolation}`, `//` comments, numbers, `.enumCase` members, `$binding` names, and capitalised type and view names.

# 4. Look and structure

Model the structure and feel on elysiajs.com (landing page) and elysiajs.com/table-of-content (docs index): a VitePress site with a custom landing page, generous spacing, alternating text and code blocks, a card-grid docs index, a left sidebar, a right "On this page" outline, and previous/next page cards. Take only the layout ideas. Don't copy Elysia's text, mascot, artwork, logos or colours.

Visual identity, Twila's own:
- Inspired by twila cloth: woven strips, bold geometric bands. Use a subtle woven-strip pattern (pure CSS or inline SVG, no images to download) as a hero background and as thin dividers between sections.
- Palette from the cloth: gold `#F2B705`, green `#1E7B4A`, red `#C1272D`, near-black `#121212`, warm off-white `#FAF7F0`. Gold is the main accent. Check that text contrast meets WCAG AA in both light and dark mode.
- Light and dark mode with a toggle (VitePress appearance switch). Dark code blocks in both modes.
- Typography: a clean sans for text (Inter or system UI), a monospace for code (JetBrains Mono or system mono), self-hosted or system fonts, no tracking scripts.
- A simple wordmark logo as inline SVG (the word plus a small woven-square mark). Keep it easy to swap.
- Motion: restrained. Fade and slide sections in on scroll, respect `prefers-reduced-motion`.
- Mobile-first and fully responsive; the docs sidebar collapses into a menu on phones.
- No em dashes or en dashes anywhere in the copy. Use commas, colons, semicolons or hyphens instead. Plain, friendly, short sentences; no hype words like "revolutionary", "blazing" or "seamless".

## Landing page sections (in order)
1. **Top bar:** logo, Docs, Examples, Blog (placeholder), GitHub icon, search, appearance toggle. A thin announcement bar: "Twila is in early development. Follow along on GitHub."
2. **Hero:** headline "Native apps, woven in one language" (or a better short line in the same spirit), a one-line subtitle from section 1, the two buttons, and the counter sample beside it in a code window. Below the code, a small caption: "Becomes a real TextView and Button on Android. No JavaScript, no WebView."
3. **Principles:** the four ranked principles as cards.
4. **"Write it once, it's native":** the todos sample with a tabbed code window (tabs: `todos.twl`, `test`), plus four feature cards: Stored state, Native lists, Bindings, Tests that tap.
5. **"Errors that teach":** the error message block, with a short paragraph: every error says what happened, why, and how to fix it, with a fix the editor can apply.
6. **"Failures you can't forget":** the checkout sample, with notes calling out `! HttpError`, `catch`, and the exhaustive `match`.
7. **"Built for AI agents":** three cards: a spec that fits in context, machine-readable errors (`twila check --json`), `twila drive` to see and use the running app. Mention an `llms.txt`.
8. **"Built for cheap phones":** the Goals table from section 2, labelled as goals.
9. **Status:** two columns, "Works today" and "Coming later", from section 2.
10. **Closing call to action** and a footer: docs links, GitHub, "Made in Ghana" line, licence placeholder.

## Docs index page (`/docs/`, like Elysia's table of contents)
An intro paragraph, then card grids (title plus one-line description each), grouped as:
- **Start here:** Introduction, Quick start, Key ideas
- **The language:** Basics, Types, Enums, Optionals, Match, Functions, Errors, Async and threads, Interfaces and generics, Entities, Modules
- **Building UI:** Views and layout, Built-in views, Bindings, Lists, Navigation and screens, Theming and dark mode, Reactivity
- **Data and network:** State and stored state, HTTP and JSON, Storage and files, Time and money
- **Testing and tools:** Tests, The `twila` CLI, Dev mode and hot reload, Driving an app (`twila drive`), Crash reports, Error index
- **Shipping:** Building for Android, Building for iOS (Coming later)
- **Coming later:** Games, Native modules, Editor support
- **For AI agents:** llms.txt, Using Twila with an agent
- **Community:** GitHub, Contributing

## Docs pages
- Create every page in the sidebar above as a Markdown file with front matter, a short intro, its headings, and only content you can support from this prompt. Where you don't have facts, write `<!-- TODO: fill from docs/02-language.md §N -->` instead of guessing. I'll fill them from the spec.
- Each page: "Edit this page on GitHub" link (from config), last-updated date, previous/next cards.
- An **Error index** page that lists error codes as a table (code, title, link); seed it with E0204 and leave a TODO for the rest.
- Local search (VitePress built-in `local` provider, no external service).
- `public/llms.txt` describing the site and linking to every docs page as Markdown.

# 5. Technical requirements
- VitePress (latest), TypeScript for any custom theme code, Vue single-file components for landing page sections.
- Folder: everything lives in `site/` with its own `package.json`, so it never touches the compiler's build.
- No analytics, cookies, trackers or third-party scripts. No external images or fonts loaded from CDNs.
- Lighthouse 95+ for performance, accessibility, best practices and SEO on the landing page. Semantic HTML, alt text, visible focus rings, keyboard-friendly tabs.
- Open Graph and Twitter meta tags, a generated SVG favicon, `sitemap` via VitePress config.
- Deploy: static output in `site/.vitepress/dist`. Add a short `site/README.md` with dev, build and preview commands and how to deploy to Cloudflare Pages or Netlify.

# 6. What to give me
1. The full file tree.
2. Every file, complete, no "..." or "rest stays the same".
3. A list of every TODO you left, grouped by page, so I know what to fill in.
4. Anything in this brief you had to assume, in one short list.
