---
title: "Environments and secrets"
description: "Dev, staging and production values in twila.toml, read as env.name and checked when you build; build-time secrets."
lastUpdated: 1796601600000
prev: {"text":"App configuration","link":"/docs/app-configuration"}
next: {"text":"Analytics and flags","link":"/docs/analytics-flags"}
---

# Environments and secrets

An app talks to a different server in development, in staging and in production. Put each environment's values in the app's `twila.toml`, then `use env` and read them as `env.name`. The checker knows every key and its type, so a typo is an error before the app runs.

## Give the values

`[env]` gives every environment's values; `[env.<name>]` overrides some of them for one environment, such as `dev`, `staging`, `production` or a name of your own:

<<< @/snippets/standalone/settings/twila.toml

A value is text, a whole number, a number or `true`/`false`, and `env.name` has that type: `env.pageSize` is an `Int`, `env.showDebug` a `Bool`.

## Read them

<<< @/snippets/standalone/settings/settings.twl

Ridge Bank makes its client the same way:

<<< @/snippets/bank-env-client.twl

<<< @/snippets/bank-env.toml

## Which environment

| Command | Environment |
| --- | --- |
| `twila dev`, `twila run`, `twila test` | `dev` |
| `twila build android`, `twila build ios` | `production` |
| `twila build android --env staging` | `staging`, or any name you give |
| `twila dev --ios --env production`, `twila run --headless --env production` | `production`, with the real servers |

In `dev`, requests are answered from the app's mocks (`mocks/*.json`), so the app shows their sample data, and `twila dev` says so when it starts. To see real data while developing, add `--env production`: the mocks are dropped unless `--mocks` asks for them. The browser preview and headless runs reach only `http://` servers, so for an `https://` API run it on a phone or the simulator: `twila dev --ios --simulator --env production`.

Tests run in `dev`, so a test can check `env.apiBase`, as the one above does. A key needs a value in the environment built, from `[env]` or that environment's table; if it has none, the build stops and says where to add it. Mistakes in twila.toml itself, such as a key with two types, are reported by `twila check` and stop a build.

twila.toml is part of a dev build, so editing it reloads the app.

## Secrets

An API key doesn't belong in twila.toml. Under `[secrets]`, name the environment variable the build reads it from:

```toml
[secrets]
mapsKey = "RIDGE_MAPS_KEY"     # read when building, never written here
```

`env.mapsKey` is then a `String`. The value comes from that variable, else from a `RIDGE_MAPS_KEY=value` line in `.env.staging` (for the environment built) or `.env` beside twila.toml, in the [project folder](/docs/glossary#project-folder). Keep those files out of git: `twila new` ignores them, and `twila publish-update --new-key` adds `.env` to `.gitignore` when it's missing and makes the file readable by you alone.

In `twila dev`, dev's values travel to the phone with the code. The [dev server](/docs/dev-mode#who-can-reach-the-dev-server) answers only this computer and the iPhone it started.

A release build stops when a secret has no value. A dev build warns and gives `""`:

```text
warning: no value for the secret `mapsKey` (the environment variable `RIDGE_MAPS_KEY`): `env` gives "" for it
```

## What goes into the app

Only the values of the environment built go in, sealed rather than as plain text, so `strings`, grep and secret scanners run over an APK or IPA don't find them. That stops casual copying. It doesn't stop someone who takes the app apart: anything an app can read, its user can read too. A key that must stay secret, such as a payment key or a database password, belongs on your server, which the app calls.

## Mistakes the checker catches

`env.name` with no such key in any `[env]` table is E0220, with a "did you mean" fix:

<<< @/snippets/e0220.txt

Run `twila explain E0220` for a wrong and a right example.

**Next:** see what people do, and turn features on, with [Analytics and flags](/docs/analytics-flags).
