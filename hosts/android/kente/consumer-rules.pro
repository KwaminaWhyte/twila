# Rust calls these by name over JNI; R8 must keep them.
-keep class dev.kente.KenteNative { *; }
-keep class dev.kente.TextMeasurer { *; }
-keep class dev.kente.KenteHttp { *; }
# Store.askForReview: only apps that ask for a review carry Play's library.
-dontwarn com.google.android.play.core.review.**
-dontwarn com.google.android.gms.tasks.**
# Scanner.scan: only apps that scan carry ZXing.
-dontwarn com.journeyapps.barcodescanner.**
-dontwarn com.google.zxing.**
