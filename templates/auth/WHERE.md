- `app/app.twl`: the theme, and the session: `secure stored state session: Session?` (the keychain; `none`
  when signed out), `restoring` (checking it at launch), `notice` (why someone was signed out). `restore()`,
  `signedIn(s)`, `ended()` and `signOutNow()` are the only places the session changes.
- `app/model.twl`: `User`, `Session`, the forms sent to the server, and `FormState` (`idle`, `working`,
  `failed(message:)`), which every form uses for its loading and error states.
- `app/api.twl`: `signIn`, `signUp`, `signInWithGoogle`, `me`, `signOut`, and `problem(e, refused:)`, which turns
  an `HttpError` into words for the person (0 is no connection).
- `app/screens/root.twl`: `Root`, the first screen. It doesn't navigate: it shows a spinner while restoring,
  `Account` when signed in, `Welcome` when not. Sign-in screens set the session and go `back` to it.
- `app/screens/welcome.twl`: `Welcome`, the ways in, and Continue with Google (`Auth.signIn("google")`).
- `app/screens/sign-in.twl`, `app/screens/sign-up.twl`: the forms. Field errors (`error:`) show after the first
  try; `confirmLeave:` asks before a half-filled sign-up is lost.
- `app/screens/account.twl`: `Account`, the signed-in home: checks the session with `me` on appear, and signs out.
- `mocks/auth.json`: the pretend server; its `"request"` fields pick which account an answer is for.
- Tests: `willSignIn("google", outcome: .pass | .cancel | .reject | .unavailable)` answers Google without a
  browser; `goOffline()` and `goOnline()` cut and restore the connection.
- Never keep a token in plain `stored state` or in a file: only in `secure stored state`.
