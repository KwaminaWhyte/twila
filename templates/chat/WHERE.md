- `app/app.twl`: the theme, and the shared state: `conversations`, `messages`, `showing` (the open
  conversation) and `live` (the `Socket`, opened in the app's `on appear`, so it stays open on every screen).
  `received`, `send`, `retry`, `deliver`, `mark`, `markRead`, `stopSending` and `last` are the only places
  messages change.
- `app/model.twl`: `ChatMessage` (with `delivery: Delivery`: `.sending`, `.sent`, `.failed`), `Conversation`,
  `Incoming` (what the socket sends) and `Outgoing` (what a send posts).
- `app/api.twl`: `connect(receive:)` opens the socket (`http.socket`); `post(m)` sends one message with an
  `Idempotency-Key` and two retries.
- `app/sample.twl`: the conversations and messages it starts with.
- `app/screens/chats.twl`: `Chats`, the list, newest first, with `Badge` unread counts and the connection state
  as the subtitle. `ConversationRow` is its row.
- `app/screens/chat.twl`: `ChatScreen(conversationId:)`, a `List(thread, anchor: .bottom)` and the field. Leaving
  it marks what was still sending as not sent (its requests stop with the screen).
- `app/components/bubble.twl`: `Bubble`, one message with its delivery state and Retry.
- `mocks/chat.json`: the pretend server. Tests send a socket message with
  `receive(json.encode(Incoming(...)), from: "wss://chat.example.com/live")`, and cut the connection with
  `goOffline()`.
