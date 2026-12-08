---
title: "Packages"
description: "Add Kente code from git, a folder or a registry with kente add, import it in quotes, and pin it in kente.lock."
lastUpdated: 1796688000000
prev: {"text":"Modules","link":"/docs/modules"}
next: {"text":"Views and layout","link":"/docs/views"}
---

# Packages

A package is Kente code someone else wrote, in a folder with its own `kente.toml`: helpers, components, and native Swift and Kotlin if it needs them. `kente add` puts it in your app's kente.toml and pins the exact version in `kente.lock`. You import it like a file, in quotes, naming what you use (ADR-035).

```sh
kente add charts                     # the newest version in the registry
kente add charts@^1.2                # a version range
kente add charts --git https://github.com/kente-pkgs/charts
kente add charts --git https://github.com/kente-pkgs/charts --tag v1.2.0
kente add shared --path ../shared    # a folder on this computer
```

Fetching uses `git`, so it needs `git` on the computer. There's no hosted service to sign up for.

## A whole example

`tally` is a package with two files. Its kente.toml names it:

<<< @/snippets/standalone/tally/kente.toml

Its entry is `lib.kn`. Only what it marks `pub` can be imported:

<<< @/snippets/standalone/tally/lib.kn

Another file in the package is reached by its name:

<<< @/snippets/standalone/tally/tips.kn

The app beside it ran `kente add tally --path ../tally`, which wrote this kente.toml:

<<< @/snippets/standalone/split/kente.toml

and this kente.lock:

<<< @/snippets/standalone/split/kente.lock{toml}

Then the app imports what it uses:

<<< @/snippets/standalone/split/split.kn

`use "tally" { share }` reads the package's `lib.kn`. `use "tally/tips" { tip }` reads its `tips.kn`. A path that starts with `./` or `../` is always a file of your own, and a bare name such as `use money` is always the standard library.

## Import in quotes

| Import | Reads |
| --- | --- |
| `use "./model" { Payee }` | `model.kn` beside this file |
| `use "charts" { Sparkline }` | The package `charts`, its `lib.kn` |
| `use "charts/bars" { Bars }` | The package `charts`, its `bars.kn` |
| `use http` | The standard library module `http` |

`pub` works the same in a package as in your own files: see [Modules](/docs/modules#share-with-pub). A package's lines are checked with your app's, so a mistake in a package shows up in `kente check` with the package's file and line.

## Where a package comes from

`kente add` writes one line under `[dependencies]` in kente.toml:

| Written | Means |
| --- | --- |
| `charts = "^1.2"` | From the registry: the newest version that fits the range |
| `charts = { git = "https://...", tag = "v1.2.0" }` | That tag of a git repository |
| `charts = { git = "https://...", rev = "<commit>" }` | That commit |
| `charts = { git = "https://...", version = "^1.2" }` | The newest tag that fits the range |
| `shared = { path = "../shared" }` | A folder on this computer, relative to kente.toml |

A version is a git tag, written `v1.2.0` or `1.2.0`. From the registry or an untagged git repository, `kente add charts` with no range writes `^` and the version it chose, such as `"^1.2.0"`. `kente add <git URL>` reads the package's name from its own kente.toml.

### The registry

The registry is a git repository, or a folder, with one `<name>.toml` per package. Each says where the package lives:

```toml
git = "https://github.com/kente-pkgs/charts"
```

The package's versions are that repository's tags. Name the registry in your app's kente.toml:

```toml
[registry]
index = "https://github.com/your-team/kente-index"
```

Without `[registry]`, `kente add charts` stops and asks for `--git`, `--path` or an index. A public default registry can come later without changing apps.

## Versions

Ranges are written as in Cargo:

| Range | Takes |
| --- | --- |
| `^1.2` or `1.2` | 1.2.0 and up, below 2.0.0 |
| `~1.2.3` | 1.2.3 and up, below 1.3.0 |
| `=1.2.3` | Only 1.2.3 |
| `>=1.2, <2` | Both conditions |

A program has one version of each package. Kente picks the newest that fits every range that asks for it, from your app and from the packages it uses, and keeps the version kente.lock has while it still fits.

## kente.lock

`kente add`, `kente remove` and `kente install` write `kente.lock`. It lists every package, its version, where it came from and, for git, the exact commit, and what each package uses. Commit it with the app, so every computer and every build uses the same code. Don't edit it by hand.

Ridge Bank uses a package of Ghana phone-number helpers from a folder beside it:

<<< @/snippets/bank-dependencies.toml

<<< @/snippets/bank-kente-lock.toml

| Command | Does |
| --- | --- |
| `kente add <name>[@range]` | Adds a package, or changes its range, and writes kente.toml and kente.lock |
| `kente remove <name>` | Takes a package out of both |
| `kente install` | Fetches every package kente.toml asks for and writes kente.lock: after a clone, or after editing `[dependencies]` by hand |

When no version fits, nothing is written: kente.toml and kente.lock stay as they were.

Both files are in the app's [project folder](/docs/glossary#project-folder): beside `app/` in a project `kente new` made. Run these commands there or in any folder below it, `app/` included: they use the nearest kente.toml.

Git checkouts are kept in `~/.kente/packages/<name>/<commit>`; set `KENTE_CACHE` to keep them elsewhere. `kente check`, `run`, `dev`, `test` and the builds fetch what kente.lock pins and the cache doesn't have yet. In `kente dev` on a phone, the package files travel with your own.

Because `kente check` fetches what a lock pins, kente.lock is checked before git sees it: package names are package names, a git package has a full commit, and its address is `https://`, `ssh://`, `git://`, `file://`, `user@host:path` or a folder on this computer. Anything else (an address git would read as an option, `ext::` commands) stops with an error and nothing is fetched. The commit pins the code: git checks every file against it.

## Ridge Bank's phone numbers

The `ghphone` package is a folder with a kente.toml:

<<< @/snippets/ghphone-kente.toml

Its `lib.kn` shares three functions, and keeps the network prefixes in a file of its own:

<<< @/snippets/ghphone-lib.kn

Ridge Bank's `model.kn` imports the three:

<<< @/snippets/bank-ghphone-use.kn

and its own `digits` hands on to the package:

<<< @/snippets/bank-digits.kn

A test in `model.kn` checks the package as the app uses it:

<<< @/snippets/bank-ghphone-test.kn

## Native code in a package

A package can carry Swift and Kotlin for its [native modules and views](/docs/native-modules), in the same folders an app uses:

| Folder in the package | Holds |
| --- | --- |
| `native/ios/*.swift` | Swift, compiled into the app by `kente build ios` |
| `native/android/*.kt` | Kotlin, compiled into the app by `kente build android` |

The package declares its `extern module` or `extern component` in its `.kn` files, as an app would. Release builds compile each package's native files with the app's. Two native files with one name, in the app and a package or in two packages, stop the build and say which to rename.

## Mistakes the checker catches

`use` with a package's bare name is E0231. The fix writes the quoted form with the package's `pub` names:

<<< @/snippets/e0231.txt

A package that kente.toml asks for and kente.lock doesn't have is E0232, at each import:

<<< @/snippets/e0232.txt

When the ranges that ask for a package don't overlap, `kente add` and `kente install` stop with E0233, listing who wants what and which versions exist. Two packages that name one package from different places, such as a git repository and a folder, conflict too.

<<< @/snippets/e0233.txt

Run `kente explain E0231`, `E0232` or `E0233` for more.

## Not yet

No hosted registry, no package signing, and no checksums in kente.lock beyond the git commit, which pins the content.

**Next:** start building screens with [Views and layout](/docs/views).
