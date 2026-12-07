---
title: "App configuration"
description: "Name, ID, version, icon and links in kente.toml."
lastUpdated: 1796601600000
prev: {"text":"Crash reports","link":"/docs/crashes"}
next: {"text":"Building for Android","link":"/docs/android"}
---

# App configuration

A `kente.toml` file beside your app's `.kn` file sets what the release build needs: the app's name, ID, version, icon and the links it opens.

<<< @/snippets/kente.toml

Both release builders read it. Without a file, they use the defaults below.

## The `[app]` table

| Key | Sets | Default |
| --- | --- | --- |
| `name` | The name under the icon | The name after `app` in your code |
| `id` | The Android application ID and iOS bundle ID, such as `com.example.todos` | `dev.kente.app` plus the file name |
| `version` | The version people see: one to three numbers, such as `1.2.0` | `1.0.0` |
| `icon` | A PNG for the app icon, relative to `kente.toml` | None; required for App Store export |
| `scheme` | A link scheme that opens the app, such as `ridge` for `ridge://...` | None |
| `domains` | Web domains whose links open the app | None |

`--id` on a build command overrides `id`. Build numbers are made for you from the time, to the minute, separately from `version`.

The file accepts sections, quoted text, `true` and `false`, lists of quoted text (`["a", "b"]`) and `#` comments. Only the keys on this page work; there are no package or permission tables yet.

## Open the app from links

<<< @/snippets/bank-kente.toml

A scheme starts with a letter, followed by letters, digits, `+`, `-` or `.`, and is stored in lowercase. `http` and `https` are refused: for web links, list host names in `domains`, without `https://` or a path: `domains = ["ridge.example"]`.

The iOS build adds a URL type for the scheme and an `applinks:` entry per domain. The Android build adds an intent filter for the scheme and a verified (`autoVerify`) one for the domains. For domains, your website must also serve `apple-app-site-association` and `assetlinks.json`; Kente doesn't make those. [Links](/docs/links) covers handling them in `on open(link)`.

## Icon

Use a square 1024 x 1024 PNG. App Store export refuses an icon with an alpha channel or any transparency.

## Jetpack Compose

If an Android [native view](/docs/native-modules#show-a-native-view) uses `ComposeView`, add:

```toml
[android]
compose = true
```

The default is `false`, and it's the only key in `[android]`. It adds the Compose plugin and libraries to the build; Kente's built-in controls stay native Android views.

## Native code and assets

| Folder beside the app | Holds |
| --- | --- |
| `native/ios/*.swift` | Swift for [native modules](/docs/native-modules) |
| `native/android/*.kt` | Kotlin for native modules, in package `kente.app` |
| `assets/` | Images and sounds; release builds copy every non-hidden file and folder |

A program with a `game` turns on the game renderer by itself; there's no setting for it.

**Next:** build for a phone: [Android](/docs/android) or [iOS](/docs/ios).
