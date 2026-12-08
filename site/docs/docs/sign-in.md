---
title: "Sign-in with Apple, Google and OAuth"
description: "Auth.signIn through the phone's browser with PKCE, Sign in with Apple on an iPhone, providers in twila.toml, refresh, and willSignIn in tests."
lastUpdated: 1796688000000
prev: {"text":"Secure storage and biometrics","link":"/docs/secure-storage"}
next: {"text":"Time and money","link":"/docs/time-money"}
---

# Sign-in with Apple, Google and OAuth

`Auth` lets a person sign in with an account they already have: Google, Apple, or any OpenID Connect provider (ADR-033). It is built in, with no import. You name the providers in twila.toml, call `Auth.signIn("google")`, and get back who signed in and their tokens. There's no native code of your own and no library to add.

| Call | Gives |
| --- | --- |
| `await Auth.signIn(provider)` | A `Credential`, or `none` when the person closed the page. Fails with `AuthError` when the provider says no |
| `await Auth.refresh(credential)` | A new `Credential` with fresh tokens, without asking the person. Fails with `AuthError` |
| `Auth.available(provider)` | `true` when this phone can sign in with it |

A provider is the text twila.toml names it by: `"google"`, `"apple"`, or your own, such as `"club"`.

## A whole example

A club app offers three ways in, keeps the person signed in between launches, and renews their tokens:

<<< @/snippets/standalone/club/club.twl

Its twila.toml:

<<< @/snippets/standalone/club/twila.toml

