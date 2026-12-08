---
title: "Links"
description: "Open the app from a link and route it with a text pattern."
lastUpdated: 1796688000000
prev: {"text":"Search, refresh and input","link":"/docs/platform-interactions"}
next: {"text":"Theming and dark mode","link":"/docs/theming"}
---

# Links

A link such as `ridge://card/9967` or `https://ridge.example/card/9967` can open your app at the right screen: `twila.toml` claims the links, and the app's `on open(link)` decides where each one goes.

<<< @/snippets/bank-open-link.twl

<<< @/snippets/bank-follow-link.twl

Ridge Bank opens a card or a receipt from a link. A receipt the app hasn't seen comes from the bank's server, so `follow` is `async`. If the customer hasn't signed in yet, the app keeps the link and follows it after sign-in.

## Claim a scheme or a domain

Two keys in the `[app]` table of [twila.toml](/docs/app-configuration#open-the-app-from-links) claim links:

<<< @/snippets/bank-twila.toml

| Key | Opens | The release build adds |
| --- | --- | --- |
| `scheme = "ridge"` | `ridge://...` | iOS: a URL type. Android: an intent filter for the scheme |
| `domains = ["ridge.example"]` | `https://ridge.example/...` | iOS: an `applinks:` associated domain (universal links). Android: an `autoVerify` intent filter (app links) |

Web links need one more step outside Twila: the website must prove it belongs with the app, by serving `apple-app-site-association` for iOS and `assetlinks.json` for Android. Twila adds the app's side, not the site's.

On Android the app runs as a single task, so a link that arrives while it runs reaches the running app instead of starting a second copy.

## Handle the link

`on open(link)` is a handler on the `app`, beside its state; screens don't declare it. A link that launches the app is handled once the app has started; one that arrives while it runs is handled at once. `link` is a `Link`:

<<< @/snippets/link-api.twl

| Link | `path` | `query` |
| --- | --- | --- |
| `ridge://card/9967` | `card/9967` | empty |
| `https://ridge.example/card/9967/` | `card/9967` | empty |
| `ridge://pay?to=Ama%20Mensah&amount=20` | `pay` | `to` is `Ama Mensah`, `amount` is `20` |

The path leaves out the scheme, the domain, slashes at either end, and anything after `?` or `#`. `%20` and `+` become spaces. `Link.parse(text)` splits any link the same way, such as one read from a QR code; see [Scan a code](/docs/location-media#scan-a-code).

## Route with a text pattern

`match` on `link.path` with text patterns. `"card/{last4}"` matches `card/9967` and names the rest `last4`:

- Text without braces matches exactly.
- Each name takes at least one character, so `card/` alone doesn't match `"card/{last4}"`.
- Two names need text between them: `"pay/{who}/{amount}"`. Otherwise it's [E0131](/docs/e0131).
- A `match` on text always needs a `_` arm for links the app doesn't know (E0209).

[Match](/docs/match#match-text-with-a-pattern) has the full rules.

## Follow a link from a screen

Screens call the app's own functions as `app.follow(path)`, and the checker checks those calls like any other. Once the PIN is right, sign-in replaces itself with `Main`, and `Main` follows a waiting link when it shows:

<<< @/snippets/bank-link-signin.twl

The card opens over the tabs, with the Cards tab chosen underneath.

## Test a link

A test opens the app with a link using `open`, as tapping the link elsewhere would:

<<< @/snippets/bank-link-test.twl

`twila drive open "ridge://card/9967"` does the same in a drive session. Both fail with a message if the app has no `on open(link)`.

A tapped push notification opens its `data["link"]` through the same `on open(link)`; see [Push and background refresh](/docs/push#a-tap-opens-a-link).

These check what the app does with a link. They don't check the phone's side: whether tapping a link in another app reaches yours depends on the built app's claims and, for domains, on your website's association files.

**Next:** give the app its look with [Theming and dark mode](/docs/theming).
