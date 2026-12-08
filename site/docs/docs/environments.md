---
title: "Environments and secrets"
description: "Dev, staging and production values in kente.toml, read as env.name and checked when you build; build-time secrets."
lastUpdated: 1796601600000
prev: {"text":"App configuration","link":"/docs/app-configuration"}
next: {"text":"Analytics and flags","link":"/docs/analytics-flags"}
---

# Environments and secrets

An app talks to a different server in development, in staging and in production. Put each environment's values in the app's `kente.toml`, then `use env` and read them as `env.name`. The checker knows every key and its type, so a typo is an error before the app runs.

## Give the values

`[env]` gives every environment's values; `[env.<name>]` overrides some of them for one environment, such as `dev`, `staging`, `production` or a name of your own:

<<< @/snippets/standalone/settings/kente.toml

A value is text, a whole number, a number or `true`/`false`, and `env.name` has that type: `env.pageSize` is an `Int`, `env.showDebug` a `Bool`.

## Read them

<<< @/snippets/standalone/settings/settings.kn

Ridge Bank makes its client the same way:

<<< @/snippets/bank-env-client.kn

<<< @/snippets/bank-env.toml

## Which environment

| Command | Environment |
| --- | --- |
| `kente dev`, `kente run`, `kente test` | `dev` |
| `kente build android`, `kente build ios` | `production` |
| `kente build android --env staging` | `staging`, or any name you give |

Tests run in `dev`, so a test can check `env.apiBase`, as the one above does. A key needs a value in the environment built, from `[env]` or that environment's table; if it has none, the build stops and says where to add it. Mistakes in kente.toml itself, such as a key with two types, are reported by `kente check` and stop a build.

kente.toml is part of a dev build, so editing it reloads the app.

## Secrets

An API key doesn't belong in kente.toml. Under `[secrets]`, name the environment variable the build reads it from:

```toml
[secrets]
mapsKey = "RIDGE_MAPS_KEY"     # read when building, never written here
```

`env.mapsKey` is then a `String`. The value comes from that variable, else from a `RIDGE_MAPS_KEY=value` line in `.env.staging` (for the environment built) or `.env` beside kente.toml, in the [project folder](/docs/glossary#project-folder). Keep those files out of git: `kente new` ignores them, and `kente publish-update --new-key` adds `.env` to `.gitignore` when it's missing and makes the file readable by you alone.

In `kente dev`, dev's values travel to the phone with the code. The [dev server](/docs/dev-mode#who-can-reach-the-dev-server) answers only this computer and the iPhone it started.

A release build stops when a secret has no value. A dev build warns and gives `""`:

```text
warning: no value for the secret `mapsKey` (the environment variable `RIDGE_MAPS_KEY`): `env` gives "" for it
```

## What goes into the app

Only the values of the environment built go in, sealed rather than as plain text, so `strings`, grep and secret scanners run over an APK or IPA don't find them. That stops casual copying, not a person who takes the app apart: anything an app can read, its user can. A key that must stay secret, such as a payment key or a database password, belongs on your server, which the app calls.

## Mistakes the checker catches

`env.name` with no such key in any `[env]` table is E0220, with a "did you mean" fix:

<<< @/snippets/e0220.txt

Run `kente explain E0220` for a wrong and a right example.

**Next:** hear what people do, and turn features on, with [Analytics and flags](/docs/analytics-flags).