The tests never open a browser. `willSignIn(...)` says how each sign-in turns out; see [Test it](#test-it).

## Name the providers in twila.toml

Each provider is an `[auth.<name>]` table. Google and Apple are built in, so they need little:

| Table | Needs |
| --- | --- |
| `[auth.google]` | `client`: a client id from Google Cloud's console. An iOS-type client id works on both phones |
| `[auth.apple]` | Nothing. On an iPhone it uses the app's own id. Only `scopes` may be set |
| `[auth.<name>]` for anything else | `client`, and an `issuer` (its addresses are read from `<issuer>/.well-known/openid-configuration`) or both `authorize` and `token` |

Every key a table takes:

| Key | Sets |
| --- | --- |
| `client` | The app's client id with the provider |
| `ios`, `android`, `web` | A different client id on that platform; `client` unless you say. `web` is the web preview's |
| `issuer` | The provider's https address, for OpenID Connect discovery |
| `authorize`, `token` | Its sign-in and token addresses, when it has no discovery |
| `scopes` | What to ask for, separated by spaces. `openid email profile` for Google, `name email` for Apple, `openid profile email` for others. Add `offline_access` for a refresh token where the provider wants it |
| `redirect` | Where sign-in comes back to, in the app's own scheme |

Where the browser comes back to:

- **Google:** its client id reversed, as Google wants: `com.googleusercontent.apps.1234-abcd:/oauthredirect`.
- **Others:** `<scheme>:/auth`, from `scheme` under `[app]`, so `club:/auth`. `redirect = "club://done"` in a table, or under a plain `[auth]`, sets another.

Register that address with the provider. `twila build ios` and `twila build android` register every redirect scheme with the phone (iOS URL types, Android intent filters), and `twila build ios` adds the Sign in with Apple capability for an app with `[auth.apple]`.

## What comes back

`Credential` is a built-in record:

| Field | Is |
| --- | --- |
| `provider` | The `[auth.<name>]` it came from: `"google"` |
| `user` | The provider's id for the person, the same every time |
| `email`, `name` | `String?`. Apple gives them the first time only |
| `idToken` | `String?`: an OpenID Connect id token. Send it to your server, which checks it with the provider |
| `accessToken` | What calls the provider's own APIs. Empty from Apple |
| `refreshToken` | `String?`: lets `Auth.refresh` get new tokens |
| `expires` | `Date?`: when the access token stops working |
| `code` | `String?`: Sign in with Apple's one-time code, for your server to exchange |

`AuthError` has a `message`, such as `google said no`. Closing the page isn't an error: `signIn` gives `none`, and the app carries on as it was.

Twila reads `user`, `email` and `name` from the id token but doesn't check its signature. That's your server's job, which is why `idToken` is there. Don't treat a `Credential` as proof of who someone is until your server has checked it.

## Ridge Bank's sign-in

Ridge Bank's sign-in screen offers Apple and Google under its PIN. Its twila.toml:

<<< @/snippets/bank-auth.toml

The buttons show only where the phone can do it:

<<< @/snippets/bank-auth-buttons.twl

Both call one function. A failure points back to the PIN; a closed page changes nothing:

<<< @/snippets/bank-auth-continue.twl

The credential is kept on the `app` in [`secure stored state`](/docs/secure-storage), so the person stays signed in after a restart:

<<< @/snippets/bank-auth-linked.twl

Profile shows who it is, and Sign out sets `app.linked = none`:

<<< @/snippets/bank-auth-profile.twl

## Stay signed in

Keep the `Credential` in `secure stored state`, as above. When the access token runs out (`expires`), call `Auth.refresh(credential)` and keep what it gives. If the provider says no, sign the person in again, as the club app's Renew does.

`refresh` needs a refresh token. Google gives one; many providers only do with the `offline_access` scope. Apple gives the app none: your server renews Apple's tokens with the `code`, so `Auth.refresh` fails for an Apple credential.

## On each platform

The runtime runs the whole protocol the same way everywhere: OAuth 2.0 with PKCE (an S256 challenge from 32 random bytes), `state` and `nonce` checks, discovery, and the code traded for tokens through its own `http`, so [mocks](/docs/tests#mock-requests-and-native-calls) and offline apply. The phone only shows the page:

| Where | Shows |
| --- | --- |
| iOS | `ASWebAuthenticationSession` for Google and other providers; Apple's own sheet (AuthenticationServices) for Sign in with Apple |
| Android | A Custom Tab, opened with a plain intent, so no library is added. Google uses it too |
| Web preview | A popup that comes back to the dev server's `/auth` |
| Tests and `twila drive` | Nothing opens. The test says how it turns out |

On the iOS simulator, tapping Ridge Bank's "Continue with Google" shows the system prompt '"Twila Dev" Wants to Use "accounts.google.com" to Sign In', and Cancel returns quietly to the sign-in screen.

A real sign-in needs the app's own client ids, registered with each provider with the app's redirect. Ridge Bank's Google client id is a placeholder, so Google won't sign anyone in with it.

Some limits:

- **Sign in with Apple is iPhone only.** Apple's web flow needs a server to finish, so `Auth.available("apple")` is `false` on Android. Anywhere but an iPhone, `signIn("apple")` fails with "Sign in with Apple isn't available here: it needs an iPhone". The web preview and `twila drive` act as a phone with every provider set up, so the button shows there, and tapping it gives that error. Apple only asks for its button on iOS apps that offer other sign-ins.
- **The web preview** needs a `web` client id that allows `http://localhost:7700/auth` (the dev server's port, if you change it) and PKCE without a secret. Google's web clients want a secret, so the preview can't finish a Google sign-in: answer it with `twila drive willSignIn`, or try it on a phone.
- **The Android dev host** registers no app schemes, so a Custom Tab can't come back to it. Release builds can.

## Test it

Tests stand in for the browser. Name the driver after your app, as `app` is a keyword:

| Call | From then on, sign-ins with that provider |
| --- | --- |
| `willSignIn("google")` | Sign in as `ama@example.com`, "Ama Mensah" |
| `willSignIn("google", email: "kofi@example.com", name: "Kofi Boateng")` | Sign in as that person |
| `willSignIn("google", outcome: .cancel)` | Give `none`, as when the person closes the page |
| `willSignIn("google", outcome: .reject)` | Fail with `AuthError`: "google said no" |
| `willSignIn("apple", outcome: .unavailable)` | Aren't there: `Auth.available("apple")` is `false` |

- A sign-in the test didn't answer is cancelled, on a phone too, so `twila test --ios` never opens a page.
- Each sign-in adds a `handedOff()` line: `sign in with google`.
- `Auth.refresh` follows the same answer: a `.pass` gives a new access token, anything else fails.
- Views that ask `Auth.available` draw again at once.
- A name twila.toml doesn't have is [E0221](#mistakes-the-checker-catches) in a test as well.

Ridge Bank signs in with Google, checks the hand-off, then signs out:

<<< @/snippets/bank-auth-test.twl

A closed page, a refusal, and a phone without Sign in with Apple:

<<< @/snippets/bank-auth-outcomes-test.twl

## Drive it

```sh
twila drive willSignIn google pass kofi@example.com "Kofi Boateng"
twila drive tap "Continue with Google"
twila drive wait "Signed in as kofi@example.com"
twila drive handedOff
```

```text
willSignIn google
tapped Button #6 "Continue with Google"
saw "Signed in as kofi@example.com"
sign in with google
```

The outcome is `pass`, `cancel`, `reject` or `unavailable`; `pass` unless you say. It works on a `launch`ed app and in a `twila dev` session, on a phone too. Answer before you tap: unlike a test, a driven app starts a sign-in you didn't answer for real, and the web preview opens its popup. See [Driving an app](/docs/drive).

## Mistakes the checker catches

A provider written in quotes, in `Auth.signIn`, `Auth.available` or a test's `willSignIn`, must have an `[auth.<name>]` table. Otherwise it's E0221, with a fix when the name is close:

<<< @/snippets/e0221.txt

Mistakes in the tables themselves stop `twila check` and every build, each with its line:

```text
error: twila.toml: line 8: `[auth.google]` has no `secret`: it takes client, ios, android, web, issuer, authorize, token, scopes and redirect
```

Others say what to write: Google with no `client`, a provider with no `issuer`, an `http://` address, `[auth.apple]` with a key other than `scopes`, or a provider with nowhere to come back to. Run `twila explain E0221` for more.

## Not yet

Signing out at the provider and revoking tokens are left to the app: open the provider's page with `Link.open`, or ask your server. Google on Android uses the browser, not Credential Manager.

**Next:** dates, durations and amounts in [Time and money](/docs/time-money).
