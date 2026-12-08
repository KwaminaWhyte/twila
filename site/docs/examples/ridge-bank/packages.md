---
title: "Ridge Bank: packages"
description: How Ridge Bank depends on the ghphone package. The dependency in kente.toml, the pinned version in kente.lock, the import, and the test that covers it.
---

# Packages

Ridge Bank checks and cleans up Ghana phone numbers with a small package, [ghphone](/examples/ghphone), kept in the repository at `examples/packages/ghphone`. This page is the app's side: how it's added, pinned, imported and tested. The package's own code is on [its page](/examples/ghphone).

**Files:** [`kente.toml`](%GITHUB%/blob/main/examples/bank/kente.toml), [`kente.lock`](%GITHUB%/blob/main/examples/bank/kente.lock), [`model.kn`](%GITHUB%/blob/main/examples/bank/app/model.kn)

## The dependency

<<< @/snippets/examples/ghphone/bank-dependencies.toml

`kente add ghphone --path ../packages/ghphone`, run in `examples/bank`, wrote this, and it wrote `kente.lock`:

<<< @/snippets/examples/full/bank/kente.lock{toml}

The lock file records the exact version and where it came from. Commit it, and don't edit it by hand: `kente add`, `remove` and `install` keep it up to date. A package can also come from git or a registry; see [Where a package comes from](/docs/packages#where-a-package-comes-from).

## The import

<<< @/snippets/examples/ghphone/bank-use.kn

A name in quotes with no `./` is a package. The braces list what `model.kn` uses. Only `model.kn` imports the package. The screens use the bank's own helpers, so a later change of package touches one file:

<<< @/snippets/examples/ghphone/bank-digits.kn

`digits` is used by the send flow for the ten-digit check and the lookup, and by search to match numbers typed with or without spaces. See [Sending money](/examples/ridge-bank/send-money).

## The test

<<< @/snippets/examples/ghphone/bank-test.kn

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

## What the checker says without it

In a copy of the bank folder with the `[dependencies]` lines and `kente.lock` removed, `kente check app/app.kn` stops at the import and suggests the fix:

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

`kente add ghphone --path ../packages/ghphone` prints `Added ghphone 0.1.0`, and then it checks: `✓ checked 20 files: no errors`.

## Kente features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `[dependencies]` and `kente add` | `kente.toml` | [Packages](/docs/packages) |
| `kente.lock` | The pinned version | [Packages](/docs/packages#kente-lock) |
| `use "name" { ... }` | `model.kn` | [Packages](/docs/packages#import-in-quotes) |

## Things to try

1. **Use another helper.** Import `isMobile` in a screen through a helper in `model.kn`, and use it to enable **Continue** on the recipients screen.
2. **Read the package guide.** [Packages](/docs/packages#ridge-bank-s-phone-numbers) walks through the same package from the language's side.
