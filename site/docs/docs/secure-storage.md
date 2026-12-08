---
title: "Secure storage and biometrics"
description: "Keep a session token or PIN in the Keychain or Keystore, and unlock with Face ID or a fingerprint."
lastUpdated: 1796688000000
prev: {"text":"Local database","link":"/docs/local-database"}
next: {"text":"Sign-in with Apple, Google and OAuth","link":"/docs/sign-in"}
---

# Secure storage and biometrics

For secrets, add one word: `secure stored state` keeps a value in the phone's keystore instead of the app's storage. `Biometrics` asks for Face ID, Touch ID or a fingerprint before the app shows what's behind it (ADR-023).

## Keep a secret

Ridge Bank keeps its session token on the `app`:

<<< @/snippets/bank-secure-session.twl

It reads, changes and survives a restart like [stored state](/docs/state#pick-a-declaration). Only where it lives differs:

| Platform | Where |
| --- | --- |
| iOS | The Keychain, readable after the phone's first unlock, on this device only |
| Android | Private storage, encrypted with an AES key kept in the Android Keystore |
| Tests, previews, `twila dev --web` | Memory: every `launch(...)` starts without it, on a phone too, so the phone's own Keychain is left alone |

- Setting it to `none` removes it. `storage.clear()` clears it too.
- Deleting the app deletes it, on iOS as well: the first launch after an install clears the app's Keychain items.
- Values are never logged.

It holds plain data: text, numbers, records, enums and lists of them. An entity or a function can't be kept there ([E0213](#mistakes-the-checker-catches)). Keep secrets small, such as a token or a PIN; bigger data belongs in stored state or [files](/docs/storage-files).

## Unlock with Face ID or a fingerprint

| Call | Gives |
| --- | --- |
| `Biometrics.kind()` | `.face`, `.fingerprint`, or `none` when the phone has nothing set up |
| `await Biometrics.check(reason: "Unlock Ridge Bank")` | `true` when it's the person; `false` when it isn't, they cancel, or nothing is set up |

`reason:` shows under the phone's prompt. `check` gives a `Bool`, not an error, because the app does the same thing whatever went wrong: it falls back to its own PIN or password. Use `kind()` to decide whether to offer it at all.

Ridge Bank's sign-in screen offers it once someone has signed in on this phone:

<<< @/snippets/bank-unlock.twl

Its Lock button keeps the session, so Face ID can open the app again; Sign out sets `app.session = none`, and the button goes.

On iOS, Twila uses LocalAuthentication, and the build writes `NSFaceIDUsageDescription` into Info.plist. On Android 9 and later it uses the platform's `BiometricPrompt`; Android 8 and older answer `none`.

## A whole example

This program keeps a session, locks, and unlocks with Face ID or a fingerprint. Its tests cover a pass, a reject, a phone with nothing set up and a sign-out:

<<< @/snippets/standalone/secure.twl

## Test it

Tests can't look at a face, so a test says how the check turns out:

| Call | From then on |
| --- | --- |
| `app.biometrics(.pass)` | `check` gives `true`; `kind()` is `.face` |
| `app.biometrics(.reject)` | `check` gives `false`, as for the wrong face or a cancel |
| `app.biometrics(.unavailable)` | `kind()` is `none` and `check` gives `false`; the default, as in a preview |
| `app.biometrics(.pass, kind: .fingerprint)` | The same, with a fingerprint reader |

Views that ask `Biometrics` draw again at once. Ridge Bank signs in, locks, and unlocks:

<<< @/snippets/bank-unlock-test.twl

Each `launch` starts with no secure values, so a test signs in first.

## Mistakes the checker catches

| Code | Means |
| --- | --- |
| E0133 | `secure` state must also be `stored`. The fix-it writes `secure stored state` |
| E0213 | `secure stored state` keeps plain data, not an entity, a function or a view. Keep the token, or the entity's id |

```text
error[E0133]: `secure` state must also be `stored`

   ┌─ E0133_secure_without_stored.twl:2:3
   │
 2 │   secure state token: String? = none
   │   ^^^^^^ only stored state is kept, so only stored state can be kept safe
   │
help: write `secure stored state`
   │
 2 │   secure stored state token: String? = none
   │
   = more: twila explain E0133
```

`secure` is a contextual word: it only means this before `stored state`, so you can still name a value `secure`.

## What it doesn't do

It isn't a sign-in service: for Google, Apple or your own OpenID Connect provider, see [Sign-in](/docs/sign-in), which keeps its `Credential` here. Biometrics only says the person is the phone's owner; your server still decides what the token allows. Check the prompt on a real iPhone and Android phone before you ship.

**Next:** let people sign in with Google or Apple in [Sign-in](/docs/sign-in).
