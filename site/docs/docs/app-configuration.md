---
title: "App configuration"
description: "Name, ID, version, icon and splash screen, links, orientation, tablets, permissions, map style, sign-in providers, card payments, packages, push, background refresh and updates in twila.toml."
lastUpdated: 1796774400000
prev: {"text":"Performance and benchmarks","link":"/docs/performance"}
next: {"text":"Environments and secrets","link":"/docs/environments"}
---

# App configuration

A `twila.toml` file in the app's [project folder](/docs/glossary#project-folder) sets what the release build needs: the app's name, ID, version, icon and splash screen, the links it opens, how it turns, and the Apple team that signs it. It also holds each environment's values, the names of build-time secrets, the sign-in providers, the packages the app uses, push and background refresh settings, and where over-the-air updates come from.

In a project `twila new` made, twila.toml sits beside the `app/` folder, not in it. For a lone app file, such as `examples/counter.twl`, it sits beside that file.

<<< @/snippets/twila.toml

Both release builders read it. Without a file, they use the defaults below.

## The `[app]` table

| Key | Sets | Default |
| --- | --- | --- |
| `name` | The name under the icon | The name after `app` in your code |
| `id` | The Android application ID and iOS bundle ID, such as `com.example.todos` | `dev.twila.app` plus the file name |
| `version` | The version people see: one to three numbers, such as `1.2.0` | `1.0.0` |
| `icon` | A 1024 x 1024 PNG for the app icon and the splash screen, relative to `twila.toml` | None; required for App Store export |
| `background` | The splash screen's color, and what Android's adaptive icon sits on, such as `"#0E1420"` | White |
| `logo` | A square PNG with a transparent background, at least 432 x 432, shown on the splash screen and in the adaptive icon in place of the icon | None |
| `scheme` | A link scheme that opens the app, such as `ridge` for `ridge://...` | None |
| `domains` | Web domains whose links open the app | None |
| `orientation` | `"portrait"` or `"landscape"` keeps a phone that way; `"any"` turns with it | `"any"` |
| `tablets` | `true` builds the iOS app for iPad too | `false` |

`--id` on a build command overrides `id`. Build numbers are made for you from the time, to the minute, separately from `version`.

The file accepts sections, quoted text, numbers, `true` and `false`, lists of quoted text (`["a", "b"]`) and `#` comments. Only the keys on this page work.

## Open the app from links

<<< @/snippets/bank-twila.toml

A scheme starts with a letter, followed by letters, digits, `+`, `-` or `.`, and is stored in lowercase. `http` and `https` are refused: for web links, list host names in `domains`, without `https://` or a path: `domains = ["ridge.example"]`.

The iOS build adds a URL type for the scheme and an `applinks:` entry per domain. The Android build adds an intent filter for the scheme and a verified (`autoVerify`) one for the domains. For domains, your website must also serve `apple-app-site-association` and `assetlinks.json`; Twila doesn't make those. [Links](/docs/links) covers handling them in `on open(link)`.

## Turning and tablets

<<< @/snippets/orientation.toml

