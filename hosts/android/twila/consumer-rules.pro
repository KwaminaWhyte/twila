# Rust calls these by name over JNI; R8 must keep them.
-keep class dev.twila.TwilaNative { *; }
-keep class dev.twila.TextMeasurer { *; }
-keep class dev.twila.TwilaHttp { *; }
-keep class dev.twila.TwilaStreams { *; }
-keep class dev.twila.TwilaBridge { *; }
# Store.askForReview: only apps that ask for a review carry Play's library.
-dontwarn com.google.android.play.core.review.**
-dontwarn com.google.android.gms.tasks.**
# Lottie: only apps that show a `Lottie` carry Airbnb's library.
-dontwarn com.airbnb.lottie.**
# MapLibre: only apps that show a `Map` carry it.
-dontwarn org.maplibre.**
# In-app purchases: only apps that sell something carry Play Billing.
-dontwarn com.android.billingclient.**
# Scanner.scan: only apps that scan carry ZXing.
-dontwarn com.journeyapps.barcodescanner.**
-dontwarn com.google.zxing.**
# Pay.request: only apps that pay carry Play services' wallet (ADR-043).
-dontwarn com.google.android.gms.wallet.**
-dontwarn com.google.android.gms.common.api.**
# Push: only apps that take push notifications carry Firebase Messaging.
-dontwarn com.google.firebase.**
