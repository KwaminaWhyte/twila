---
title: "Example: Natter, a chat app"
description: A chat app in eight Twila files. Sign in with a code by SMS, conversations kept on the phone, messages live over a WebSocket, photos with progress, messages written offline that go later, swipe to archive and pushes that open their chat, with 26 tests and no server.
---

# Natter

A chat app. Sign in with your phone number and a code by SMS. **Chats** lists your conversations, newest first, with an unread count on the tab; swipe one to archive or mute it. Open one and it rests at the newest message, says when the other person is typing, and takes text and photos. A message written offline shows "Waiting for a connection" and goes when the phone is back. A tapped push opens its chat.

**Level:** complete app. **Files:** [`examples/chat/`](%GITHUB%/tree/main/examples/chat)

There is no `extern` in it. The chat server is made up: `mocks/chat.json` answers every request and plays the live connection, where Ama types, then replies. `bench/chat.twl` is a different thing, the chat benchmark: one screen with 2,000 messages.

## What you'll learn

- `stored entity` records in SQLite on the phone, so conversations show at once and offline.
- `http.socket(url, headers:, receive:)`, opened once on the app and shared by every screen.
- `post(..., queue: true)` with an `Idempotency-Key`, so a message written offline goes later, once.
- `Photos.pick` and `api.upload(..., progress:)`.
- `List(anchor: .bottom)`, `swipeActions:`, a context `menu:` and `autofill: .oneTimeCode`.
- Tests that sign in, swipe, go offline, wait for a live reply and tap a push.

## Run it

```sh
twila check examples/chat
twila test examples/chat
twila dev --web examples/chat
```

```text
examples/chat/app/app.twl
  model.twl
    ✓ initials come from the first and last names (0 ms)
    ✓ a clock time has two digits each side (0 ms)
  screens/chat.twl
    ✓ a chat opens at the newest message and marks it read (9 ms)
    ✓ a message sends, and shows as sent (1 ms)
    ✓ a message written offline waits, then goes when back online (1 ms)
    ✓ replies come live, after a moment of typing (4 ms)
    ✓ a reply in another chat counts as unread there (3 ms)
    ✓ a photo goes up with its progress, then shows in the chat (1 ms)
    ✓ closing the photo picker sends nothing (0 ms)
    ✓ a message copies, and your own deletes (1 ms)
    ✓ a tapped push opens its chat (0 ms)
    ✓ a push for another chat while one is open shows a note and counts (2 ms)
  screens/inbox.twl
    ✓ chats load newest first, with what's unread (0 ms)
    ✓ search finds a chat by name (1 ms)
    ✓ a swiped chat is archived, and comes back (1 ms)
    ✓ a muted chat doesn't count on the tab (0 ms)
    ✓ chats seen before show offline too (0 ms)
    ✓ no connection on the first launch says so and tries again (1 ms)
  screens/settings.twl
    ✓ notifications that are off ask, then go to Settings (0 ms)
    ✓ notifications said no to go to Settings (0 ms)
    ✓ the invite link copies and shares (0 ms)
    ✓ sign out goes back to the start (0 ms)
  screens/signin.twl
    ✓ a code by SMS signs in (0 ms)
    ✓ return on the code signs in (0 ms)
    ✓ a wrong code says what to do (0 ms)
    ✓ offline, no code goes and it says so (0 ms)
✓ 26 passed
```

In the preview, type any phone number and any 6-digit code but `000000`, which is wrong on purpose. Open **Ama Mensah** and wait a few seconds for her reply.

## Walk through the code

### Kept on the phone

<<< @/snippets/examples/chat/entities.twl

`Thread` and `ChatMessage` are stored entities: each is a table in SQLite on the phone, and a change to a field saves itself. `indexed` makes finding a chat's messages fast. The entity is `ChatMessage`, not `Message`, since `http` already has a `Message`. See [Local database](/docs/local-database).

### Sign in

<<< @/snippets/examples/chat/signin-view.twl

`mask:` shapes the number as it's typed, `autofill: .oneTimeCode` offers the code from the SMS, and `submit:` makes return send. The session token goes in `secure stored state`, the Keychain or Keystore. See [Secure storage](/docs/secure-storage).

### One live connection

<<< @/snippets/examples/chat/socket.twl

The socket lives on the app, so every screen hears it. Each message is kept as a record and counts as unread unless its chat is showing. A `typing` message shows "typing…" in that chat's bar until the reply comes. The socket connects again by itself after a drop, and when the phone is back online. See [Sockets](/docs/realtime#sockets).

The mock plays it: Ama types after four seconds, and replies two seconds later.

<<< @/snippets/examples/chat/socket-mock.json

### The inbox

<<< @/snippets/examples/chat/swipe.twl

