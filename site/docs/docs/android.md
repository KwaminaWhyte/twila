---
title: "Building for Android"
description: "Build a release APK or Android App Bundle."
lastUpdated: 1796342400000
prev: {"text": "Error index", "link": "/docs/error-index"}
next: {"text": "Building for iOS", "link": "/docs/ios"}
---

# Building for Android

Android release builds are available today.

## Release build

```sh
kente build android app.kn
kente build android app.kn --aab
```

The build produces release APKs per ABI, with a size report.

<!-- TODO: Document SDK setup, signing and store submission prerequisites. -->
