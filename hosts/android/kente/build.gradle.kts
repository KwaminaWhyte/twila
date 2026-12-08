plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.kente"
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
    // already: named here because Kente uses it directly. Adds nothing.
    implementation("androidx.core:core:1.13.1")
    // List(refresh:): Android's own pull-to-refresh; the platform has none.
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.1.0")
    // Store.askForReview: Google Play's in-app review prompt; Play has no
    // other way to rate an app without leaving it (ADR-022). Only apps that
    // ask for a review carry it: `kente build` adds it to theirs.
    compileOnly("com.google.android.play:review:2.0.1")
}
