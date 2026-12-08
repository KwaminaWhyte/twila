---
title: "Modules"
description: "Split an app into files and import the standard library."
lastUpdated: 1796601600000
prev: {"text":"Entities","link":"/docs/entities"}
next: {"text":"Packages","link":"/docs/packages"}
---

# Modules

Every `.twl` file is a module: `pub` shares a declaration with other files, and `use` brings one in. Ridge Bank's app file imports its model, sample data, screens and widget this way:

<<< @/snippets/bank-uses.twl

`use "./screens/main" { Main }` reads `screens/main.twl` beside this file and brings in its public `Main`. The path is relative to the importing file, not to your terminal.

## Share with `pub`

Only `pub` declarations can be imported. Ridge Bank's `model.twl` shares its helpers:

<<< @/snippets/bank-model-pub.twl

Importing a name that doesn't exist, or isn't `pub`, is E0603. A path to a file that isn't there is E0602.

## One app, many files

An app split into files is one program. The file with the `app` is its entry, and the rest are the files it imports, directly or through others. Files may import each other. Every file sees the app's `theme`, and `app.name` means that app's state from any of them.

`twila dev` sends every file to the preview or phone and reloads when you save any of them. Given a folder, `twila check` checks each app in it with its own files. Given one file inside a folder with a `twila.toml`, it checks that whole app. A `test` lives in the file of the screen it tests: `twila test app/app.twl` runs every test of the app, and `twila test app/screens/send.twl` runs only that file's.

## The standard library

Built-in types and views need no import: `String`, `List`, `Date`, `Text`, `Button` and the rest are always there. Library modules need `use`:

| Module | Gives you |
| --- | --- |
| `http` | `http.get`, `post`, `put`, `delete` and `HttpError`; see [HTTP and JSON](/docs/http-json) |
| `json` | `json.encode` and `json.decode` |
| `files` | `files.read` and `files.write`; see [Storage and files](/docs/storage-files) |
| `storage` | `storage.clear` |
| `time` | `time.sleep` and durations; see [Time and money](/docs/time-money) |
| `money` | `GHS(...)`, `USD(...)` and the other currencies |
| `device` | `device.info()`, the phone's model and OS |

Without the `use`, the checker reports E0102 and offers to add it. The [standard library reference](/docs/standard-library#modules) lists every function.

## Where names come from

Twila looks for a name nearest first: locals in the current block, then the fields and methods of the type you're in, then the state, parameters and functions of the app, screen or component you're in, then the file's own declarations, then imports, then built-ins.

Declarations can be used above the line that declares them; locals can't. A `let` inside a block may reuse an outer name until the block ends. Declaring anything else twice in one place is E0104.

## Packages

Code from someone else comes as a package. `twila add charts` adds it to twila.toml and twila.lock, and you import it in quotes, naming what you use:

<<< @/snippets/bank-ghphone-use.twl

`"ghphone"` reads that package's `lib.twl`, and `"ghphone/prefixes"` would read its `prefixes.twl`. `use ghphone`, without quotes, is E0231: bare names are the standard library's. See [Packages](/docs/packages).

**Next:** add code from git or a folder with [Packages](/docs/packages).
