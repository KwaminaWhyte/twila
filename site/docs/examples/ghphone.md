---
title: "Example: the ghphone package"
description: A small Twila package of Ghana mobile number helpers, how it's laid out, and how Ridge Bank adds it with twila add and uses it.
next: { text: "Ridge Bank: overview", link: /examples/ridge-bank }
---

# ghphone package

`ghphone` is a package: Twila code meant to be used by other apps, not run on its own. It has three helpers for Ghana mobile numbers, the kind a mobile money app needs: strip the spaces, check a number looks like a mobile number, and guess its network from the prefix. [Ridge Bank](/examples/ridge-bank/packages) uses it.

**Level:** next. **Folder:** [`examples/packages/ghphone/`](%GITHUB%/tree/main/examples/packages/ghphone)

## What you'll learn

- What a package folder holds: a `twila.toml` with `[package]`, and `lib.twl`.
- `pub` for what the package offers, and a private file it uses itself.
- How an app adds a package with `twila add`, imports it in quotes, and pins it in `twila.lock`.

## Run it

A package has no screen, so there's nothing to preview. Check it:

```sh
twila check examples/packages/ghphone
```

```text
✓ checked 2 files: no errors
```

It has no tests of its own. Ridge Bank tests it from the app side (see [below](#how-the-bank-tests-it)).

## Walk through the code

### The package's twila.toml

<<< @/snippets/examples/full/ghphone/twila.toml

A `[package]` section with a name and a version makes this folder a package rather than an app. An app's `twila.toml` has `[app]` instead.

### The prefixes, in a file of its own

<<< @/snippets/examples/full/ghphone/prefixes.twl

Three lists of number prefixes, one per network. Each is `pub`, so other files can use it. The comment is honest: people keep their number when they switch networks, so the prefix is a good guess, not a promise.

### lib.twl: what the package offers

`lib.twl` is the package's front door. It starts by bringing in the prefix lists from the file beside it:

<<< @/snippets/examples/ghphone/use-prefixes.twl

`"./prefixes"` with `./` means a file in this folder. Then three `pub` functions:

<<< @/snippets/examples/ghphone/digits-only.twl

<<< @/snippets/examples/ghphone/is-mobile.twl

<<< @/snippets/examples/ghphone/network-of.twl

- `digitsOnly` removes spaces and dashes.
- `isMobile` says whether what's left is ten digits starting with `0`.
- `networkOf` returns `String?`: a network's name, or `none` for a prefix it doesn't know. `mtn.any { d.startsWith(it) }` is true when any prefix in the list matches.

See [Modules](/docs/modules) and [Optionals](/docs/optionals).

## How an app adds it

From the app's folder, `twila add` with `--path` adds a package from a folder. Here it is in a copy of Ridge Bank with its dependency removed. Before, the checker points at the missing package:

```text
error[E0602]: there's no file called `ghphone.twl`

   ┌─ app/model.twl:8:5
   │
 8 │ use "ghphone" { digitsOnly, isMobile, networkOf }
   │     ^^^^^^^^^ Twila looked for `ghphone.twl` in this file's folder
   │
   = a file beside this one is `"./ghphone"`; for a package, run `twila add ghphone`
   = more: twila explain E0602

✗ 1 error in 1 file (checked 18 files)
```

Then:

```sh
twila add ghphone --path ../packages/ghphone
```

```text
Added ghphone 0.1.0
```

That writes two things. The app's `twila.toml` gets a dependency:

<<< @/snippets/examples/ghphone/bank-dependencies.toml

And `twila.lock` pins the exact version. Commit it, and don't edit it by hand:

<<< @/snippets/examples/full/bank/twila.lock{toml}

After that, `twila check examples/bank` prints `✓ checked 20 files: no errors`: the bank's 18 files and the package's 2.

## How the app uses it

An app imports a package by its name in quotes, and names what it uses:

<<< @/snippets/examples/ghphone/bank-use.twl

Ridge Bank wraps `digitsOnly` in a helper of its own, so its screens don't depend on the package directly:

<<< @/snippets/examples/ghphone/bank-digits.twl

### How the bank tests it

<<< @/snippets/examples/ghphone/bank-test.twl

`fail(...)` stops the test with a message. Run it with the rest of `model.twl`'s tests:

```sh
twila test examples/bank/app/model.twl
```

```text
examples/bank/app/app.twl
  model.twl
    ✓ a payment changes with `with` and keeps the rest (0 ms)
    ✓ optional calls, none checks, maps and hashes (0 ms)
    ✓ phone numbers come from the ghphone package (0 ms)
    ✓ tests run against the dev server from twila.toml (0 ms)
    ✓ number sums where a Float is wanted are Floats (0 ms)
✓ 5 passed
```

Running a file of an app runs it as part of the whole app, so the output is grouped under `app.twl`.

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `[package]` in `twila.toml` | The package itself | [Packages](/docs/packages) |
| `pub` and `use "./file"` | `lib.twl` and `prefixes.twl` | [Modules](/docs/modules) |
| `twila add --path` | Adding it to the bank | [Packages](/docs/packages#where-a-package-comes-from) |
| `use "name" { ... }` | `model.twl` | [Packages](/docs/packages#import-in-quotes) |
| `twila.lock` | The pinned version | [Packages](/docs/packages#twila-lock) |
| Optionals | `networkOf` | [Optionals](/docs/optionals) |

## Things to try

1. **Add a helper.** Add `pub fn isMtn(text: String) -> Bool` to `lib.twl` that returns `networkOf(text) == "mtn"`. Import it in the bank's `app/model.twl` and use it in a test.
2. **Reach past the front door.** Add `mtn` to the bank's `use "ghphone" { ... }` line. `mtn` is `pub` in `prefixes.twl`, but an app only sees what `lib.twl` declares:

   ```text
   error[E0603]: `ghphone.twl` has nothing called `mtn`

      ┌─ app/model.twl:8:50
      │
    8 │ use "ghphone" { digitsOnly, isMobile, networkOf, mtn }
      │                                                  ^^^ not declared in that file
      │
      = more: twila explain E0603

   ✗ 1 error in 1 file (checked 20 files)
   ```
3. **Read the full guide.** [Packages](/docs/packages) covers git and registry sources, versions, and native code in a package.

## Full source

<<< @/snippets/examples/full/ghphone/lib.twl
