---
title: "Example: the ghphone package"
description: A small Kente package of Ghana mobile number helpers, how it's laid out, and how Ridge Bank adds it with kente add and uses it.
next: { text: "Ridge Bank: overview", link: /examples/ridge-bank }
---

# ghphone package

`ghphone` is a package: Kente code meant to be used by other apps, not run on its own. It has three helpers for Ghana mobile numbers, the kind a mobile money app needs: strip the spaces, check a number looks like a mobile number, and guess its network from the prefix. [Ridge Bank](/examples/ridge-bank/packages) uses it.

**Level:** next. **Folder:** [`examples/packages/ghphone/`](%GITHUB%/tree/main/examples/packages/ghphone)

## What you'll learn

- What a package folder holds: a `kente.toml` with `[package]`, and `lib.kn`.
- `pub` for what the package offers, and a private file it uses itself.
- How an app adds a package with `kente add`, imports it in quotes, and pins it in `kente.lock`.

## Run it

A package has no screen, so there's nothing to preview. Check it:

```sh
kente check examples/packages/ghphone
```

```text
✓ checked 2 files: no errors
```

It has no tests of its own. Ridge Bank tests it from the app side (see [below](#how-the-bank-tests-it)).

## Walk through the code

### The package's kente.toml

<<< @/snippets/examples/full/ghphone/kente.toml

A `[package]` section with a name and a version makes this folder a package rather than an app. An app's `kente.toml` has `[app]` instead.

### The prefixes, in a file of its own

<<< @/snippets/examples/full/ghphone/prefixes.kn

Three lists of number prefixes, one per network. Each is `pub`, so other files can use it. The comment is honest: people keep their number when they switch networks, so the prefix is a good guess, not a promise.

### lib.kn: what the package offers

`lib.kn` is the package's front door. It starts by bringing in the prefix lists from the file beside it:

<<< @/snippets/examples/ghphone/use-prefixes.kn

`"./prefixes"` with `./` means a file in this folder. Then three `pub` functions:

<<< @/snippets/examples/ghphone/digits-only.kn

<<< @/snippets/examples/ghphone/is-mobile.kn

<<< @/snippets/examples/ghphone/network-of.kn

- `digitsOnly` removes spaces and dashes.
- `isMobile` says whether what's left is ten digits starting with `0`.
- `networkOf` returns `String?`: a network's name, or `none` for a prefix it doesn't know. `mtn.any { d.startsWith(it) }` is true when any prefix in the list matches.

See [Modules](/docs/modules) and [Optionals](/docs/optionals).

## How an app adds it

From the app's folder, `kente add` with `--path` adds a package from a folder. Here it is in a copy of Ridge Bank with its dependency removed. Before, the checker points at the missing package:

```text
error[E0602]: there's no file called `ghphone.kn`

   ┌─ app/model.kn:8:5
   │
 8 │ use "ghphone" { digitsOnly, isMobile, networkOf }
   │     ^^^^^^^^^ Kente looked for `ghphone.kn` in this file's folder
   │
   = a file beside this one is `"./ghphone"`; for a package, run `kente add ghphone`
   = more: kente explain E0602

✗ 1 error in 1 file (checked 18 files)
```

Then:

```sh
kente add ghphone --path ../packages/ghphone
```

```text
Added ghphone 0.1.0
```

That writes two things. The app's `kente.toml` gets a dependency:

<<< @/snippets/examples/ghphone/bank-dependencies.toml

And `kente.lock` pins the exact version. Commit it, and don't edit it by hand:

<<< @/snippets/examples/full/bank/kente.lock{toml}

After that, `kente check examples/bank` prints `✓ checked 20 files: no errors`: the bank's 18 files and the package's 2.

## How the app uses it

An app imports a package by its name in quotes, and names what it uses:

<<< @/snippets/examples/ghphone/bank-use.kn

Ridge Bank wraps `digitsOnly` in a helper of its own, so its screens don't depend on the package directly:

<<< @/snippets/examples/ghphone/bank-digits.kn

### How the bank tests it

<<< @/snippets/examples/ghphone/bank-test.kn

`fail(...)` stops the test with a message. Run it with the rest of `model.kn`'s tests:

```sh
kente test examples/bank/app/model.kn
```

```text
examples/bank/app/app.kn
  model.kn
    ✓ a payment changes with `with` and keeps the rest (0 ms)
    ✓ optional calls, none checks, maps and hashes (0 ms)
    ✓ phone numbers come from the ghphone package (0 ms)
    ✓ tests run against the dev server from kente.toml (0 ms)
    ✓ number sums where a Float is wanted are Floats (0 ms)
✓ 5 passed
```

Running a file of an app runs it as part of the whole app, so the output is grouped under `app.kn`.

## Kente features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `[package]` in `kente.toml` | The package itself | [Packages](/docs/packages) |
| `pub` and `use "./file"` | `lib.kn` and `prefixes.kn` | [Modules](/docs/modules) |
| `kente add --path` | Adding it to the bank | [Packages](/docs/packages#where-a-package-comes-from) |
| `use "name" { ... }` | `model.kn` | [Packages](/docs/packages#import-in-quotes) |
| `kente.lock` | The pinned version | [Packages](/docs/packages#kente-lock) |
| Optionals | `networkOf` | [Optionals](/docs/optionals) |

## Things to try

1. **Add a helper.** Add `pub fn isMtn(text: String) -> Bool` to `lib.kn` that returns `networkOf(text) == "mtn"`. Import it in the bank's `app/model.kn` and use it in a test.
2. **Reach past the front door.** Add `mtn` to the bank's `use "ghphone" { ... }` line. `mtn` is `pub` in `prefixes.kn`, but an app only sees what `lib.kn` declares:

   ```text
   error[E0603]: `ghphone.kn` has nothing called `mtn`

      ┌─ app/model.kn:8:50
      │
    8 │ use "ghphone" { digitsOnly, isMobile, networkOf, mtn }
      │                                                  ^^^ not declared in that file
      │
      = more: kente explain E0603

   ✗ 1 error in 1 file (checked 20 files)
   ```
3. **Read the full guide.** [Packages](/docs/packages) covers git and registry sources, versions, and native code in a package.

## Full source

<<< @/snippets/examples/full/ghphone/lib.kn
