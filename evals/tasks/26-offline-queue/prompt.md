Field staff file short reports, often with no signal. Make a `Reports` screen with a "What happened?" field and a "Send" button that posts `{"text": "..."}` to `https://api.example.com/reports`.

When there's no connection, the report must not be lost: keep it and send it by itself once the phone is back online, even if the app was closed in between. Show "1 waiting to send" (or "2 waiting to send", ...) while reports are waiting, and "All sent" when none are. Clear the field after Send either way. Canned answers are in `mocks/`.
