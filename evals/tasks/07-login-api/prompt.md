Add a sign-in screen, `Login`, with an "Email" field, a "Password" field (hidden) and a "Sign in" button.

The button stays disabled until both fields have something in them. Tapping it posts `{"email": ..., "password": ...}` as JSON to `https://api.example.com/login`.

- 200 answers `{"name": "Ama", "token": "..."}`: open an `Account` screen that says "Hi, Ama".
- 401 means the details are wrong: stay on the screen and show "Email or password is wrong".
- Anything else, or no connection: "Couldn't sign in. Try again."

While it waits, show "Signing in…". There are canned answers in `mocks/` for trying it out.
