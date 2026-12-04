---
title: App configuration
description: Set the app name, ID, version and icon in kente.toml.
lastUpdated: 1796342400000
prev: { text: Error index, link: /docs/error-index }
next: { text: Building for Android, link: /docs/android }
---

# App configuration

Both native release builders read `kente.toml` beside the app's `.kn` file. This file configures the app being built. The website's separate `site.config.json` configures this site.

## The app table

The following TOML example is copied from the repository's iOS host guide at commit `50163f3`:

<<< @/snippets/kente.toml

| Key | Purpose | Default |
| --- | --- | --- |
| `name` | Display name under the icon. | The name declared by `app`. |
| `id` | Android application ID or iOS bundle ID. | A generated `dev.kente.app` ID based on the filename. |
| `version` | User-facing app version. | `1.0.0` |
| `icon` | PNG source for the app icon. | Unset; required for App Store export. |

`--id` on a build command overrides the ID in the file. The icon path is relative to the folder containing `kente.toml`. If there is no configuration file, the builder uses its defaults.

## Supported values

The current parser reads sections, quoted text assignments, boolean assignments and comments. `[app]` supports only `name`, `id`, `version` and `icon`. Versions have one to three numeric parts, such as `1.2.0`. IDs use dotted lowercase words, such as `com.example.todos`.

Package and permission tables are future work. Do not assume arbitrary TOML settings or unlisted app keys are supported.

## Enable Jetpack Compose

For an Android [native component](/docs/native-modules#declare-a-native-view) implemented with ComposeView, add an `[android]` section with `compose = true`. The default is false. This is the only supported key in that section, and it accepts a boolean rather than a quoted string.

The release builder enables the Kotlin Compose plugin, the Compose build feature and the UI, foundation and Material 3 dependencies. It still expects the component implementation in `native/android/*.kt`, in package `kente.app`. Enabling Compose does not convert the built-in Kente controls into Compose views.

## Native code and assets

Keep iOS implementations in `native/ios/*.swift` and Android implementations in `native/android/*.kt` beside the app file. Release builds generate their bridge contracts and compile these sources into the app; standard dev hosts cannot hot-load app-specific native source. See [Native modules](/docs/native-modules) for naming and registration.

Place images and sounds in an `assets/` folder beside the `.kn` file. Both release builders copy its non-hidden files and folders. Native dev sessions currently transfer only top-level, non-hidden files whose names contain no whitespace. Apps with a game declaration automatically enable the game renderer in their release runtime. No TOML game toggle is required.

## Icons and build numbers

Use a 1024 x 1024 square PNG. The App Store path rejects an icon with an alpha channel or transparency. The builders generate time-based native build numbers automatically; these are separate from the user-facing `version` and currently use minute precision.

## Build the app

See [Building for Android](/docs/android) and [Building for iOS](/docs/ios) for release commands, signing and store export.
