# Rust calls these by name over JNI; R8 must keep them.
-keep class dev.kente.KenteNative { *; }
-keep class dev.kente.TextMeasurer { *; }
-keep class dev.kente.KenteHttp { *; }
-keep class dev.kente.KenteStreams { *; }
