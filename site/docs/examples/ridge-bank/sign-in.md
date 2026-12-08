---
title: "Ridge Bank: sign-in and security"
description: How Ridge Bank signs a person in with a PIN, unlocks with Face ID or a fingerprint, offers Continue with Apple and Google, and keeps the session in the Keychain.
prev: { text: "Ridge Bank: overview", link: /examples/ridge-bank }
---

# Sign-in and security

The first screen Ridge Bank shows. A person signs in with their phone number and a 4-digit PIN, or with an Apple or Google account. After that, Face ID or a fingerprint can unlock the app until they sign out.

**Files:** [`screens/signin.twl`](%GITHUB%/blob/main/examples/bank/app/screens/signin.twl), parts of [`app.twl`](%GITHUB%/blob/main/examples/bank/app/app.twl), [`screens/profile.twl`](%GITHUB%/blob/main/examples/bank/app/screens/profile.twl) and [`twila.toml`](%GITHUB%/blob/main/examples/bank/twila.toml)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-signin.webp" alt="Ridge Bank's sign-in screen with a phone number, a PIN field, a greyed Sign in button and Continue with Apple and Google buttons." width="390" height="848" loading="lazy"><figcaption>Sign-in on the iOS simulator. Sign in stays grey until the PIN has 4 digits.</figcaption></figure>
</div>

::: warning A demonstration
The PIN is compared on the phone with `"1234"`, and the "session" is a hash made on the phone. A real bank checks the PIN and the Apple or Google token on its server. The wrong-PIN message mentions a lockout, but the example has no lockout timer.
:::

## Try it

```sh
twila dev --web examples/bank
```

Type `1234` in the PIN field and press Return or tap **Sign in**. Try `12` to see the short-PIN error, and `9999` for a wrong PIN.

## The screen's state

<<< @/snippets/examples/bank-signin/state.twl

`SignIn` is a `screen` with three values: the phone number (filled in, as if the phone remembered it), the PIN typed so far, and an error to show.

## The fields

<<< @/snippets/examples/bank-signin/fields.twl

Each `TextField` takes arguments that make it a good form field on a phone:

- `keyboard: .phone` and `.number` choose the keyboard.
- `autofill: .phone` lets the phone offer its own number.
- `mask: "### ### ####"` spaces the number as it's typed; `"####"` stops the PIN at four digits.
- `secure: true` hides the PIN.
- `error:` shows a message under the field, or nothing when it's `none`.
- `submit:` runs when the person presses Return.

The **Sign in** button is enabled only when `pin.count == 4`. See [Views and layout](/docs/views) and [Built-in views](/docs/built-in-views).

## Checking the PIN

<<< @/snippets/examples/bank-signin/sign-in.twl

A short PIN gets one message, a wrong one another, and the PIN field is cleared. For the right PIN, the app stores a session and enters. `crypto.sha256` comes from `use crypto` at the top of the file.

## Keeping the session in the Keychain

The session lives on the app, in `app.twl`:

<<< @/snippets/examples/bank-signin/secure-state.twl

`secure stored state` is saved in the iOS Keychain or the Android Keystore, not in ordinary storage. It survives restarts, so the next launch knows this phone has signed in before. See [Secure storage and biometrics](/docs/secure-storage).

## Unlock with Face ID or a fingerprint

<<< @/snippets/examples/bank-signin/biometrics.twl

The unlock button only shows when both are true: there's a saved session, and `Biometrics.kind()` says the phone has Face ID or a fingerprint set up. `await Biometrics.check(reason:)` shows the phone's own prompt and gives back `true` or `false`. A failure points the person to the PIN.

<<< @/snippets/examples/bank-signin/enter.twl

`unlockLabel` uses `match` so the button says "Face ID" or "fingerprint" to match the phone. `enter()` marks the app signed in, draws the home screen [balance widget](/examples/ridge-bank/widgets) and uses `replace Main()`, so Back can't return to sign-in.

## Continue with Apple or Google

The providers are named in `twila.toml`:

<<< @/snippets/examples/bank-signin/auth.toml

On the screen, each button only shows where that provider works. Sign in with Apple, for example, is iPhone only:

<<< @/snippets/examples/bank-signin/auth-buttons.twl

<<< @/snippets/examples/bank-signin/continue-with.twl

`Auth.signIn(provider)` opens the provider's own sign-in and gives back one of three things:

