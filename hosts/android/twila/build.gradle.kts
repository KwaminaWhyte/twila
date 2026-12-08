plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.twila"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    // docs/03 §3: lists are RecyclerViews; nothing else beyond the platform.
    implementation("androidx.recyclerview:recyclerview:1.4.0")
    // camera.takePhoto's FileProvider (ADR-017). RecyclerView brings it
    // already: named here because Twila uses it directly. Adds nothing.
    implementation("androidx.core:core:1.13.1")
    // List(refresh:): Android's own pull-to-refresh; the platform has none.
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.1.0")
    // Chart (ADR-042): ExploreByTouchHelper lets TalkBack visit each value.
    // RecyclerView brings it already: named here because Twila uses it.
    implementation("androidx.customview:customview:1.1.0")
    // Map (ADR-021): Android has no map of its own. MapLibre is open source
    // and draws any MapLibre style; OpenFreeMap's needs no key or account.
    // Its native library is 12 MB on arm64: only apps that show a `Map`
    // carry it; `twila build` adds it to theirs.
    compileOnly("org.maplibre.gl:android-sdk:13.8.0")
    // http.socket and http.events: Android has no WebSocket of its own.
    // MapLibre uses the same OkHttp 4.12, so an app with a map gets one copy.
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    // Store.askForReview: Google Play's in-app review prompt; Play has no
    // other way to rate an app without leaving it (ADR-025). Only apps that
    // ask for a review carry it: `twila build` adds it to theirs.
    compileOnly("com.google.android.play:review:2.0.1")
    // Lottie (ADR-031): Airbnb's player draws the `Lottie` view. Only apps
    // that show one carry it: `twila build` adds it to theirs.
    compileOnly("com.airbnb.android:lottie:6.7.1")
    // Store.products / buy / entitlements / restore (ADR-036): Google Play
    // Billing, the only way to sell in an app on Play. Only apps that sell
    // something carry it: `twila build` adds it to theirs.
    compileOnly("com.android.billingclient:billing:8.3.0")
    // Scanner.scan: Android has no barcode reader of its own. ZXing reads
    // every kind on any phone, with no Play services (ML Kit needs them, and
    // CameraX besides). Only apps that scan carry it: `twila build` adds it
    // to theirs (ADR-032).
    compileOnly("com.journeyapps:zxing-android-embedded:4.3.0")
    // Push (ADR-034): Android's push service is Firebase Cloud Messaging,
    // which has no other client. Only apps with `on push` or `on
    // pushToken` and a google-services.json carry it: `twila build` adds it.
    compileOnly("com.google.firebase:firebase-messaging:25.1.0")
    // Pay.request (ADR-043): Google Pay is Play services' wallet library,
    // the only client of Google Pay's sheet. Only apps that call `Pay`
    // carry it: `twila build` adds it to theirs.
    compileOnly("com.google.android.gms:play-services-wallet:20.0.0")
}
