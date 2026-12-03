//! Long-form explanations for `kente explain <code>`.

pub struct Entry {
    pub code: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub const ENTRIES: &[Entry] = &[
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
A name has to be declared before Kente knows what it means: with `let` or
`var` earlier in the block, as a parameter, as `state`, `derived` or `fn` in
the same app/screen/component/game, at the top of the file, or by `use`.

Wrong:

    state count = 0
    Button(\"Tap me\") { cout += 1 }

Right:

    state count = 0
    Button(\"Tap me\") { count += 1 }

`app.name` reads state declared on the `app`, so the name has to exist
there. Some names only exist in one place: `input` inside a `game`,
`launch` inside a `test`.",
    },
    Entry {
        code: "E0103",
        title: "that isn't a type",
        body: "\
After `:` and in `List<...>`, Kente expects a type: a built-in one like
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
hides the outer one until the block ends.",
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

    app, screen: appear, disappear, resume, background
    component:   appear, disappear, tap
    game:        appear, disappear, resume, background, tick(dt)

`tick` passes the seconds since the last tick, so it needs a name:

Wrong:

    on apear { load() }
    on tick { frames += 1 }

Right:

    on appear { load() }
    on tick(dt) { frames += 1 }",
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

The keywords are listed in docs/02 §15.",
    },
    Entry {
        code: "E0601",
        title: "there's no module with that name",
        body: "\
`use name` imports a module from the standard library, or a package listed
in `kente.toml`. The standard library has:

    http  json  storage  files  time  money  crypto  device

Wrong:

    use htpp

Right:

    use http

To add a package, run `kente add <name>`; it goes into `kente.toml`. To use
a file of your own, give its path in quotes: `use \"./models\" { Todo }`.",
    },
    Entry {
        code: "E0602",
        title: "an imported file doesn't exist",
        body: "\
`use \"./models\" { Todo }` reads `models.kn` in the same folder as the file
with the `use`. The path has no `.kn` on the end.

Wrong:

    use \"./modles\" { Todo }

Right:

    use \"./models\" { Todo }",
    },
    Entry {
        code: "E0603",
        title: "an imported name isn't there, or isn't `pub`",
        body: "\
`use \"./models\" { Todo }` imports `Todo` from `models.kn`. That file has to
declare it, and mark it `pub` so other files can use it.

In models.kn, wrong:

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
Text in Kente goes between double quotes on one line. If the closing `\"` is
missing, Kente can't tell where the text stops and the code starts again.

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
        title: "a backslash or brace in text that Kente can't read",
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
        title: "a character Kente doesn't use",
        body: "\
Some characters from other languages have no meaning in Kente:

- `;`: Kente has no semicolons. A line break ends a statement.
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
Every `{`, `(` and `[` needs its closing partner. Kente points at the one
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

`kente fmt` indents code by its brackets, which makes a missing one easy to spot.",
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
        title: "Kente expected something else here",
        body: "\
The code is missing a piece Kente needs, or has one in the wrong place. The
message says what was expected, in context. Common cases:

    state count               // needs a starting value: state count = 0
    count += 1                // as an app member: put it in `on appear { }` or a `fn`
    Text(\"Hi\" style: .title)  // arguments are separated by commas
    let screen = \"Home\"       // `screen` is a keyword: pick another name
    var total = 0             // no global variables: use `let`, or `state` in an app

The full list of keywords is in docs/02 §15.",
    },
    Entry {
        code: "E0127",
        title: "two statements on one line",
        body: "\
Kente has no semicolons, so each statement goes on its own line.

Wrong:

    count = 0 total = 0

Right:

    count = 0
    total = 0",
    },
    Entry {
        code: "E0128",
        title: "Kente has no tuples",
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
A number like `.5` would look like `.name`, which Kente uses for enum cases
and theme tokens (`.idle`, `.title`). Write the leading zero.

Wrong:

    let half = .5

Right:

    let half = 0.5",
    },
    Entry {
        code: "E0701",
        title: "Rust isn't installed",
        body: "\
Kente compiles your app to native code by turning it into Rust and building
that with `rustc` and `cargo`. `rustup` installs and updates them, and adds the
targets for each kind of phone.

How to fix:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Then open a new terminal so `cargo` is on your PATH, and run `kente doctor` again.",
    },
    Entry {
        code: "E0702",
        title: "Rust can't build for a phone yet",
        body: "\
Rust needs a \"target\" for every kind of device it builds for. Your computer's
own target comes with Rust; phone targets have to be added once.

Android: Kente builds for 64-bit ARM (`aarch64-linux-android`) and 32-bit ARM
(`armv7-linux-androideabi`), because many budget phones are still 32-bit.
iOS: Kente builds for iPhones (`aarch64-apple-ios`) and the simulator on Apple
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
plugin needs JDK 17 or newer. Kente uses the JDK in `JAVA_HOME` if it's set,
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
which installs apps on a phone. Kente looks in `ANDROID_HOME`, then
`ANDROID_SDK_ROOT`, then the place Android Studio puts it
(`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux).

How to fix:

1. Install Android Studio from https://developer.android.com/studio and open it
   once; it downloads the SDK.
2. Tell Kente where it is:

    export ANDROID_HOME=\"$HOME/Library/Android/sdk\"

If the SDK is there but `adb` is missing:

    \"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager\" --install platform-tools",
    },
    Entry {
        code: "E0706",
        title: "the Android NDK is missing",
        body: "\
The NDK has the compilers that turn your app's native code into Android
libraries. Kente uses `ANDROID_NDK_HOME` if it's set, otherwise the newest NDK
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
];

pub fn lookup(code: &str) -> Option<&'static Entry> {
    let code = code.trim().to_ascii_uppercase();
    ENTRIES.iter().find(|e| e.code == code)
}

pub fn render(entry: &Entry) -> String {
    format!("{}: {}\n\n{}\n", entry.code, entry.title, entry.body)
}
