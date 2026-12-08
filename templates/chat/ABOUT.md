A Twila chat app, native on iPhone and Android from one codebase: a list of
conversations with unread counts, and a chat screen whose thread rests at the newest
message. What others send arrives over a live WebSocket that reconnects by itself.
Your messages show at once as "Sending…", then "Sent"; one that can't go (no connection,
a server error) says "Not sent" with a Retry button, and the retry carries the same
id so the server never keeps two copies.

It runs with no server: `mocks/chat.json` plays one. Its socket sends two replies a few
seconds after the app opens, and it accepts every message you send. Cut the connection
with `twila drive offline on` while `twila dev --web` runs to see a failed send.

## Make it yours

- **Your server**: `apiBase` and `liveUrl` in `twila.toml`; `app/api.twl` opens the socket
  and posts messages. The socket sends `Incoming` JSON (`conversation`, `from`, `text`);
  change the type to what your server sends.
- **Real conversations**: `app/sample.twl` is the starting data. Load it from your server
  in the app's `on appear` instead, and keep history on the phone with `stored state` or a
  `stored entity` so it opens instantly and offline.
- **Who's who**: the person using the app is "You" (`mine: true`). Put your signed-in user's
  name there; the `auth` template (`twila new NAME --template auth`) has sign-in.
- **Server-sent events** instead of a socket: `http.events(url, receive:)` has the same shape.
- **Look**: bubble colors are theme tokens (`.mine`, `.theirs`, `.onMine`) in `app/app.twl`.