- An error: the `catch` logs it and shows a message.
- `none`: the person closed the page. Nothing changes, and that's not an error.
- A credential `w`: the app keeps it in `app.linked` (also `secure stored state`) and enters.

See [Sign-in with Apple, Google and OAuth](/docs/sign-in).

## Lock and sign out

On Profile, two buttons end the session in different ways:

<<< @/snippets/examples/bank-signin/lock.twl

**Lock** goes back to sign-in but keeps the session, so Face ID can unlock again. **Sign out** forgets the session and the linked account too. Profile also shows which Apple or Google account is linked.

## The tests

<<< @/snippets/examples/bank-signin/test-pin.twl

`submit("PIN")` presses Return in that field. Tests can also act as the phone's Face ID:

<<< @/snippets/examples/bank-signin/test-face-id.twl

`biometrics(.pass)` or `.reject` sets how the next check answers, and `kind: .fingerprint` sets which kind the phone has. And as Apple or Google:

<<< @/snippets/examples/bank-signin/test-google.twl

`willSignIn("google", email: ...)` makes the next sign-in succeed as that person; `outcome:` can be `.cancel`, `.reject` or `.unavailable`. `handedOff()` lists what the app handed to the phone, here `"sign in with google"`. Run this screen's tests:

```sh
twila test examples/bank/app/screens/signin.twl
```

```text
examples/bank/app/app.twl
  screens/signin.twl
    ✓ the right PIN opens Home (11 ms)
    ✓ return on the PIN signs in (5 ms)
    ✓ a phone number is spaced as it's typed (0 ms)
    ✓ a wrong PIN says what happens next (0 ms)
    ✓ a card link waits for sign-in, then opens the card (8 ms)
    ✓ the sign-in screen and its PIN error look as saved (0 ms)
    ✓ Face ID unlocks the app after it locks (18 ms)
    ✓ a failed Face ID falls back to the PIN (13 ms)
    ✓ Face ID isn't offered without a session or without Face ID (26 ms)
    ✓ Continue with Google signs in without the PIN (13 ms)
    ✓ Continue with Apple signs in too (5 ms)
    ✓ closing the Google page leaves sign-in as it was (0 ms)
    ✓ a refused sign-in points to the PIN (0 ms)
    ✓ Apple isn't offered where the phone can't do it (0 ms)
    ✓ in French, sign-in is in French (7 ms)
    ✓ a short PIN is explained in French (0 ms)
    ✓ a payment alert tapped while the app was closed opens its receipt after sign-in (16 ms)
    ✓ a payment alert adds the money, and tapping it opens the receipt (12 ms)
    ✓ a refresh puts older payments under newer ones (34 ms)
✓ 19 passed
```

The snapshot test is explained in [Tests and snapshots](/examples/ridge-bank/tests#snapshots), the French ones in [Localization](/examples/ridge-bank/localization), and the payment alert ones in [Push and background](/examples/ridge-bank/push-background). The last one checks the order of payments after a refresh; see [Payments and activity](/examples/ridge-bank/payments-activity).

## Twila features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| Form fields: `mask:`, `secure:`, `error:`, `submit:` | PIN and phone | [Built-in views](/docs/built-in-views) |
| `secure stored state` | `session`, `linked` | [Secure storage and biometrics](/docs/secure-storage) |
| `Biometrics.kind()`, `Biometrics.check` | Unlock | [Secure storage and biometrics](/docs/secure-storage#unlock-with-face-id-or-a-fingerprint) |
| `Auth.available`, `Auth.signIn`, `[auth.*]` | Apple and Google | [Sign-in](/docs/sign-in) |
| `replace` | Entering the app | [Navigation and screens](/docs/navigation) |
| `biometrics`, `willSignIn`, `handedOff` in tests | The tests | [Tests](/docs/tests#face-id-and-fingerprints) |

## Things to try

1. **Change the demo PIN** in `signIn()`. Nine tests fail, because they enter `1234`; the failure shows what the screen showed instead.
2. **Show how many tries are left.** Add a `state tries = 3`, count it down on a wrong PIN, and put it in the message.
3. **Drive it.** With the preview running, `twila drive type PIN 1234` then `twila drive tap "Sign in"` from another terminal. See [Driving an app](/docs/drive).

## Full source

::: details screens/signin.twl
<<< @/snippets/examples/full/bank/app/screens/signin.twl
:::

::: details screens/profile.twl
<<< @/snippets/examples/full/bank/app/screens/profile.twl
:::
