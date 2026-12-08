package dev.twila

import java.net.HttpURLConnection
import java.net.URL

/**
 * Over-the-air updates of a release app's program (ADR-035). The runtime
 * decides and checks everything; this only downloads. An update is looked
 * for at launch and when the app comes back, in the background, and taken
 * at the next launch.
 */
object TwilaUpdates {
    @Volatile private var checking = false

    /** Look for a newer update and keep it for the next launch. */
    fun check() {
        if (checking) return
        val address = TwilaNative.updatesUrl() ?: return
        checking = true
        Thread {
            try {
                val manifest = fetch(address)?.toString(Charsets.UTF_8) ?: return@Thread
                val bundle = TwilaNative.updatesWants(manifest) ?: return@Thread
                val bytes = fetch(bundle) ?: return@Thread
                if (!TwilaNative.updatesStage(manifest, bytes)) {
                    android.util.Log.w("Twila", "update not taken: it didn't check")
                }
            } catch (e: Exception) {
                android.util.Log.w("Twila", "update check failed: $e")
            } finally {
                checking = false
            }
        }.start()
    }

    private fun fetch(address: String): ByteArray? {
        val c = URL(address).openConnection() as HttpURLConnection
        c.useCaches = false
        c.connectTimeout = 15_000
        c.readTimeout = 30_000
        return try {
            if (c.responseCode == 200) c.inputStream.use { it.readBytes() } else null
        } finally {
            c.disconnect()
        }
    }
}
