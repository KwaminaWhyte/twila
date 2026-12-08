---
title: Showcase
description: Three finished apps made with Twila, built for Google Play - a notes app that works offline, an arcade game and a checkout demo.
---

# Showcase

Three finished apps made with %PRODUCT%, each a complete project in [`showcase/`](%GITHUB%/tree/main/showcase) with its tests, icons, store listing and privacy policy.

**Where they stand:** each one passes `twila check`, `twila fmt --check` and its `twila test` suite, and `twila build android --release` makes a signed App Bundle for it. They're ready to upload to Google Play but **not on the store yet**. This page will link to each store listing once it's live.

None of them has ads, accounts or tracking, and none of them goes online.

## Jotter: offline notes

<img src="/showcase/jotter.png" alt="Jotter's icon: a note with a folded corner" width="96" height="96" style="border-radius: 22px" />

Quick notes that stay on your phone. Notes save as you type, pin to the top, search by any word, swipe to delete with undo, and export as text. There's no server at all: notes are a [`stored entity`](/docs/local-database) in SQLite on the phone, so the app works the same with no connection.

- Shows: stored entities, search, list sections, swipe actions, `on change` autosave, share sheet, light and dark themes
- Tests: 11, including undo, an empty note that isn't kept, and deleting everything
- [Source](%GITHUB%/tree/main/showcase/jotter) · [Store listing](%GITHUB%/blob/main/showcase/jotter/store/listing.md) · [Privacy policy](/showcase/jotter/privacy)

## Rock Dodge: an arcade game

<img src="/showcase/dodge.png" alt="Rock Dodge's icon: a ship and a rock" width="96" height="96" style="border-radius: 22px" />

Tilt the phone or hold a finger to steer a ship through falling rocks. The rocks speed up with each level; one hit ends the run. Your best time is saved, sound and vibration can be turned off, and the game pauses when you leave it. Native menu and result screens sit around a GPU [game](/docs/games) canvas.

- Shows: `game`, sprites, particles, tilt and touch input, sound, haptics, `stored state` for the best time
- Tests: 6, playing whole runs on the test clock
- [Source](%GITHUB%/tree/main/showcase/dodge) · [Store listing](%GITHUB%/blob/main/showcase/dodge/store/listing.md) · [Privacy policy](/showcase/dodge/privacy)

## Till: a checkout demo

<img src="/showcase/till.png" alt="Till's icon: a receipt with a tick" width="96" height="96" style="border-radius: 22px" />

A demo shop with a whole checkout: a cart, then mobile money or a card, a receipt and past orders. It shows every way a payment can go wrong: a wrong number, a prompt declined, a wallet without enough money, a prompt nobody answers, a declined card, a closed payment page and no connection. No real money moves: sheets stand in for the phone's prompt and the card provider's page, so you pick what they say. The code marks where a real app calls its own server instead ([Payments](/docs/payments)).

- Shows: tabs with a badge, bindings into a stored list, enums driving the screen, `await go` screens that hand back a value, `confirmLeave`, offline checks, the share sheet
- Tests: 15, one for each outcome
- [Source](%GITHUB%/tree/main/showcase/till) · [Store listing](%GITHUB%/blob/main/showcase/till/store/listing.md) · [Privacy policy](/showcase/till/privacy)

## Build one yourself

From an app's folder:

```sh
cd showcase/jotter
twila test
twila dev --web
twila build android --release
```

`--release` makes the App Bundle Google Play takes, signed with your upload key. Name the key in the app's `twila.toml`; its password comes from `TWILA_KEYSTORE_PASSWORD` or a `password` file beside it, never from the project:

```toml
[android]
keystore = "~/.twila-keys/jotter/upload.jks"
keyAlias = "upload"
```

`twila build android --help` shows how to make a key with `keytool`. The bundle targets Android 16 (API 36), is shrunk with R8, has an adaptive icon and splash screen from `twila.toml`, and its native libraries are aligned for phones with 16 KB memory pages, as Google Play requires. See [Android](/docs/android) for the rest.
