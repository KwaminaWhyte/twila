---
title: "Over-the-air updates"
description: "Ship a new program to installed apps without the stores: signed files on any static host, with channels, staged rollouts and rollback."
lastUpdated: 1796688000000
prev: {"text":"Building for iOS","link":"/docs/ios"}
next: {"text":"Games","link":"/docs/games"}
---

# Over-the-air updates

An over-the-air update sends a new version of your app's Twila program and assets to phones that already have the app, without a store review. `twila publish-update` signs it and writes it to a folder. You upload that folder to any static host: S3, R2, GitHub Releases or your own web server. Apps check it at launch and when they come back, and run the update at their next launch.

There's no service to sign up for. Channels, staged rollouts and rollbacks are edits to a signed `manifest.json`, made with `twila updates`.

## Set it up

Add `[updates]` to twila.toml with the address apps will check:

```toml
[updates]
url = "https://updates.example.com/split"
```

Then make a signing key:

```sh
twila publish-update --new-key split.twl
```

```text
Made an update key: the public half is in twila.toml, the private half in .env as TWILA_UPDATE_KEY.
Keep that one secret and safe (a password manager, your CI's secrets): without it there are no more updates for apps built with this key.
```

twila.toml now has the public half:

```toml
[updates]
key = "cc2645b502c18f52eb7532aa975d66cb581604427adf9a53279dbfee8d95efd6"
url = "https://updates.example.com/split"
```

| Key | Sets |
| --- | --- |
| `url` | Where the update files live. `https://`, or `http://localhost` for trying it out |
| `key` | The public half of the signing key, which `--new-key` writes. Apps built with it take only updates signed with the private half |
| `signingKey` | The environment variable, or `.env` line, the private half is read from. `TWILA_UPDATE_KEY` unless you say |
| `channel` | The channel builds follow. Without it, the environment built: `production`, or `staging` with `--env staging` |

Keep `.env` out of git. In CI, set the variable instead. Lose the private key and apps built with its public half can't take another update until a store update gives them a new key.

Release builds (`twila build android`, `twila build ios`) put the url, the public key, the channel, the app's version and a hash of its native parts into the app. Updates reach release builds only; dev builds reload from [`twila dev`](/docs/dev-mode).

## Publish an update

```sh
twila publish-update split.twl
```

```text
Update 1 for 1.0.0 (apps from 1.0.0): 3 KB, on production for 100 % of phones (edit 1)
Upload build/updates/split to https://updates.example.com/split/: the bundle first, then production/manifest.json.
Apps check https://updates.example.com/split/production/manifest.json at launch and when they come back, and take it at the next launch.
```

It builds the release program, packs it with the `assets` folder, signs it, and points a channel at it. The folder it writes is what goes on the host, as it is:

| File | Is |
| --- | --- |
| `update-1.kub` | The bundle: the program and assets |
| `update-1.json` | What the update is: its version, the app version it came from, its hash |
| `production/manifest.json` | Signed: which update production phones run, and on how many |
| `production/history` | The versions the channel has pointed at, for `rollback` |

Upload the bundle first, then the manifest, so a phone never reads a manifest whose bundle isn't there yet.

| Option | Does |
| --- | --- |
| `--channel staging` | Points that channel at the update, not the default one |
| `--rollout 25` | Only 25 % of phones take it |
| `--min-host 1.2.0` | The oldest app version it runs on; the app's `version` in twila.toml unless you say |
| `--env staging` | Builds with that environment's [values](/docs/environments) |
| `--out DIR` | Writes somewhere other than `build/updates/<app>` |

Each update gets the next number. The history of a channel lives in this folder, so publish from a copy of what you uploaded, or keep the folder in the bucket and sync it.

## Channels, rollouts and rollbacks

Each command signs a new manifest for one channel. Upload that channel's `manifest.json` again afterwards.

```sh
twila publish-update split.twl --channel staging
twila updates promote 1 --to production --rollout 25 split.twl
twila updates rollout 100 split.twl
twila updates list split.twl
```

```text
Update 1 for 1.0.0 (apps from 1.0.0): 3 KB, on staging for 100 % of phones (edit 1)
Upload build/updates/split to https://updates.example.com/split/: the bundle first, then staging/manifest.json.
Apps check https://updates.example.com/split/staging/manifest.json at launch and when they come back, and take it at the next launch.
production now runs update 1 on 25 % of phones (edit 1). Upload production/manifest.json again.
production now runs update 1 on 100 % of phones (edit 2). Upload production/manifest.json again.
Updates:
  1  for app 1.0.0 (from 1.0.0), 3 KB
Channels:
  production: update 1, 100 % of phones, edit 2
  staging: update 1, 100 % of phones, edit 1
```

