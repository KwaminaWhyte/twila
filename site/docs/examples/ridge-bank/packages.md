---
title: "Ridge Bank: packages"
description: How Ridge Bank depends on the ghphone package. The dependency in twila.toml, the pinned version in twila.lock, the import, and the test that covers it.
---

# Packages

Ridge Bank checks and cleans up Ghana phone numbers with a small package, [ghphone](/examples/ghphone), kept in the repository at `examples/packages/ghphone`. This page is the app's side: how it's added, pinned, imported and tested. The package's own code is on [its page](/examples/ghphone).

**Files:** [`twila.toml`](%GITHUB%/blob/main/examples/bank/twila.toml), [`twila.lock`](%GITHUB%/blob/main/examples/bank/twila.lock), [`model.twl`](%GITHUB%/blob/main/examples/bank/app/model.twl)

## The dependency

<<< @/snippets/examples/ghphone/bank-dependencies.toml

`twila add ghphone --path ../packages/ghphone`, run in `examples/bank`, wrote this, and it wrote `twila.lock`:

<<< @/snippets/examples/full/bank/twila.lock{toml}

The lock file records the exact version and where it came from. Commit it, and don't edit it by hand: `twila add`, `remove` and `install` keep it up to date. A package can also come from git or a registry; see [Where a package comes from](/docs/packages#where-a-package-comes-from).

## The import

<<< @/snippets/examples/ghphone/bank-use.twl

A name in quotes with no `./` is a package. The braces list what `model.twl` uses. Only `model.twl` imports the package. The screens use the bank's own helpers, so a later change of package touches one file:

<<< @/snippets/examples/ghphone/bank-digits.twl

`digits` is used by the send flow for the ten-digit check and the lookup, and by search to match numbers typed with or without spaces. See [Sending money](/examples/ridge-bank/send-money).

## The test

<<< @/snippets/examples/ghphone/bank-test.twl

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

## What the checker says without it

In a copy of the bank folder with the `[dependencies]` lines and `twila.lock` removed, `twila check app/app.twl` stops at the import and suggests the fix:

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

`twila add ghphone --path ../packages/ghphone` prints `Added ghphone 0.1.0`, and then it checks: `✓ checked 20 files: no errors`.

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `[dependencies]` and `twila add` | `twila.toml` | [Packages](/docs/packages) |
| `twila.lock` | The pinned version | [Packages](/docs/packages#twila-lock) |
| `use "name" { ... }` | `model.twl` | [Packages](/docs/packages#import-in-quotes) |

## Things to try

1. **Use another helper.** Import `isMobile` in a screen through a helper in `model.twl`, and use it to enable **Continue** on the recipients screen.
2. **Read the package guide.** [Packages](/docs/packages#ridge-bank-s-phone-numbers) walks through the same package from the language's side.
