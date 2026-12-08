# Natter: a chat app

Sign in with a code by SMS, conversations kept on the phone, messages live over a WebSocket, photos, messages written offline that go when the phone is back, and pushes that open their chat. No `extern`. It runs with no server: `mocks/chat.json` answers every request and plays the live connection (Ama types, then replies).

`bench/chat.twl` is the chat *benchmark* (one screen, 2,000 messages); this is the full app.

| File | What it holds |
|---|---|
| `app/app.twl` | The app: the session in the Keychain, one live socket for every screen, links (`natter://chat/ama`) and pushes |
| `app/model.twl` | `Thread` and `ChatMessage`, stored entities kept in SQLite on the phone, and what the server sends |
| `app/components.twl` | A person's initials on a circle, a conversation row, a message bubble with its context menu |
| `app/screens/signin.twl` | Phone number and a 6-digit code (`autofill: .oneTimeCode`, masks, return to submit, a wrong code) |
| `app/screens/inbox.twl` | Chats and Archived tabs: search, swipe to archive or mute, pull to refresh, an unread badge on the tab, offline and error states |
| `app/screens/chat.twl` | A conversation: opens at the newest (`List(anchor: .bottom)`), typing and online in the bar, send, photos with progress, copy and delete |
| `app/screens/settings.twl` | Notifications permission, the invite link (copy, share), sign out |

## Run it

From the repository root, with a locally built `twila` on PATH:

```sh
twila check examples/chat
twila test examples/chat
twila dev --web examples/chat
```

Type any phone number, then any 6-digit code but `000000` (that one is wrong on purpose).

## How it works

- **Live.** `http.socket("{env.liveBase}/live", headers:, receive:)` opens once, on the app, after sign-in. Each message is kept as a `ChatMessage` record and bumps its conversation's unread count unless it's the one showing. The socket connects again by itself after a drop, backing off to 30 s, and at once when the phone is back online.
- **Sending.** A message shows at once as "Sending…", then goes with `post(..., queue: true)` and an `Idempotency-Key`: offline it's kept, in order, even across a restart, and shows "Waiting for a connection" until `http.queued()` is back to 0.
- **Photos.** `Photos.pick(.images)`, then `api.upload(..., progress:)` with a bar while it goes.
- **Kept on the phone.** Conversations and messages are `stored entity` records, so the list shows at once and offline. The server's list is fetched with `cache: 30`.
- **Pushes.** `on push(message)` counts one for a chat that isn't showing; tapping one opens `natter://chat/<key>` through `on open(link)`.

## Tests

26 tests across the screens and the model: sign-in (and a wrong code, and offline), the chats and their unread badge (read the way a screen reader says the tab), search, swipe to archive and back, mute, offline and error states, a chat's history, sending, sending offline then online, typing then a live reply, a reply in another chat, a photo, a closed picker, copy and delete from the context menu, and pushes. Run them on a phone with `twila test --ios examples/chat` or `--android`.
