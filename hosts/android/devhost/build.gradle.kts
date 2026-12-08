plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.twila.devhost"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.twila.devhost"
        minSdk = 24
        targetSdk = 36
        versionCode = 1
        versionName = "0.0.0"
        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }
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
    implementation(project(":twila"))
    // Store.askForReview works in any app the dev host runs.
    implementation("com.google.android.play:review:2.0.1")
    // The `Lottie` view works in any app the dev host runs (ADR-031).
    implementation("com.airbnb.android:lottie:6.7.1")
    // Store.products, buy and restore work in any app the dev host runs
    // (ADR-036); Play answers only for an app it sells, so the dev host
    // shows no products.
    implementation("com.android.billingclient:billing:8.3.0")
    // Pay.request works in any app the dev host runs (ADR-043), in Google
    // Pay's test environment.
    implementation("com.google.android.gms:play-services-wallet:20.0.0")
    // Scanner.scan works in any app the dev host runs.
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // The `Map` view works in any app the dev host runs (ADR-021).
    implementation("org.maplibre.gl:android-sdk:13.8.0")
}
