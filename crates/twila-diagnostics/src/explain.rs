//! Long-form explanations for `twila explain <code>`.

pub struct Entry {
    pub code: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub const ENTRIES: &[Entry] = &[
    Entry {
        code: "W0701",
        title: "a screen reader can't say what a tappable component does",
        body: "\
A component with `on tap` is one button to VoiceOver and TalkBack, and
they read the words inside it as its name. With only icons inside, there
are no words: they say \"button\" and nothing more, and someone who
can't see the screen can't tell what it does.

Give it words with `says:`, on its view or where it's used.

Wrong:

    component Trash {
      view {
        Icon(\"trash\")
      }
      on tap { remove() }
    }

Right:

    component Trash {
      view {
        Icon(\"trash\", says: \"Delete\")
      }
      on tap { remove() }
    }

or, where it's used: `Trash(says: \"Delete card\")`. A test can check what
a screen reader says with `app.spoken()`.

This is a warning: the app still runs.",
    },
    Entry {
        code: "W0702",
        title: "theme colors too close for text to be read",
        body: "\
Text needs a contrast of at least 4.5:1 against what's behind it (WCAG
AA) to be read in sunlight, on a dim screen, or with low vision. The
check compares the theme's text colors with the colors they sit on, in
light and dark mode: `text` and `muted` on `background` and `surface`,
`onPrimary` on `primary` (a primary button), `danger` on `background`. A
color the theme doesn't set is the phones' own.

Wrong:

    theme {
      color muted = #B0B0B0         // 2.1:1 on white
    }

Right:

    theme {
      color muted = #767676         // 4.5:1 on white
    }

The fix moves the text color toward black or white just far enough. A
value for both modes is `light / dark`: `color muted = #6B6A66 / #A8A6A0`.

This is a warning: the app still runs.",
    },
    Entry {
        code: "E0101",
        title: "there's no view with that name",
        body: "\
A capitalized call in a `view` is a view: a built-in one like `Text` or
`Button`, or a `component` you declared. This one is neither, usually
because of a typo.

Wrong:

    Buton(\"Save\") { save() }

Right:

    Button(\"Save\") { save() }

A name from another framework gets Twila's: `VStack` is `Column`,
`HStack` is `Row`, `ZStack` is `Stack`, `FlatList` and `LazyColumn` are
`List`, `ProgressView` is `Spinner`, `ForEach` is a `for` loop.

The built-in views are listed in docs/02 §12. To make your own:

    component Badge(label: String) {
      view {
        Text(label, style: .caption)
      }
    }",
    },
    Entry {
        code: "E0102",
        title: "there's nothing with that name here",
        body: "\
A name has to be declared before Twila knows what it means: with `let` or
`var` earlier in the block, as a parameter, as `state`, `derived` or `fn` in
the same app/screen/component/game, at the top of the file, or by `use`.

Wrong:

    state count = 0
    Button(\"Tap me\") { cout += 1 }

Right:

    state count = 0
    Button(\"Tap me\") { count += 1 }

Names from other languages get Twila's: `print` is `log`, `nil` and
`null` are `none`, `navigate(...)` is `go Screen(...)`, `pop()` is `back`,
`max(a, b)` is `a.max(b)`.

A `pub` name from another file of the app needs a `use` naming it:
`use \"./api\" { api }`. When another file has it, the error says which,
and `twila fix` adds the `use`.

`app.name` reads state declared on the `app`, so the name has to exist
there. Some names only exist in one place: `input` inside a `game`,
`launch` inside a `test`.",
    },
    Entry {
        code: "E0103",
        title: "that isn't a type",
        body: "\
After `:` and in `List<...>`, Twila expects a type: a built-in one like
`Int`, `String` or `Date`, or one you declared with `type`, `entity`,
`enum` or `interface`.

Wrong:

    created: Dat
    fn load() async -> String ! HttpError   // without `use http`

Right:

    created: Date

    use http
    fn load() async -> String ! HttpError

Types from the standard library come in with `use`: `use http` brings
`HttpError`, `use money` brings `GHS` and the other currencies.",
    },
    Entry {
        code: "E0104",
        title: "a name is declared twice",
        body: "\
In one file, and inside one app, screen, component, game or type, each
name means one thing. Two declarations with the same name would make every
use of it ambiguous.

Wrong:

    state count = 0
    state count = 1

Right:

    state count = 0
    state total = 1

A `let` inside a block may reuse a name from outside it: the inner one
hides the outer one until the block ends.

The app can't share a name with a screen it imports either: with a
screen `Onboarding`, call the app `OnboardingApp`.",
    },
    Entry {
        code: "E0105",
        title: "`it` or `self` used where it has no value",
        body: "\
`it` is the value passed to a `{ }` block that doesn't name it:

    todos.filter { it.done }

It only works inside such a block, and not when the block names its value:

Wrong:

    todos.map { todo in it.title }

Right:

    todos.map { todo in todo.title }
    todos.map { it.title }

`self` is the value a method was called on, so it only works inside a `fn`
declared in a `type` or `entity`. In an app, screen, component or game,
use state and parameters by name.",
    },
    Entry {
        code: "E0106",
        title: "that isn't a screen",
        body: "\
`go`, `replace`, `back to` and `start` move between screens, so they need
the name of a `screen` (or a `game`, which is a screen too).

Wrong:

    Button(\"Pay\") { go Chekout }
    Button(\"Open\") { go Badge }      // Badge is a component

Right:

    Button(\"Pay\") { go Checkout }

To show a component, put it in a `view`. To show it over the current
screen, use a `Sheet`.",
    },
    Entry {
        code: "E0107",
        title: "an event this declaration doesn't have",
        body: "\
`on ...` handles lifecycle events. Which ones exist depends on where it is:

    app:         appear, disappear, resume, background, open(link), crash(report)
    screen:      appear, disappear, resume, background
    component:   appear, disappear, tap, doubleTap, longPress, swipe(dir),
                 drag(d), dragEnd(d), pinch(p), pinchEnd(p), rotate(r), rotateEnd(r)
    game:        appear, disappear, resume, background, tick(dt)

`tick` passes the seconds since the last tick, so it needs a name:

Wrong:

    on apear { load() }
    on tick { frames += 1 }

Right:

    on appear { load() }
    on tick(dt) { frames += 1 }

Any of them can have `on change(...)`: it names the values it watches,
plain, without `$` or labels, and runs when one is different after an
event.

Wrong:

    on change($query) { search() }

Right:

    on change(query) { search() }",
    },
    Entry {
        code: "E0108",
        title: "a declaration in the wrong place",
        body: "\
Some declarations only make sense in one kind of block:

- `start Screen` picks the first screen, so only the `app` has one, and an
  app with `start` doesn't also have a `view`.
- `canvas(...)` sizes a game's drawing area, so only a `game` has one.
- `bind` parameters pass a two-way binding, so only a `component` takes them.
- `var` and `let` fields are for an `entity`. A `type` is a value: its
  fields are written once, and you change a copy.
- An `enum` has cases; a `type` has fields.

Wrong:

    type Todo {
      var title: String
    }

Right:

    type Todo {
      title: String
    }",
    },
    Entry {
        code: "E0109",
        title: "a misspelled keyword",
        body: "\
A word that's one letter off a keyword, in a place where only that keyword
fits, is almost always a typo.

Wrong:

    mtch status {
      .idle => \"Idle\"
    }

Right:

    match status {
      .idle => \"Idle\"
    }

`twila explain E0126` lists the keywords.",
    },
    Entry {
        code: "E0130",
        title: "nested too deeply",
        body: "\
Twila stops reading a file when brackets, blocks or expressions are nested
more than about 250 levels deep, so the compiler can't run out of stack.
Real code never gets close; this usually means generated code, or a stray
run of `(` or `{`.

Wrong:

    let x = ((((((((((((((((( ... 1 ... )))))))))))))))))

Right: give the inner parts names.

    let inner = compute()
    let x = inner * 2",
    },
    Entry {
        code: "E0132",
        title: "a theme text token names a font the app doesn't have",
        body: "\
In a theme, a `text` token is a size, then words: a weight (`regular`,
`medium`, `semibold`, `bold`), `italic`, and the name of a font file in
the app's `assets` folder, beside its `.twl` files. Any other word is read
as a font, so a misspelled weight is a font that isn't there.

Wrong:

    theme {
      text title = 28 bodl
    }

Right:

    theme {
      text title = 28 bold
      text brand = 30 bold Fraunces   // assets/Fraunces.ttf or .otf
    }

A token takes one font. A font file has one face: ask for `bold` or
`italic` and phones make it bold or slanted. For a real bold face, add
its own file and make a token for it:

    text brand     = 30 Fraunces
    text brandBold = 30 FrauncesBold",
    },
    Entry {
        code: "E0131",
        title: "a text pattern's `{ }` needs a name",
        body: "\
In a `match` on text, a pattern can take part of the text: each `{name}`
takes what's there, as a new `String`. Between two names there has to be
some text, or Twila can't tell where one ends and the next starts.

Wrong:

    match link.path {
      \"card/{path.count}\" => ...
      \"{first}{last}\" => ...
    }

Right:

    match link.path {
      \"card/{last4}\" => showCard(last4)
      \"pay/{who}/{amount}\" => pay(who, amount)
      _ => {}
    }",
    },
    Entry {
        code: "E0133",
        title: "`secure` state must also be `stored`",
        body: "\
`secure stored state` is kept in the phone's Keychain (iOS) or encrypted
with the Keystore (Android), for tokens and PINs. Only stored state is kept
between launches, so `secure` goes with `stored state`; plain `state`
lives in memory and is gone when the app closes.

Wrong:

    secure state token: String? = none

Right:

    secure stored state token: String? = none",
    },
    Entry {
        code: "E0134",
        title: "Twila says this another way",
        body: "\
This is how another language writes it. Twila has one way to say each
thing, and the error says which; most have a fix (`twila fix`).

    Swift, JavaScript, Kotlin       Twila
    func / function / fun / def     fn
    const / val                     let
    let mut                         var
    class / struct                  type
    import http                     use http
    c ? a : b                       if c { a } else { b }
    count++                         count += 1
    a and b, a or b, not a          a && b, a || b, !a
    a === b, a !== b                a == b, a != b
    elif                            else if
    switch / when                   match value { 0 => a ... _ => b }
    case .idle:  /  .idle ->        .idle =>
    default: / else ->              _ =>
    enum S { case a; b, c }         one case per line: a, b, c
    guard let x = y else { ... }    if let x = y { ... }
    value!                          if let x = value { ... }, or value ?? fallback
    for (i, x) in items             for i, x in items
    for (var i = 0; i < n; i++)     for i in 0..<n
    new User(...)                   User(...)
    f\"Hi {name}\"                    \"Hi {name}\"
    (x) => x * 2, { x -> x * 2 }    { x in x * 2 }
    { $0 > 1 }                      { it > 1 }
    fn f(): Int / throws            fn f() -> Int ! SomeError
    try { ... } catch (e) { ... }   call() catch e { ... }
    [Int], string[], [K: V]         List<Int>, List<String>, Map<K, V>
    let [a, b] = pair               let a = pair[0], each on its own line
    color: #FF0000                  color brand = #FF0000 in theme { }, then .brand
    raise MyError()                 throw MyError() (in a fn marked `! MyError`)

Wrong:

    let label = count > 0 ? \"some\" : \"none\"
    count++

Right:

    let label = if count > 0 { \"some\" } else { \"none\" }
    count += 1

Names from other frameworks (`VStack`, `onClick:`, `items.length`,
`print`) are E0101, E0202, E0203 and E0102, which name Twila's word the
same way.",
    },
    Entry {
        code: "E0201",
        title: "this value has the wrong type",
        body: "\
Every value has a type: `Int`, `String`, `Todo`, `List<Todo>`. A value
has to match the type the place it goes into expects: a parameter, a field,
a variable declared with a type, or a function's result.

Wrong:

    fn greet(name: String) -> String { \"Hello {name}\" }
    greet(30)

Right:

    greet(\"{30}\")

Numbers don't change type on their own: an `Int` becomes a `Float` with
`.toFloat()`, and a `Float` becomes an `Int` with `.round()`, `.floor()`
or `.ceil()`.",
    },
    Entry {
        code: "E0202",
        title: "the arguments don't match",
        body: "\
A call has to give every argument that has no default, use the names the
function declares, and give each one once. Only the first argument may go
without a name; the rest are written `name: value`.

Wrong:

    add(1, 2)
    Text(\"Milk\", strik: true)
    Button(\"Save\")

Right:

    add(1, b: 2)
    Text(\"Milk\", strike: true)
    Button(\"Save\") { save() }

A `{ }` block right after a call is its last function argument, like a
button's action.

Arguments from other frameworks get Twila's name: `onClick:` is the
`{ }` block, `spacing:` is `gap:`, `foregroundColor:` is `color:`,
`font:` is `style:`, `disabled: true` is `enabled: false`, and
`Image(url: x)` is `Image(x)`.",
    },
    Entry {
        code: "E0203",
        title: "that value has no such field or method",
        body: "\
`value.name` reads a field or calls a method of the value's type. The type
doesn't have one with this name, usually because of a typo.

Wrong:

    type Todo { title: String }
    todo.titel

Right:

    todo.title

Names from other languages get Twila's: `length` and `size` are
`count`, `push` is `append`, `forEach` is a `for` loop, `replace` is
`replacing`, `toString()` is `\"{x}\"`.

A view has no modifiers after it: its options go in its `( )`.
`Text(\"Hi\").font(.title)` is `Text(\"Hi\", style: .title)`, and
`.padding(16)` is `padding: 16`.

A screen, component or type of your own named like a built-in (`Photos`,
`Share`, `Haptics`) hides it in that file, so `Photos.pick` looks for
`pick` on yours. Rename yours, like `PhotosScreen`.

Built-in types list their fields and methods in docs/02.",
    },
    Entry {
        code: "E0204",
        title: "this operator doesn't work on these types",
        body: "\
`+ - * / %` work on two numbers of the same type, and `+` also joins two
pieces of text. `Money` adds to `Money` and multiplies by a number.
`< <= > >=` compare numbers, text, money and dates. `==` compares two
values of the same type.

Wrong:

    state count = 0
    count += \"1\"

Right:

    count += 1

To put a number into text, use `\"{count} items\"`.

`&&` and `||` take `true` or `false` on both sides. For a fallback when a
value is `none`, write `??`: `name ?? \"Guest\"`, not `name || \"Guest\"`.

`min()` and `max()` on a list put its items in order the way `<` does, so
a list of records needs a field to compare: `txns.max(by: .amount)`.",
    },
    Entry {
        code: "E0205",
        title: "Twila can't work out the type",
        body: "\
Twila works out most types from the value, but some values don't say:
an empty list `[]`, an empty map `[:]`, `none`, or a value that depends on
itself. Write the type where the value is declared.

Wrong:

    let names = []

Right:

    let names: List<String> = []",
    },
    Entry {
        code: "E0206",
        title: "this might be `none`",
        body: "\
A type ending in `?` might hold `none` instead of a value. Before using
it as a value, say what happens when it's `none`.

Wrong:

    fn greeting(email: String?) -> String {
      email
    }

Right:

    fn greeting(email: String?) -> String {
      email ?? \"no email\"
    }

`?.` reads a field only if there's a value (`user?.name`), and
`if let e = email { ... }` runs only when there is one. `none` only fits a
type with `?`.",
    },
    Entry {
        code: "E0207",
        title: "this can't be called or indexed",
        body: "\
`name(...)` calls a function, a view, or makes a value of a type. `x[i]`
reads from a list or a map. This value is neither.

Wrong:

    let count = 5
    count()

Right:

    let next = count + 1

An `enum` isn't made with `( )`: use one of its cases, like `Status.idle`.

An `extern component` is shown through its `fn init(...)`: declare one with
the parameters the native view takes.",
    },
    Entry {
        code: "E0208",
        title: "this can't be changed",
        body: "\
Only some things can change: `var` variables, `state`, `bind` parameters,
`var` fields of an `entity`, and fields of any of those. `let` values,
parameters, and `derived` values can't.

Wrong:

    let total = 0
    total = 10

Right:

    var total = 0
    total = 10

A `derived` value is worked out from other state: change that state
instead. A method of a `type` can't change its fields; return a changed copy
with `.with(name: ...)`.",
    },
    Entry {
        code: "E0209",
        title: "this `match` doesn't handle every case",
        body: "\
A `match` must handle every possible value, so adding a case to an enum
shows you every place that needs updating.

Wrong:

    enum Status { idle  loading  failed(message: String) }

    match status {
      .idle => \"Ready\"
    }

Right:

    match status {
      .idle => \"Ready\"
      .loading => \"Loading...\"
      .failed(message) => message
    }

`_ => ...` handles everything not listed; use it sparingly, since it also
hides cases added later. A `match` on numbers or text always needs a `_`.",
    },
    Entry {
        code: "E0210",
        title: "that case doesn't exist",
        body: "\
`.name` in a pattern or where an enum is expected has to be one of the
enum's cases, and a case's values have to use the names it declares.

Wrong:

    enum Status { idle  loading }
    match status {
      .lodaing => \"Loading\"
    }

Right:

    match status {
      .loading => \"Loading\"
    }

Only enums have cases. Theme tokens like `style: .title` are the exception:
any name is allowed there.",
    },
    Entry {
        code: "E0211",
        title: "this type doesn't have what the interface needs",
        body: "\
`type Product: Priced` promises that `Product` has every field and method
`Priced` lists, with the same types. Generic functions like
`fn total<T: Priced>(...)` only accept types that have them.

Wrong:

    interface Priced { price: Float }
    type Product: Priced { name: String }

Right:

    type Product: Priced {
      name: String
      price: Float
    }",
    },
    Entry {
        code: "E0212",
        title: "this should give a value but doesn't",
        body: "\
A function with `-> Type` gives a value: the last expression of its body,
or `return value`. An `if` used as a value needs an `else`.

Wrong:

    fn double(n: Int) -> Int {
      let result = n * 2
    }

Right:

    fn double(n: Int) -> Int {
      n * 2
    }",
    },
    Entry {
        code: "E0213",
        title: "`secure stored state` keeps plain data",
        body: "\
`secure stored state` is saved in the phone's Keychain or Keystore, which
keep small secrets: text, numbers, records, enums and lists of them. An
entity, a function or a view can't be saved there. Keep the value you need
(the token itself, or the entity's id) instead.

Wrong:

    entity Session { token: String }

    app Bank {
      secure stored state session: Session? = none
    }

Right:

    app Bank {
      secure stored state token: String? = none
    }",
    },
    Entry {
        code: "E0214",
        title: "a `stored entity` needs an `id: Id` that never changes",
        body: "\
Each record of a `stored entity` is kept on the phone under its `id`, and
`Payee.get(id)` finds it again. The field is called `id`, its type is
`Id`, and it can't be a `var`: a record that changed its id would be a
different record. `Id.new()` gives each new record its own; `Id(\"...\")`
keeps an id that came from a server.

Wrong:

    stored entity Payee {
      var name: String
    }

Right:

    stored entity Payee {
      id: Id = Id.new()
      var name: String
    }",
    },
    Entry {
        code: "E0215",
        title: "a stored record keeps plain data",
        body: "\
The records of a `stored entity` are saved on the phone, so their fields
hold what can be saved: text, numbers, dates, ids, enums, records and
lists of them. Another entity, a function or a view can't be saved; keep
the other entity's id instead, and find it with `Other.get(id)`.

Wrong:

    stored entity Payee {
      id: Id = Id.new()
      var account: Account   // an entity
    }

Right:

    stored entity Payee {
      id: Id = Id.new()
      var account: Id
    }",
    },
    Entry {
        code: "E0216",
        title: "`indexed` is for a simple field of a `stored entity`",
        body: "\
`indexed` puts a field in a column of its stored entity's table, so a
query that compares it (`Payee.filter { it.name == q }`) is answered by
SQLite without reading every record. Only a `stored entity` has a table,
and a column holds one simple value: text, a number, `Bool`, `Id`, `Date`,
`Duration` or an `enum` case without values (each maybe `none`). `was`
also belongs to a stored entity: it names a field's old name in the
records already kept.

Wrong:

    type Payee {
      indexed name: String
    }

Right:

    stored entity Payee {
      id: Id = Id.new()
      indexed var name: String
    }",
    },
    Entry {
        code: "E0217",
        title: "records kept on phones can't follow this change",
        body: "\
`stored.lock`, beside the app, says what the stored entities looked like
when `twila check` last passed: what phones keep. When a field changes,
the records already kept move over by themselves if they can: a removed
field goes, a renamed one (`was oldName`) keeps its values, and a new one
takes its default. These can't:

- a new field with no default that isn't optional: old records have no
  value for it
- a field whose type changed: old values don't fit (making it optional,
  `T` to `T?`, is fine)

Wrong (the lock has `limit: Int`):

    stored entity Card {
      id: Id = Id.new()
      var nickname: String
      var limit: Float
    }

Right:

    stored entity Card {
      id: Id = Id.new()
      var nickname: String = \"\"
      var limit: Int
    }

Commit `stored.lock` with the app, so the check knows what phones have.",
    },
    Entry {
        code: "E0220",
        title: "twila.toml has no such key in `[env]`",
        body: "\
`env.name` reads a value from the `[env]` tables in the twila.toml beside
the app. Each environment (dev, staging, production) can give its own
value; `twila dev`, `run` and `test` use dev, and `twila build` uses
production unless `--env staging` says. Twila checks every `env.name`
against the keys there, with the type the value has.

Wrong:

    use env

    let api = http.client(base: env.apiBse)

Right:

    use env

    let api = http.client(base: env.apiBase)

with, in twila.toml:

    [env]
    apiBase = \"https://api.example.com\"

    [env.staging]
    apiBase = \"https://staging.example.com\"

A secret (an API key) goes under `[secrets]`, naming the environment
variable the build reads it from: `mapsKey = \"RIDGE_MAPS_KEY\"`.",
    },
    Entry {
        code: "E0221",
        title: "twila.toml has no such sign-in provider",
        body: "\
`Auth.signIn(\"google\")` signs the person in with a provider that a
`[auth.<name>]` table in the twila.toml beside the app sets up: its client
id, and for providers other than Google and Apple, its `issuer`. Twila
checks each provider named in quotes against those tables.

Wrong:

    let who = await Auth.signIn(\"gogle\") catch { return }

Right:

    let who = await Auth.signIn(\"google\") catch { return }

with, in twila.toml:

    [app]
    scheme = \"ridge\"          # sign-in comes back to ridge:/auth

    [auth.google]
    client = \"1234-abcd.apps.googleusercontent.com\"

    [auth.apple]                # an iPhone needs nothing more

    [auth.ridge]                # any OpenID Connect provider
    issuer = \"https://login.ridge.example\"
    client = \"ridge-app\"",
    },
    Entry {
        code: "E0231",
        title: "a package is imported in quotes, naming what you use",
        body: "\
`use name` is for the standard library (`use http`, `use money`). A
package is imported like a file, in quotes, with the names you use from
it: `\"charts\"` reads the package's `lib.twl`, and `\"charts/bars\"` its
`bars.twl`. Only what the package marks `pub` can be named.

Wrong:

    use charts

Right:

    use \"charts\" { Sparkline, BarChart }

`twila add charts` puts the package in twila.toml and twila.lock.",
    },
    Entry {
        code: "E0232",
        title: "a package isn't installed",
        body: "\
twila.toml's `[dependencies]` asks for the package, but twila.lock doesn't
have it yet: someone added the line by hand, or the lock wasn't
committed. Or the package is installed and has no file of that name.

Fix: run

    twila install

It fetches every package twila.toml asks for, picks one version of each,
and writes twila.lock. Commit twila.lock with the app, so every computer
builds with the same versions. `twila add charts` adds a package and
installs it in one go.

`\"charts\"` reads the package's `lib.twl`; `\"charts/bars\"` reads its
`bars.twl`.",
    },
    Entry {
        code: "E0233",
        title: "no version of a package fits everything that uses it",
        body: "\
A program has one version of each package. When the app and its
packages ask for versions of one package that don't overlap, there's no
version to pick:

    your app wants spark ^2
    charts 1.2.0 wants spark ^1.0
    spark has 2.1.0, 1.4.0, 1.0.0

Fix: ask for a version everyone takes (`twila add spark@^1.4.0`), or a
version of `charts` that takes spark 2 (`twila add charts@^2`). Two
packages that want one package from different places (a git repository
and a folder) conflict too: make them name the same place.

twila.toml and twila.lock don't change when `twila add` fails.",
    },
    Entry {
        code: "E0234",
        title: "an over-the-air update can't change native code",
        body: "\
An over-the-air update (`twila publish-update`) changes only the app's
program and assets. The App Store and Google Play allow that; native
code, permissions, link schemes and the libraries built in need a new
version through the stores. Each release build records what it was made
with, and an update that differs from the build it's for is refused:

    error[E0234]: this update changes what only a store build can
      file native/ios/Wallet.swift 3f2a91c0
      permission camera To scan a QR code to pay

Fix: ship the change as a new version (raise `version` in twila.toml and
run `twila build ios` and `twila build android`), or undo it. Apps check
too: one whose native code differs from the update's refuses it.",
    },
    Entry {
        code: "E0235",
        title: "the update signing key is missing or wrong",
        body: "\
Apps take an update only when it's signed with the key they were built
with: twila.toml's `[updates] key` is its public half. The private half
is read when publishing, from the variable `signingKey` names (default
`TWILA_UPDATE_KEY`) or a line in `.env` beside twila.toml.

    [updates]
    url = \"https://updates.example.com/bank\"
    key = \"3b6a27bc...\"
    signingKey = \"RIDGE_UPDATE_KEY\"

`twila publish-update --new-key app.twl` makes a pair: the public half in
twila.toml, the private half in `.env`. Keep the private half safe: apps
built with a key only take updates signed with it.",
    },
    Entry {
        code: "E0236",
        title: "a widget can't show this view",
        body: "\
A `widget` shows on the home screen and in Live Activities, where the
app isn't running. The app draws it when it calls `Widgets.update`, and
the phone keeps what it drew, so a widget shows only views the phone can
draw by itself: `Column`, `Row`, `Stack`, `Spacer`, `Divider`, `Text`,
`Image`, `Icon`, `Progress` (a bar or a ring), `Badge` and `Link`. That
goes for components the widget shows too.

Wrong:

    widget Balance(amount: String = \"GHS 0.00\") {
      view {
        Widget {
          Text(amount)
          Button(\"Send\") { go Send() }
        }
      }
    }

Right: a tap opens a link, which the app's `on open(link)` follows.

    widget Balance(amount: String = \"GHS 0.00\") {
      view {
        Widget(link: \"ridge://send\") {
          Text(amount)
          Text(\"Send\")
        }
      }
    }

A widget doesn't scroll: show the first few items with `for`.",
    },
    Entry {
        code: "E0237",
        title: "a widget's parameter needs a default",
        body: "\
The phone shows a widget before the app has drawn it: in the widget
gallery, and after a fresh install until the app calls `Widgets.update`.
It shows it with its defaults then, so every parameter needs one, like a
sample. `twila build` draws the widget with them.

Wrong:

    widget DataLeft(plan: Plan) { ... }

Right:

    widget DataLeft(plan: Plan = Plan(name: \"Ghana 5 GB\", left: 0.6)) { ... }",
    },
    Entry {
        code: "E0238",
        title: "this takes a widget",
        body: "\
`Widgets.update` and `LiveActivity.start` draw a `widget` for the phone
to show outside the app. Pass a call of one, with the values to show:

    Widgets.update(DataLeft(plan: plan))
    let a = await LiveActivity.start(Install(step: 1))

A `component` only shows inside the app; declare it `widget` to show it
on the home screen too. A widget is still a component: a screen can show
it, which is how `twila dev` previews it at its size.",
    },
    Entry {
        code: "E0301",
        title: "this takes time, so it needs `await`",
        body: "\
An `async` function, like `http.get`, takes time. `await` waits for it
without freezing the screen. Twila makes the waiting visible, so you always
know where your code pauses.

Wrong:

    fn pause() {
      time.sleep(1)
    }

Right:

    fn pause() async {
      await time.sleep(1)
    }

Handlers (`on appear`, a button's `{ }`) can always `await`.",
    },
    Entry {
        code: "E0302",
        title: "this can fail, and nothing handles it",
        body: "\
A function marked `! Error` can fail. Every call to it has to say what
happens then: handle it on the spot with `catch`, or pass it up to the
caller with `try` (the function you're in must then be marked `! Error`
too).

Wrong:

    let res = await http.get(url)

Right, handled here:

    let res = await http.get(url) catch e {
      status = .failed(e.message)
      return
    }

Right, passed up:

    fn load() async -> Response ! HttpError {
      try await http.get(url)
    }",
    },
    Entry {
        code: "E0303",
        title: "`try` and `throw` need a function that can fail",
        body: "\
`try` passes a failure up to whoever called this function. That only works
if this function is marked as failing, with `! Error` after its result.

Wrong:

    fn parse(text: String) -> Int {
      try Int.parse(text)
    }

Right:

    fn parse(text: String) -> Int ! ParseError {
      try Int.parse(text)
    }

In a handler there's no caller to pass it to: use `catch` instead.

`throw` is the same: it fails the function it's in, so that function says
how it fails.

    fn load() -> Feed ! LoadError {
      if offline { throw .offline }
      ...
    }",
    },
    Entry {
        code: "E0304",
        title: "`await` outside an `async` function",
        body: "\
`await` waits for something that takes time. Only an `async` function or a
handler (`on appear`, a button's `{ }`) can wait.

Wrong:

    fn pause() {
      await time.sleep(1)
    }

Right:

    fn pause() async {
      await time.sleep(1)
    }",
    },
    Entry {
        code: "E0305",
        title: "the failure types don't match",
        body: "\
`try` passes a failure up unchanged, so the call's error type has to be the
one this function is marked with.

Wrong:

    fn parse(text: String) -> Int ! HttpError {
      try Int.parse(text)
    }

Right:

    fn parse(text: String) -> Int ! ParseError {
      try Int.parse(text)
    }

Or handle it with `catch` and fail with your own error.",
    },
    Entry {
        code: "E0306",
        title: "`try`, `await` or `catch` isn't needed",
        body: "\
`try` and `catch` go with calls that can fail (`! Error`), and `await`
with calls that take time (`async`). On anything else they do nothing, and
they'd mislead the next reader.

Wrong:

    fn double(n: Int) -> Int { n * 2 }
    let four = try double(2)

Right:

    let four = double(2)

`await go` waits for what a screen hands back, so the screen has to say
what that is: `screen PickPayee returns Payee`.",
    },
    Entry {
        code: "E0307",
        title: "`back with` in a screen that returns nothing",
        body: "\
`back with value` closes the screen and hands the value to the `await go`
that opened it. The screen says what kind of value that is in its header,
and only a screen can hand one back.

Wrong:

    screen PickPayee {
      view {
        Button(\"Ama\") { back with ama }
      }
    }

Right:

    screen PickPayee returns Payee {
      view {
        Button(\"Ama\") { back with ama }
      }
    }

    // where it's opened:
    let payee = await go PickPayee()    // `Payee?`: `none` if they backed out",
    },
    Entry {
        code: "E0401",
        title: "this needs a binding",
        body: "\
Views that change a value, like `TextField` or `Toggle`, take a binding:
`$name` instead of `name`. The `$` lets the view write back to your state.

Wrong:

    state name = \"\"
    TextField(\"Name\", text: name)

Right:

    TextField(\"Name\", text: $name)",
    },
    Entry {
        code: "E0402",
        title: "this can't be bound",
        body: "\
`$name` lets a view change `name`, so `name` has to be something that can
change: `state`, a `bind` parameter, a `var`, or a field of one of those.

Wrong:

    let dark = false
    Toggle(\"Dark mode\", on: $dark)

Right:

    state dark = false
    Toggle(\"Dark mode\", on: $dark)",
    },
    Entry {
        code: "E0411",
        title: "views can't change state while drawing",
        body: "\
A `view` runs every time the screen redraws. If drawing changed state,
the change would trigger another redraw, forever. Change state in response
to something instead: a button's `{ }`, or `on appear { }`.

Wrong:

    view {
      count += 1
      Text(\"{count}\")
    }

Right:

    on appear { count += 1 }

    view {
      Text(\"{count}\")
    }",
    },
    Entry {
        code: "E0501",
        title: "screen state can't be used on a background thread",
        body: "\
`background { }` runs on another thread while the screen keeps going. If it
read `state`, the screen could change that state at the same moment. Copy
what you need into a `let` first; the copy is yours alone.

Wrong:

    state count = 0
    total = await background { count * 2 }

Right:

    let countNow = count
    total = await background { countNow * 2 }

To change state, use the result after `await`, back on the main thread.",
    },
    Entry {
        code: "E0502",
        title: "`background` must give back a value",
        body: "\
The result of `background { }` goes back to the main thread, so it has to
be plain data: numbers, text, lists, a `type` or an `enum`. An `entity`, a
view or a function could still be shared with the worker.

Wrong:

    let player = await background { Player() }

Right:

    let score = await background { bestScore(history) }
    let player = Player(score: score)",
    },
    Entry {
        code: "E0503",
        title: "this can't be sent to a background thread",
        body: "\
Only values cross threads. An `entity` is shared: other code holds the
same one and could change it while the worker reads it. Bindings, views and
functions can reach screen state. Copy the values you need first.

Wrong:

    let doubled = await background { player.score * 2 }

Right:

    let score = player.score
    let doubled = await background { score * 2 }

This is how Twila makes data races impossible (docs/02 §8).",
    },
    Entry {
        code: "E0601",
        title: "there's no module with that name",
        body: "\
`use name` imports a module from the standard library, or a package listed
in `twila.toml`. The standard library has:

    http  json  storage  files  time  money  crypto  device

Wrong:

    use htpp

Right:

    use http

To add a package, run `twila add <name>`; it goes into `twila.toml`. To use
a file of your own, give its path in quotes: `use \"./models\" { Todo }`.",
    },
    Entry {
        code: "E0602",
        title: "an imported file doesn't exist",
        body: "\
`use \"./models\" { Todo }` reads `models.twl` in the same folder as the file
with the `use`. The path has no `.twl` on the end.

Wrong:

    use \"./modles\" { Todo }

Right:

    use \"./models\" { Todo }

A path going up a folder starts with `../`: from `app/screens/menu.twl`,
`app/version.twl` is `use \"../version\"`.",
    },
    Entry {
        code: "E0603",
        title: "an imported name isn't there, or isn't `pub`",
        body: "\
`use \"./models\" { Todo }` imports `Todo` from `models.twl`. That file has to
declare it, and mark it `pub` so other files can use it.

In models.twl, wrong:

    type Todo {
      title: String
    }

Right:

    pub type Todo {
      title: String
    }

Everything without `pub` stays private to its file.",
    },
    Entry {
        code: "E0120",
        title: "text never ends",
        body: "\
Text in Twila goes between double quotes on one line. If the closing `\"` is
missing, Twila can't tell where the text stops and the code starts again.

Wrong:

    Text(\"Tapped {count} times, style: .title)

Right:

    Text(\"Tapped {count} times\", style: .title)

For text over several lines, use triple quotes:

    let poem = \"\"\"
      Multi-line strings
      strip the shared indentation
      \"\"\"",
    },
    Entry {
        code: "E0121",
        title: "a `{` in text is never closed",
        body: "\
Inside text, `{ }` inserts a value: `\"Hello {name}\"`. Every `{` needs a `}`
before the text ends.

Wrong:

    Text(\"Hello {name\")

Right:

    Text(\"Hello {name}\")

To show a brace as text, write `\\{` or `\\}`.",
    },
    Entry {
        code: "E0122",
        title: "a backslash or brace in text that Twila can't read",
        body: "\
In text, `\\` starts an escape and `{ }` inserts a value. The escapes are:

    \\n  new line      \\t  tab        \\r  carriage return
    \\\"  quote         \\\\  backslash  \\{  \\}  braces
    \\u{1F600}  any character by its code

Wrong:

    Text(\"Saved to C:\\docs\")
    Text(\"Prices go up by 5}\")

Right:

    Text(\"Saved to C:\\\\docs\")
    Text(\"Prices go up by 5\\}\")",
    },
    Entry {
        code: "E0123",
        title: "a character Twila doesn't use",
        body: "\
Some characters from other languages have no meaning in Twila:

- `;`: Twila has no semicolons. A line break ends a statement.
- `'` and curly quotes: text always goes in straight double quotes, `\"Hello\"`.
- `&` and `|` on their own: \"and\" is `&&`, \"or\" is `||`.

Wrong:

    state count = 0;
    Text('Hello')
    a & b

Right:

    state count = 0
    Text(\"Hello\")
    a && b",
    },
    Entry {
        code: "E0124",
        title: "a bracket is never closed",
        body: "\
Every `{`, `(` and `[` needs its closing partner. Twila points at the one
that's still open and says where it started.

Wrong:

    view {
      Column(gap: 16) {
        Button(\"Tap me\") { count += 1 }
    }

Right:

    view {
      Column(gap: 16) {
        Button(\"Tap me\") { count += 1 }
      }
    }

`twila fmt` indents code by its brackets, which makes a missing one easy to spot.",
    },
    Entry {
        code: "E0125",
        title: "a closing bracket with nothing to close",
        body: "\
A `}`, `)` or `]` has to close something opened before it. This one doesn't,
usually because there's one too many, or its partner was deleted.

Wrong:

    app Counter {
      view {
        Text(\"Hello\")
      }
    }
    }

Right:

    app Counter {
      view {
        Text(\"Hello\")
      }
    }",
    },
    Entry {
        code: "E0126",
        title: "Twila expected something else here",
        body: "\
The code is missing a piece Twila needs, or has one in the wrong place. The
message says what was expected, in context. Common cases:

    state count               // needs a starting value: state count = 0
    count += 1                // as an app member: put it in `on appear { }` or a `fn`
    Text(\"Hi\" style: .title)  // arguments are separated by commas
    let view = \"Home\"         // `view` is a keyword: pick another name
    let app = launch(Home())  // in a test too: let shop = launch(Home())
    var total = 0             // no global variables: use `let`, or `state` in an app
    var name = \"\"             // in a screen: state name = \"\"

The keywords, which can't be names (a field of a `type` may still be one):

    app test type enum entity interface theme fn let var state stored
    derived view on use pub extern if else match for in while break
    continue return try catch async await background go replace back fail
    true false none it self

`screen`, `component` and `game` begin a declaration at the edge of a file;
inside braces they're names like any other.",
    },
    Entry {
        code: "E0127",
        title: "two statements on one line",
        body: "\
Twila has no semicolons, so each statement goes on its own line.

Wrong:

    count = 0 total = 0

Right:

    count = 0
    total = 0",
    },
    Entry {
        code: "E0128",
        title: "Twila has no tuples",
        body: "\
`(x, y)` makes a `Point`. For more values, or values with meaning, use a
`type` with named fields: the names make code easier to read and give better
errors.

Wrong:

    let color = (255, 128, 0)

Right:

    type Rgb {
      red: Int
      green: Int
      blue: Int
    }

    let color = Rgb(red: 255, green: 128, blue: 0)",
    },
    Entry {
        code: "E0129",
        title: "a number needs a digit before the dot",
        body: "\
A number like `.5` would look like `.name`, which Twila uses for enum cases
and theme tokens (`.idle`, `.title`). Write the leading zero.

Wrong:

    let half = .5

Right:

    let half = 0.5",
    },
    Entry {
        code: "E0135",
        title: "a number is too big for an Int",
        body: "\
An `Int` holds whole numbers from -9,223,372,036,854,775,807 up to
9,223,372,036,854,775,807. A longer number is usually an id, a card or an
account number: keep those as text, since nobody adds them up.

Wrong:

    let account = 99999999999999999999

Right:

    let account = \"99999999999999999999\"

For a size that needn't be exact, use a `Float`: `99999999999999999999.0`.",
    },
    Entry {
        code: "E0701",
        title: "Rust isn't installed",
        body: "\
Twila compiles your app to native code by turning it into Rust and building
that with `rustc` and `cargo`. `rustup` installs and updates them, and adds the
targets for each kind of phone.

How to fix:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Then open a new terminal so `cargo` is on your PATH, and run `twila doctor` again.",
    },
    Entry {
        code: "E0702",
        title: "Rust can't build for a phone yet",
        body: "\
Rust needs a \"target\" for every kind of device it builds for. Your computer's
own target comes with Rust; phone targets have to be added once.

Android: Twila builds for 64-bit ARM (`aarch64-linux-android`) and 32-bit ARM
(`armv7-linux-androideabi`), because many budget phones are still 32-bit.
iOS: Twila builds for iPhones (`aarch64-apple-ios`) and the simulator on Apple
silicon Macs (`aarch64-apple-ios-sim`).

How to fix:

    rustup target add aarch64-linux-android armv7-linux-androideabi
    rustup target add aarch64-apple-ios aarch64-apple-ios-sim",
    },
    Entry {
        code: "E0703",
        title: "cargo-ndk isn't installed",
        body: "\
`cargo-ndk` points Rust at the Android NDK's compilers and linkers, so the
native part of your app builds for each Android ABI.

How to fix:

    cargo install cargo-ndk",
    },
    Entry {
        code: "E0704",
        title: "no suitable Java JDK",
        body: "\
Android apps are packaged by Gradle, which runs on Java. The Android Gradle
plugin needs JDK 17 or newer. Twila uses the JDK in `JAVA_HOME` if it's set,
otherwise the `java` on your PATH.

How to fix (macOS):

    brew install --cask zulu@17
    export JAVA_HOME=$(/usr/libexec/java_home -v 17)

Linux:

    sudo apt install openjdk-17-jdk

Put the `export` line in your shell profile so new terminals get it too.",
    },
    Entry {
        code: "E0705",
        title: "the Android SDK is missing or incomplete",
        body: "\
The Android SDK has the platform libraries apps are built against and `adb`,
which installs apps on a phone. Twila looks in `ANDROID_HOME`, then
`ANDROID_SDK_ROOT`, then the place Android Studio puts it
(`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux).

How to fix:

1. Install Android Studio from https://developer.android.com/studio and open it
   once; it downloads the SDK.
2. Tell Twila where it is:

    export ANDROID_HOME=\"$HOME/Library/Android/sdk\"

If the SDK is there but `adb` is missing:

    \"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager\" --install platform-tools",
    },
    Entry {
        code: "E0706",
        title: "the Android NDK is missing",
        body: "\
The NDK has the compilers that turn your app's native code into Android
libraries. Twila uses `ANDROID_NDK_HOME` if it's set, otherwise the newest NDK
inside the SDK's `ndk/` folder.

How to fix:

    \"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager\" --install \"ndk;27.1.12297006\"

Or in Android Studio: Settings > Languages & Frameworks > Android SDK >
SDK Tools > NDK (Side by side).",
    },
    Entry {
        code: "E0707",
        title: "Xcode isn't ready",
        body: "\
Building for iPhone needs the full Xcode app, selected with `xcode-select`, with
its license accepted. The Command Line Tools alone aren't enough.

How to fix:

1. Install Xcode from the Mac App Store.
2. Select it and accept the license:

    sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
    sudo xcodebuild -license accept",
    },
    Entry {
        code: "E0708",
        title: "no certificate to sign iPhone builds",
        body: "\
An iPhone only runs apps signed by a developer it trusts. `twila build ios`
and `twila dev --ios` on a phone sign with an Apple Development certificate
from your keychain. The simulator needs none (`--simulator`).

How to fix:

1. Open Xcode > Settings > Accounts and add your Apple ID (a free account works
   for your own phone).
2. Select your team, then Manage Certificates > + > Apple Development.
3. Build with that team's ID, shown next to it:

    twila build ios app.twl --team ABCDE12345",
    },
];

pub fn lookup(code: &str) -> Option<&'static Entry> {
    let code = code.trim().to_ascii_uppercase();
    ENTRIES.iter().find(|e| e.code == code)
}

pub fn render(entry: &Entry) -> String {
    format!("{}: {}\n\n{}\n", entry.code, entry.title, entry.body)
}

/// What to say when `code` has no explanation: the code it's likely a
/// typo of, with its title, else every code there is, in order.
pub fn missing(code: &str) -> String {
    // `204`, `0204`: an error's number without its letter.
    let digits = code.trim().trim_start_matches('0');
    if !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = digits.parse::<u32>()
        && let Some(e) = lookup(&format!("E{n:04}"))
    {
        return format!(
            "there's no explanation for `{code}`; did you mean `{}` ({})?",
            e.code, e.title
        );
    }
    let upper = code.trim().to_ascii_uppercase();
    if let Some(near) = crate::closest(&upper, ENTRIES.iter().map(|e| e.code))
        && let Some(e) = lookup(near)
    {
        return format!(
            "there's no explanation for `{code}`; did you mean `{}` ({})?",
            e.code, e.title
        );
    }
    let mut known: Vec<&str> = ENTRIES.iter().map(|e| e.code).collect();
    known.sort_unstable();
    format!(
        "there's no explanation for `{code}` yet. Codes with one: {}",
        known.join(", ")
    )
}
