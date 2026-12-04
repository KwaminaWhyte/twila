package dev.kente.devhost

import android.os.Bundle
import android.util.Log
import dev.kente.KenteActivity
import java.net.HttpURLConnection
import java.net.URL

/**
 * The dev host: the Kente VM on the phone, running code from `kente dev
 * --android` (port 7700, reached through `adb reverse`). When the code
 * changes it reloads in place, keeping state. With no dev server it runs
 * the bundled `app.kn`.
 */
class DevActivity : KenteActivity() {
    private val server = "http://127.0.0.1:7700"
    @Volatile private var version: String? = null
    @Volatile private var running = true

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Thread({ watch() }, "kente-dev").apply { isDaemon = true }.start()
    }

    override fun onDestroy() {
        running = false
        super.onDestroy()
    }

    @Volatile private var mockJson: String? = null

    override fun mocks(): String = mockJson ?: "[]"

    @Volatile private var rewriteLines: String? = null

    override fun rewrites(): String = rewriteLines ?: ""

    override fun source(): String {
        var fetched: String? = null
        val t = Thread {
            version = get("/version")
            fetched = get("/source")
            mockJson = get("/mocks")
            rewriteLines = get("/rewrites")
        }
        t.start()
        t.join(2000)
        return fetched ?: assets.open("app.kn").bufferedReader().readText()
    }

    override fun onStarted(ms: Double) {
        Log.i("Kente", "first frame in %.1f ms".format(ms))
    }

    /** Wait for new code: the server answers `/next` when there is some. */
    private fun watch() {
        while (running) {
            // Not started yet: `source()` records the first version.
            val seen = version
            if (seen == null) {
                Thread.sleep(100)
                continue
            }
            val reply = get("/next?v=$seen", 60_000)
            if (reply == null) {
                Thread.sleep(500)
                continue
            }
            val v = reply.substringBefore('\n')
            val src = reply.substringAfter('\n')
            version = v
            runOnUiThread {
                val start = System.nanoTime()
                reload(src)
                Log.i("Kente", "reloaded in %.1f ms".format((System.nanoTime() - start) / 1e6))
            }
        }
    }

    private fun get(path: String, timeout: Int = 1000): String? = try {
        val c = URL(server + path).openConnection() as HttpURLConnection
        c.connectTimeout = 300
        c.readTimeout = timeout
        try {
            if (c.responseCode == 200) c.inputStream.bufferedReader().readText() else null
        } finally {
            c.disconnect()
        }
    } catch (_: Exception) {
        null
    }
}
