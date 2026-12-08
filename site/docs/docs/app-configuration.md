---
title: "App configuration"
description: "Name, ID, version, icon, links, orientation, tablets, permissions and map style in kente.toml."
lastUpdated: 1796601600000
prev: {"text":"Crash reports","link":"/docs/crashes"}
next: {"text":"Building for Android","link":"/docs/android"}
---

# App configuration

A `kente.toml` file beside your app's `.kn` file sets what the release build needs: the app's name, ID, version, icon, the links it opens, and how it turns.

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
| `orientation` | `"portrait"` or `"landscape"` keeps a phone that way; `"any"` turns with it | `"any"` |
| `tablets` | `true` builds the iOS app for iPad too | `false` |

`--id` on a build command overrides `id`. Build numbers are made for you from the time, to the minute, separately from `version`.

The file accepts sections, quoted text, `true` and `false`, lists of quoted text (`["a", "b"]`) and `#` comments. Only the keys on this page work; there is no package table yet.

## Open the app from links

<<< @/snippets/bank-kente.toml

A scheme starts with a letter, followed by letters, digits, `+`, `-` or `.`, and is stored in lowercase. `http` and `https` are refused: for web links, list host names in `domains`, without `https://` or a path: `domains = ["ridge.example"]`.

The iOS build adds a URL type for the scheme and an `applinks:` entry per domain. The Android build adds an intent filter for the scheme and a verified (`autoVerify`) one for the domains. For domains, your website must also serve `apple-app-site-association` and `assetlinks.json`; Kente doesn't make those. [Links](/docs/links) covers handling them in `on open(link)`.

## Turning and tablets

<<< @/snippets/orientation.toml

By default the app turns with the phone, and views that read [`device.window()`](/docs/views#fit-the-screen-tablets-and-turned-phones) show again for the new size. `orientation = "portrait"` keeps a phone upright; `"landscape"` keeps it on its side, either way round. Tablets always turn, whatever you set: iPad does, and so does Android 16 and later.

`tablets = true` builds the iOS app for iPhone and iPad. The App Store then asks for iPad screenshots too. Without it, it is an iPhone app, which an iPad shows at iPhone size. Android apps run on tablets either way.

## Icon

Use a square 1024 x 1024 PNG. App Store export refuses an icon with an alpha channel or any transparency.

## Jetpack Compose

If an Android [native view](/docs/native-modules#show-a-native-view) uses `ComposeView`, add:

```toml
[android]
compose = true
```

The default is `false`, and it's the only key in `[android]`. It adds the Compose plugin and libraries to the build; Kente's built-in controls stay native Android views.

## Permissions

Each permission the app asks for needs a reason, which the phone shows in its prompt:

```toml
[permissions]
camera = "To scan a merchant's QR code to pay"
contacts = "To pick who to send money to"
```

The keys are the `Permission` cases: `camera`, `photos`, `notifications`, `microphone`, `location` and `contacts`. Another key, or an empty reason, is an error that names the line.

| Build | Writes |
| --- | --- |
| iOS | The Info.plist usage strings, such as `NSCameraUsageDescription`. The camera always has one, since `Camera.takePhoto` needs it. Code for photos, contacts and location the app doesn't name is left out, as the App Store wants |
| Android | A `<uses-permission>` entry for each, such as `CAMERA`, `READ_MEDIA_IMAGES` for photos, `RECORD_AUDIO` for the microphone |

Asking for a permission that isn't named is a no, not a crash, and the log says what to add. See [Permissions and hand-offs](/docs/permissions).

## Maps

A [`Map`](/docs/views#maps) on Android and in the web preview draws OpenFreeMap's free style, which needs no account or key. To use another MapLibre style, such as a paid provider or your own tiles, give its `https` address:

```toml
[maps]
style = "https://tiles.example/style.json"
```

`style` is the only key in `[maps]`, and it must start with `https://`. Release builds put it in the app, and the Android dev host gets it from `kente dev`. iOS draws Apple's maps and doesn't use it. OpenFreeMap is a free public service with no guarantees, so an app that depends on its map should set its own style.

## Native code and assets

| Folder beside the app | Holds |
| --- | --- |
| `native/ios/*.swift` | Swift for [native modules](/docs/native-modules) |
| `native/android/*.kt` | Kotlin for native modules, in package `kente.app` |
| `assets/` | Images and sounds; release builds copy every non-hidden file and folder |

A program with a `game` turns on the game renderer by itself; there's no setting for it.

**Next:** build for a phone: [Android](/docs/android) or [iOS](/docs/ios).
