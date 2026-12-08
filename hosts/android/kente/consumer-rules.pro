# Rust calls these by name over JNI; R8 must keep them.
-keep class dev.kente.KenteNative { *; }
-keep class dev.kente.TextMeasurer { *; }
-keep class dev.kente.KenteHttp { *; }
-keep class dev.kente.KenteStreams { *; }
# Store.askForReview: only apps that ask for a review carry Play's library.
-dontwarn com.google.android.play.core.review.**
-dontwarn com.google.android.gms.tasks.**
# Lottie: only apps that show a `Lottie` carry Airbnb's library.
-dontwarn com.airbnb.lottie.**
# In-app purchases: only apps that sell something carry Play Billing.
-dontwarn com.android.billingclient.**
# Scanner.scan: only apps that scan carry ZXing.
-dontwarn com.journeyapps.barcodescanner.**
-dontwarn com.google.zxing.**
# Pay.request: only apps that pay carry Play services' wallet (ADR-043).
-dontwarn com.google.android.gms.wallet.**
