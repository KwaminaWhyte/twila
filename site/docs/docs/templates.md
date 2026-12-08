---
title: "Starter templates"
description: "twila new --template: tabs, a game, offline-first, sign-in and chat, each a small real app with tests."
lastUpdated: 1796774400000
prev: {"text":"Tutorial: a market list","link":"/docs/tutorial"}
next: {"text":"Basics","link":"/docs/basics"}
---

# Starter templates

`twila new` starts every app from a template. Each one is a small, finished app you can
keep building on: it checks, it's formatted, its tests pass, and it runs with no server,
because `mocks/` answers its requests. Its README says what it does and how to change it.

```sh
twila new --list
twila new market-list                     # the default: app
twila new my-reader --template tabs
```

```text
Templates for `twila new NAME --template T`:

  app            A list with a detail screen: the smallest whole app (the default)
  tabs           A tab bar with three tabs, a list that opens a detail screen, and settings
  game           A canvas game with touch controls, a score, a best score and restart
  offline-first  Saved on the phone first, queued while offline, synced when back online
  auth           Sign up, sign in and sign out, with a session kept in the keychain
  chat           Conversations and a live chat, with sending states and retry for failed sends
```

Every template is laid out the same way, as [Install and run](/docs/quick-start#what-twila-new-makes)
describes: the code in `app/`, with `twila.toml`, `mocks/`, a README, an `AGENTS.md` for AI
agents, a `CLAUDE.md` and a `.mcp.json` beside it. The templates are built into `twila`, so
they work without the repository.

Then, in the new folder:

```sh
twila check
twila test
twila dev --web
```

## app

A list you add to, with a screen for each item that marks it done or deletes it. Two
screens, a shared component and the app's state: the smallest app that shows every part.
The [tutorial](/docs/tutorial) builds the same app step by step.

## tabs

A native tab bar ([Tabs and icons](/docs/tabs-icons)) with **Discover**, **Saved** and
**Settings**.

- Discover lists short guides with the screen's own search field, and an empty state when
  nothing matches.
- Tapping a guide pushes its screen over the tabs, with Save in the bar.
- Saved lists what you saved, with a count on its tab, swipe to remove, and an empty state
  that switches to Discover.
- Settings are `stored state`: toggles, a segmented picker, a reminder that asks for
  notifications, and a clear-all that asks first.

Change `Guide` in `app/model.twl` and the list in `app/sample.twl` to what your app lists.
`Tabs(selection: $app.tab, stacks: true)` keeps the bar under pushed screens.

## game

Catch the green orbs and dodge the red ones with a paddle you drag (or tilt). Three lives;
it speeds up the longer you last. A [game](/docs/games) on a GPU canvas between native
menu and game over screens, with the best score in `stored state`.

The numbers and rules live in `app/rules.twl` as plain functions, so tests check them
directly and you tune the game in one place. It draws shapes, so there are no images to
ship; swap in `Sprite`s from `assets/` when you have art. The browser preview shows the
menus but doesn't draw games: play it on a phone or simulator.

## offline-first

A to-do list that works the same with or without a connection, for patchy networks
anywhere.

- Each to-do is a [stored entity](/docs/local-database), saved on the phone at once.
- A change not yet on the server is queued (`synced` is false; a delete leaves a tombstone),
  and each row shows a clock until it goes.
- The app sends what's waiting, oldest first, whenever it's online, and backs off after a
  failure. Each send is an idempotent `PUT`, so a retry can't make a copy.
- The screen says where it stands: "Offline" and a banner with the count while offline,
  "Syncing 2 changes…" when back, a problem banner with Try again when the server fails.
- Pull to refresh reads the server's list, keeping this phone's unsent changes.

Its mocks give two titles their own answers: add a to-do called "Test a server error" or
"Test a refusal" to see a 503 retried and a 422 turned down. See
[HTTP and JSON](/docs/http-json) for `queue: true`, the simpler fire-and-forget way.

## auth

Accounts: create one, sign in with an email and password or with Google
([Sign-in](/docs/sign-in)), and sign out.

- The session (a token and who it's for) is `secure stored state`
  ([Secure storage](/docs/secure-storage)): the keychain on iOS, the Keystore on Android.
- At launch it's checked with the server: the app opens signed in, or on the welcome with
  "You've been signed out" when the server ended it. With no connection it stays signed in.
- Forms point out an empty name, a malformed email or a short password next to the field,
  show a spinner while waiting, and say plainly when the password is wrong, the email is
  taken (with "Sign in instead") or there's no connection.
- Leaving a half-filled sign-up asks first.

Its mock server knows `alex@example.com` with the password `password123`, and
`expired@example.com`, whose session the server ends. Put your own Google client id in
`twila.toml` before trying Google on a phone.

## chat

A conversation list with unread counts and a chat screen whose thread rests at the newest
message.

- What others send arrives over a WebSocket ([Realtime](/docs/realtime)) that reconnects by
  itself; the mock socket sends two replies after a few seconds.
- Your message shows at once as "Sending…", then "Sent".
- One that can't go says "Not sent" with Retry; the retry carries the same id as an
  `Idempotency-Key`, so the server keeps one copy.
- The list shows "Connecting…" while the socket is down.

## Mocks that answer per request

The `auth` and `offline-first` templates give one address different answers depending on
what's sent. A mock with `"request"` answers only requests whose JSON body has those
fields with those values; the next mock for the address answers the rest:

```json
[
  {
    "method": "POST",
    "url": "https://api.example.com/auth/sign-in",
    "request": { "email": "alex@example.com", "password": "password123" },
    "status": 200,
    "body": { "token": "token-alex", "user": { "id": "u-alex", "email": "alex@example.com", "name": "Alex Morgan" } }
  },
  {
    "method": "POST",
    "url": "https://api.example.com/auth/sign-in",
    "status": 401
  }
]
```

See [Tests](/docs/tests#mock-requests-and-native-calls) for the rest of the mock format.
