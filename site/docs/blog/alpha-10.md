---
title: Twila 0.1.0-alpha.10
description: The tenth alpha of Twila fixes twila build, which could print an upload key's password and could mix up two builds run at once.
prev: { text: Development notes, link: /blog }
next: { text: Twila 0.1.0-alpha.9, link: /blog/alpha-9 }
---

# Twila 0.1.0-alpha.10

*Released 25 December 2026.*

Upgrade with `brew upgrade twila`, or run the [install script](/docs/install) again. Both changes are in `twila build`. Nothing in the language changed.

## A failed Play build printed your key's password

When `twila build android` failed while signing with your upload key, the error showed the whole Gradle command, with `TWILA_KEYSTORE_PASSWORD` and its value. It now says `TWILA_KEYSTORE_PASSWORD=<hidden>`. Any other variable that looks like a password, token or key is hidden the same way.

**Check your logs.** If a signed build failed with an earlier alpha, the password may be in a CI log or a saved terminal. If others can read that log, change the password:

```sh
keytool -storepasswd -keystore ~/.twila-keys/todos/upload.jks
```

Then put the new one where `twila build` reads it: the `password` file beside the keystore, or `TWILA_KEYSTORE_PASSWORD`. If someone could have copied the keystore file too, make a new key, and ask Google to reset the upload key in the Play Console if the app is already there.

## Two builds at once

Release builds share one folder for compiled code, so the second is quicker. Two at the same time got in each other's way: one could fail, or be packaged with the other app's code. The second build now says it's waiting, and starts when the first is done.

If you ran release builds side by side with an earlier alpha, build those apps again.
