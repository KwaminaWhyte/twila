A Twila app with accounts, native on iPhone and Android from one codebase: create an
account, sign in with an email and password or with Google, and sign out. The session
is kept in the phone's keychain (`secure stored state`), so the next launch opens signed
in; the app checks it with the server and signs out with a clear message if the server
ended it. Every form shows what's wrong next to the field, a spinner while it waits, and
plain words when the server says no or there's no connection.

It runs with no server: `mocks/auth.json` plays the backend in `twila dev` and
`twila test`. Its accounts:

| Email | Password | What happens |
|---|---|---|
| `alex@example.com` | `password123` | Signs in as Alex Morgan |
| `expired@example.com` | `password123` | Signs in, then the server ends the session |
| anything else | anything | "That email and password don't match" |
| Create an account with `alex@example.com` | | "There's already an account with that email" |
| Create an account with any other email | 8+ characters | Signs in as the new account |

A mock with `"request": {...}` answers only requests whose JSON body has those fields,
so one URL can give each account its own answer.

## Make it yours

- **Your server**: `apiBase` in `twila.toml`; the calls are in `app/api.twl`. Each returns a
  `Session` (`token` and `user`), which is all the app keeps.
- **Google**: put your client id from Google Cloud's console under `[auth.google]` in
  `twila.toml`; your server checks the id token. For Sign in with Apple, add `[auth.apple]`
  and a button that calls `Auth.signIn("apple")` where `Auth.available("apple")` is true.
- **After sign-in**: `app/screens/account.twl` is the signed-in home. Replace it with your
  app (a `Tabs`, say); `screens/root.twl` picks it whenever `app.session` is set.
- **Calls that need the session** send `Authorization: Bearer {token}`; when one gets a 401,
  call `app.ended()` and the person lands on the welcome with an explanation.
- **Face ID or a fingerprint** to unlock: see `Biometrics.check` in the docs.
