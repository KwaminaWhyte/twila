//! Long-form explanations for `kente explain <code>`.

pub struct Entry {
    pub code: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub const ENTRIES: &[Entry] = &[
    Entry {
        code: "E0701",
        title: "Rust isn't installed",
        body: "\
Kente compiles your app to native code by turning it into Rust and building
that with `rustc` and `cargo`. `rustup` installs and updates them, and adds the
targets for each kind of phone.

How to fix:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Then open a new terminal so `cargo` is on your PATH, and run `kente doctor` again.",
    },
    Entry {
        code: "E0702",
        title: "Rust can't build for a phone yet",
        body: "\
Rust needs a \"target\" for every kind of device it builds for. Your computer's
own target comes with Rust; phone targets have to be added once.

Android: Kente builds for 64-bit ARM (`aarch64-linux-android`) and 32-bit ARM
(`armv7-linux-androideabi`), because many budget phones are still 32-bit.
iOS: Kente builds for iPhones (`aarch64-apple-ios`) and the simulator on Apple
silicon Macs (`aarch64-apple-ios-sim`).

How to fix:

    rustup target add aarch64-linux-android armv7-linux-androideabi
    rustup target add aarch64-apple-ios aarch64-apple-ios-sim",
    },
    Entry {
        code: "E0703",
        title: "cargo-ndk isn't installed",
        body: "\
`cargo-ndk` points Rust at the Android NDK's compilers and linkers, so the
native part of your app builds for each Android ABI.

How to fix:

    cargo install cargo-ndk",
    },
    Entry {
        code: "E0704",
        title: "no suitable Java JDK",
        body: "\
Android apps are packaged by Gradle, which runs on Java. The Android Gradle
plugin needs JDK 17 or newer. Kente uses the JDK in `JAVA_HOME` if it's set,
otherwise the `java` on your PATH.

How to fix (macOS):

    brew install --cask zulu@17
    export JAVA_HOME=$(/usr/libexec/java_home -v 17)

Linux:

    sudo apt install openjdk-17-jdk

Put the `export` line in your shell profile so new terminals get it too.",
    },
    Entry {
        code: "E0705",
        title: "the Android SDK is missing or incomplete",
        body: "\
The Android SDK has the platform libraries apps are built against and `adb`,
which installs apps on a phone. Kente looks in `ANDROID_HOME`, then
`ANDROID_SDK_ROOT`, then the place Android Studio puts it
(`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux).

How to fix:

1. Install Android Studio from https://developer.android.com/studio and open it
   once; it downloads the SDK.
2. Tell Kente where it is:

    export ANDROID_HOME=\"$HOME/Library/Android/sdk\"

If the SDK is there but `adb` is missing:

    \"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager\" --install platform-tools",
    },
    Entry {
        code: "E0706",
        title: "the Android NDK is missing",
        body: "\
The NDK has the compilers that turn your app's native code into Android
libraries. Kente uses `ANDROID_NDK_HOME` if it's set, otherwise the newest NDK
inside the SDK's `ndk/` folder.

How to fix:

    \"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager\" --install \"ndk;27.1.12297006\"

Or in Android Studio: Settings > Languages & Frameworks > Android SDK >
SDK Tools > NDK (Side by side).",
    },
    Entry {
        code: "E0707",
        title: "Xcode isn't ready",
        body: "\
Building for iPhone needs the full Xcode app, selected with `xcode-select`, with
its license accepted. The Command Line Tools alone aren't enough.

How to fix:

1. Install Xcode from the Mac App Store.
2. Select it and accept the license:

    sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
    sudo xcodebuild -license accept",
    },
];

pub fn lookup(code: &str) -> Option<&'static Entry> {
    let code = code.trim().to_ascii_uppercase();
    ENTRIES.iter().find(|e| e.code == code)
}

pub fn render(entry: &Entry) -> String {
    format!("{}: {}\n\n{}\n", entry.code, entry.title, entry.body)
}