If something is wrong with an update, go back:

```sh
twila updates rollback split.twl
```

```text
production now runs the program built into the app on 100 % of phones (edit 3). Upload production/manifest.json again.
```

Production had run nothing but update 1, so it goes back to the program built into the app.

| Command | Does |
| --- | --- |
| `twila updates list [app]` | Every update, and what each channel runs |
| `twila updates promote <version> --to <channel> [app] [--rollout PCT]` | Points a channel at an update, such as one tried on staging |
| `twila updates rollout <pct> [app] [--channel C]` | Changes how many phones take the channel's update; `production` unless you say |
| `twila updates rollback [app] [--channel C]` | Goes back to the update the channel ran before |
| `twila updates rollback [app] --to 0` | Goes back to the program built into the app |

Each takes `--out DIR` too.

The examples here use `split.twl`, a lone app file. In a [project folder](/docs/glossary#project-folder), leave the file out of `publish-update` and `updates`: they find `app/app.twl`, and twila.toml, `.env` and `assets/` beside `app/`.

**Channels.** A phone reads `<url>/<channel>/manifest.json` for its own channel and refuses a manifest for another one. A staging build follows `staging`, so you can try an update there before you promote it.

**Rollouts.** Each install picks a number from 0 to 99 once, and takes an update when its number is below the rollout. Widening the rollout reaches more phones; nobody who has the update loses it.

**Rollbacks.** Every manifest has an edit number that only goes up. A phone acts on a manifest only when its edit number is later than the last one it acted on, and then runs the version it names, even an older one, or the built-in program. So an old manifest served again can't take phones backwards, and nobody without the key can roll anyone back.

## On the phone

1. At launch, and when the app comes back, it fetches its channel's manifest.
2. It checks the signature, the edit number, the channel, the rollout, and that the update fits this app (below).
3. It downloads the bundle and checks its signature, hash and size.
4. At the next launch the update runs. The one before is kept.

The checks run in Twila's own runtime; Swift and Kotlin only download. The update is checked again at every launch. An update runs on Twila's VM, a little slower than the store build's compiled code, until the next store build.

**Crash rollback.** Each launch of a new update counts as a try until its first screen draws without a crash. An update that has two tries without that is rolled back to the one before, or to the built-in program, and never taken again. A program the runtime can't read, or one that stops the runtime before its first screen, is rolled back at the next launch.

**What the signature protects.** Only a manifest signed with your key is read, and only a bundle with the hash and size it names is kept; file names in a bundle can't leave its folder. An old signed manifest served again is ignored once the phone has acted on a later one. A phone that has never checked has no edit number yet, so serve updates over HTTPS.

## Store rules

An update changes only the app's Twila program and its assets. Apple's guideline 3.3.2 and Google Play's rules allow that, because the code runs in the app's own runtime and changes no native code. Don't use updates to change what the store reviewed the app to be.

What an update can't change:

- Native code: your `native/` Swift and Kotlin, a package's, and the generated bindings
- Permissions and their reasons
- The link scheme and domains
- The native libraries built in: the game renderer, Lottie, Play's review library, Jetpack Compose

Each release build records these in `.twila/hosts/<version>.txt` in the [project folder](/docs/glossary#project-folder). `twila publish-update` compares the update with the record for `--min-host` and refuses one that differs, with E0234, saying what changed. `twila explain E0234` shows one:

```text
error[E0234]: this update changes what only a store build can
  file native/ios/Wallet.swift 3f2a91c0
  permission camera To scan a QR code to pay
```

Ship those as a new version through the stores instead. The phone checks too. It refuses:

- an update whose native hash isn't its own
- one that needs a newer app than it is (`minHost`)
- one made from an older app version than its own, whose built-in program is newer

## Mistakes the tools catch

| Code | Means |
| --- | --- |
| E0234 | The update changes what only a store build can: see above |
| E0235 | The signing key is missing, isn't a key, or doesn't match `key` in twila.toml |

With no key set, publishing stops before it builds:

```text
error[E0235]: there's no update signing key: set TWILA_UPDATE_KEY (or a line `TWILA_UPDATE_KEY=...` in .env beside twila.toml)
```

A release build of an app with `[updates]` but no `key` stops with E0235 too, and says to run `--new-key`. Run `twila explain E0234` or `E0235` for more.

## Not yet

There's no test call that fakes an update yet. The verify, refuse, rollout and rollback rules are covered by Twila's own Rust tests. Asset updates send the whole `assets` folder. A failed download waits for the next launch or resume. A hosted dashboard could sit on these same files later; apps wouldn't change.

**Next:** draw a game with [Games](/docs/games).