`swipeActions:` gives each row its buttons when swiped; `refresh:` adds pull to refresh. The list comes from the records on the phone, so it shows at once; the server's list is fetched with `cache: 30`. The Chats tab's badge counts unread messages in chats that aren't muted. See [Refresh and swipe actions](/docs/lists#refresh-and-swipe-actions).

### A conversation

<<< @/snippets/examples/chat/chat-view.twl

`List(messages, anchor: .bottom)` rests at the newest message and stays there as new ones come. See [Keep a chat at the bottom](/docs/lists#keep-a-chat-at-the-bottom).

<<< @/snippets/examples/chat/bubble.twl

Press and hold a bubble for **Copy**, and **Delete** on your own. `http.queued()` is how many writes wait for a connection.

### Sending, offline too

<<< @/snippets/examples/chat/post.twl

The message shows at once as "Sending…". `queue: true` keeps a request made offline, in order, even across a restart, and sends it when the phone is back. The `Idempotency-Key` lets the server know a repeat. See [Writes made offline](/docs/realtime#writes-made-offline).

<<< @/snippets/examples/chat/photo.twl

A photo goes up with a progress bar, then posts as a message with the photo's address. See [Uploads and downloads](/docs/http-json#uploads-and-downloads).

### Pushes and links

<<< @/snippets/examples/chat/links.twl

A tapped push carries `natter://chat/kojo`, which `on open(link)` opens. A push while the app is open counts as unread, and shows a note unless that chat is showing. See [Push](/docs/push).

## The tests

<<< @/snippets/examples/chat/test-signin.twl

<<< @/snippets/examples/chat/test-archive.twl

`swipe(row, action:)` swipes a row and taps one of its buttons.

<<< @/snippets/examples/chat/test-offline.twl

<<< @/snippets/examples/chat/test-live.twl

The mock socket plays on the test's virtual clock. `chatsBadge` reads the Chats tab's badge the way a screen reader says it.

<<< @/snippets/examples/chat/test-push.twl

`push(title, body:, data:, tap: true)` plays a push the person taps. See [Tests](/docs/tests).

## On a phone

```sh
twila test --ios examples/chat
twila test --android examples/chat
```

A real push needs your own APNs key and Firebase project, and a real chat needs a server; see [Push](/docs/push).

## Twila features it uses

| Feature | In this app | Read more |
| --- | --- | --- |
| `stored entity`, `indexed` | Chats and messages | [Local database](/docs/local-database) |
| `secure stored state` | The session | [Secure storage](/docs/secure-storage) |
| `http.socket(headers:, receive:)` | Live messages and typing | [Realtime](/docs/realtime#sockets) |
| `post(queue: true)`, `http.queued()` | Sending offline | [Realtime](/docs/realtime#writes-made-offline) |
| `api.upload(progress:)`, `Photos.pick` | Photos | [HTTP and JSON](/docs/http-json#uploads-and-downloads) |
| `List(anchor: .bottom)`, `swipeActions:`, `refresh:` | The chat and the inbox | [Lists](/docs/lists) |
| `menu:` | Copy and delete | [Built-in views](/docs/built-in-views) |
| `mask:`, `autofill: .oneTimeCode` | Sign-in | [Views and layout](/docs/views) |
| `Tabs`, `Tab(badge:)` | Chats, Archived, Settings | [Tabs and icons](/docs/tabs-icons) |
| `on push`, `on open(link)` | Pushes | [Push](/docs/push) |
| `swipe`, `push`, `goOffline`, `spoken` | Tests | [Tests](/docs/tests) |
| Mocks | `mocks/chat.json` | [HTTP and JSON](/docs/http-json#work-without-a-real-server) |

## Things to try

1. **Send without the queue.** In `screens/chat.twl`, delete `, queue: true` from the post. A message written offline never goes, and the offline test fails: it never sees "· Sent".
2. **Count muted chats too.** In `screens/inbox.twl`, change `!it.archived && !it.muted` to `!it.archived` in the badge's count. The muted test fails: the tab counts the muted chat too.

## Full source

::: details twila.toml
<<< @/snippets/examples/full/chat/twila.toml
:::

::: details app/app.twl
<<< @/snippets/examples/full/chat/app/app.twl
:::

::: details app/model.twl
<<< @/snippets/examples/full/chat/app/model.twl
:::

::: details app/components.twl
<<< @/snippets/examples/full/chat/app/components.twl
:::

::: details app/screens/signin.twl
<<< @/snippets/examples/full/chat/app/screens/signin.twl
:::

::: details app/screens/inbox.twl
<<< @/snippets/examples/full/chat/app/screens/inbox.twl
:::

::: details app/screens/chat.twl
<<< @/snippets/examples/full/chat/app/screens/chat.twl
:::

::: details app/screens/settings.twl
<<< @/snippets/examples/full/chat/app/screens/settings.twl
:::

::: details mocks/chat.json
<<< @/snippets/examples/full/chat/mocks/chat.json
:::