By default the app turns with the phone, and views that read [`device.window()`](/docs/views#fit-the-screen-tablets-and-turned-phones) show again for the new size. `orientation = "portrait"` keeps a phone upright; `"landscape"` keeps it on its side, either way round. Tablets always turn, whatever you set: iPad does, and so does Android 16 and later.

`tablets = true` builds the iOS app for iPhone and iPad. The App Store then asks for iPad screenshots too. Without it, it is an iPhone app, which an iPad shows at iPhone size. Android apps run on tablets either way.

## Icon and splash screen

One image makes the home screen icon, Android's adaptive icon and the splash screen. Ridge Bank's:

<<< @/snippets/bank-app-icon.toml

- `icon` is the home screen icon on both phones. On Android it's also the adaptive icon: it fills the part the launcher shows, on `background`.
- While the app starts, the splash screen shows the icon in the middle of `background`: iOS's launch screen, and Android 12's splash screen (a window background on older phones).
- `logo`, if given, takes the icon's place on the splash screen and in the adaptive icon. Use it for a mark with a transparent background that would look cramped as a full icon.

`twila build` makes every size from the one image. Use a square 1024 x 1024 PNG for `icon`; App Store export refuses an icon with an alpha channel or any transparency. `background` is a color written `#RRGGBB`.

## Environments and secrets

`[env]`, `[env.<name>]` and `[secrets]` give the values `env.name` reads, per environment:

<<< @/snippets/bank-env.toml

`[env]` gives every environment's values and `[env.staging]` overrides them for one. `[secrets]` names the environment variable each secret is read from when building, never the value. See [Environments and secrets](/docs/environments).

## Signing team for iOS

An iPhone build is signed by your Apple Developer team. Put its ID under `[ios]` so you don't pass `--team` on every build:

```toml
[ios]
team = "ABCDE12345"
```

`twila new` writes this commented out. The ID is 10 characters, uppercase letters or digits, in quotes; Xcode > Settings > Accounts shows it. `--team` or the `TWILA_TEAM` environment variable win over it. `team` is the only key in `[ios]`. A bad ID stops `twila check` and `twila build ios`, naming the line:

```text
error: twila.toml: line 2: `team` is a 10-character Apple team ID in quotes, like `team = "ABCDE12345"` (Xcode > Settings > Accounts shows it)
```

Without a team from any of the three, an iPhone build stops and says where to put one. `--simulator` needs no team. See [Building for iOS](/docs/ios#build-a-release).

## Jetpack Compose

If an Android [native view](/docs/native-modules#show-a-native-view) uses `ComposeView`, add:

```toml
[android]
compose = true
```

The default is `false`. It adds the Compose plugin and libraries to the build; Twila's built-in controls stay native Android views.

## The upload key

Google Play takes App Bundles signed with your upload key. Name it in `[android]`:

```toml
[android]
keystore = "~/.twila-keys/jotter/upload.jks"   # ~ is your home folder
keyAlias = "upload"                           # the default
```

Keep the keystore outside the project: a build stops if it's inside, where it could be committed. Its password never goes in twila.toml. It comes from `TWILA_KEYSTORE_PASSWORD` (a variable, or a line in `.env` beside twila.toml), else from a file called `password` beside the keystore. `TWILA_KEYSTORE` and `TWILA_KEY_ALIAS` override the other two, for CI. See [Android](/docs/android#sign-for-google-play).

## Permissions

Each permission the app asks for needs a reason, which the phone shows in its prompt:

```toml
[permissions]
camera = "To scan a merchant's QR code to pay"
contacts = "To pick who to send money to"
```

The keys are the `Permission` cases: `camera`, `photos`, `notifications`, `microphone`, `location`, `locationAlways`, `contacts`, `calendar` and `bluetooth`. Another key, or an empty reason, is an error that names the line.

Ridge Bank scans shops' QR codes, photographs receipts and finds the nearest branch:

<<< @/snippets/bank-permissions.toml

| Feature | Needs |
| --- | --- |
| `Camera.takePhoto`, `CameraView`, `Scanner.scan` | `camera` |
| `Camera.recordVideo` | `camera` and `microphone` |
| `Audio.record` | `microphone` |
| `Location.current`, `on location` | `location` (while the app is in use) |
| `Location.watch`, `on region` | `location` and `locationAlways` (with the app behind or closed); see [Watching places](/docs/geofencing) |
| `Calendar.events` | `calendar`: `NSCalendarsFullAccessUsageDescription` on iOS, `READ_CALENDAR` on Android. Only an app that names it carries the code that reads |
| `Photos.pick`, `files.pick` | Nothing: the system pickers show the app only what the person picks |
| `Contacts.pick`, `Calendar.add` | Nothing: the system's contact picker and event editor. The iOS build writes their Info.plist reasons itself. Don't add `contacts` for the picker alone: that key is for `Permissions.ask(.contacts)`, and adds `READ_CONTACTS` on Android |
| `Store.products`, `buy`, `entitlements`, `restore` | Nothing. Products are set up in App Store Connect and the Play Console, and named in code |

See [Location, photos, scanning and audio](/docs/location-media) and [In-app purchases, contacts and calendar](/docs/purchases).

| Build | Writes |
| --- | --- |
| iOS | The Info.plist usage strings: `NSCameraUsageDescription`, `NSPhotoLibraryUsageDescription`, `NSMicrophoneUsageDescription`, `NSLocationWhenInUseUsageDescription`, `NSContactsUsageDescription`. The camera always has one, since `Camera.takePhoto` needs it. Code for photos, contacts and location the app doesn't name is left out, as the App Store wants. An app that calls `Contacts.pick` or `Calendar.add` also gets `NSContactsUsageDescription` or `NSCalendarsWriteOnlyAccessUsageDescription`, and only those apps carry the picker or the editor |
| Android | A `<uses-permission>` entry for each: `CAMERA`, `READ_MEDIA_IMAGES` and `READ_MEDIA_VIDEO` for photos, `RECORD_AUDIO` for the microphone, `ACCESS_COARSE_LOCATION` and `ACCESS_FINE_LOCATION` for location, `READ_CONTACTS`. An app that sells gets Google Play Billing, which brings `BILLING` |

Asking for a permission that isn't named is a no, not a crash, and the log says what to add. See [Permissions and hand-offs](/docs/permissions).

## Maps

A [`Map`](/docs/views#maps) on Android and in the web preview draws OpenFreeMap's free style, which needs no account or key. To use another MapLibre style, such as a paid provider or your own tiles, give its `https` address:

```toml
[maps]
style = "https://tiles.example/style.json"
```

`style` is the only key in `[maps]`, and it must start with `https://`. Release builds put it in the app, and the Android dev host gets it from `twila dev`. iOS draws Apple's maps and doesn't use it. OpenFreeMap is a free public service with no guarantees, so an app that depends on its map should set its own style.

## Sign-in

Each `[auth.<name>]` table is a provider for [`Auth.signIn`](/docs/sign-in). Ridge Bank's:

<<< @/snippets/bank-auth.toml

| Table | Keys |
| --- | --- |
| `[auth.google]` | `client`, a client id from Google Cloud's console |
| `[auth.apple]` | None; `scopes` at most. iPhone only |
| `[auth.<name>]` | `client`, and `issuer`, or `authorize` and `token`, for any OpenID Connect provider |

Every table also takes `ios`, `android` and `web` client ids, `scopes` and `redirect`. Sign-in comes back to `<scheme>:/auth`, from `[app] scheme`; Google's to its client id reversed. Release builds register each redirect scheme, and the iOS build adds the Sign in with Apple capability for `[auth.apple]`. A mistake in a table stops `twila check` and builds, naming the line. See [Sign-in](/docs/sign-in#name-the-providers-in-twila-toml).

## Card payments

`[pay]` says who Apple Pay and Google Pay pay, and `[pay.gateway]` how Google Pay makes its token for your provider. Only apps that call `Pay` need them:

<<< @/snippets/standalone/shop/twila.toml{toml}

| Key | Sets |
| --- | --- |
| `merchant` | Apple Pay's merchant id. Needed for iOS |
| `name` | Who the sheet says is paid; the app's name unless given |
| `country` | The merchant's two-letter country code. Needed |
| `networks` | The cards taken; `visa`, `mastercard` and `amex` unless given |
| `google` | Google Pay's environment, `test` or `production` |
| `googleMerchant` | Google Pay's merchant id, for `production` |

`[pay.gateway]` is passed to Google Pay as written, and needs `gateway`. A mistake stops `twila check` and builds, naming the line. See [Card payments](/docs/payments#say-who-s-paid-in-twila-toml).

## Packages

`[dependencies]` lists the packages the app uses. `twila add` writes it, with twila.lock beside it:

<<< @/snippets/bank-dependencies.toml

`[registry] index` names the git repository, or folder, that `twila add charts` looks names up in. A folder that is a package has `[package]` with its `name` and `version` instead. See [Packages](/docs/packages).

## Push and background refresh

<<< @/snippets/bank-push.toml

| Section | Key | Sets |
| --- | --- | --- |
| `[push]` | `android` | The app's `google-services.json` from Firebase, for push on Android. iOS needs nothing here |
| `[background]` | `refresh` | The least minutes between background refreshes, 15 or more; 30 unless you say |
| `[background]` | `location` | `true` keeps `on location` hearing the phone with the app behind; see [Watching places](/docs/geofencing#location-with-the-app-behind) |

Without `[push] android`, an Android app that takes push still builds, with a warning, and gets no token. See [Push and background refresh](/docs/push#twila-toml).

## Over-the-air updates

```toml
[updates]
key = "cc2645b502c18f52eb7532aa975d66cb581604427adf9a53279dbfee8d95efd6"
url = "https://updates.example.com/split"
```

| Key | Sets |
| --- | --- |
| `url` | Where the update files live, `https://...` |
| `key` | The public signing key; `twila publish-update --new-key` writes it |
| `signingKey` | The variable, or `.env` line, with the private key; `TWILA_UPDATE_KEY` unless you say |
| `channel` | The channel builds follow; the environment built unless you say |

See [Over-the-air updates](/docs/updates).

## Native code and assets

| Folder in the project folder | Holds |
| --- | --- |
| `native/ios/*.swift` | Swift for [native modules](/docs/native-modules) |
| `native/android/*.kt` | Kotlin for native modules, in package `twila.app` |
| `assets/` | Images, sounds, videos and [Lottie](/docs/animation#play-a-lottie-animation) `.json` files; release builds copy every non-hidden file and folder |

A program with a `game` turns on the game renderer by itself; there's no setting for it. In the same way, `twila build android` adds lottie-android only to an app that shows a `Lottie`, and ZXing only to one that calls `Scanner.scan`, and Google Pay's wallet library only to one that calls `Pay`; `twila build ios` leaves the Lottie framework out of an app without one.

**Next:** give each environment its own values in [Environments and secrets](/docs/environments).
