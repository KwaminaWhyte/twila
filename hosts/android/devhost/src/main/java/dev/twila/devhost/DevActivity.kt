package dev.twila.devhost

import android.os.Bundle
import android.util.Log
import dev.twila.TwilaActivity
import dev.twila.TwilaNative
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.json.JSONArray

/**
 * The dev host: the Twila VM on the phone, running code from `twila dev
 * --android` (port 7700, reached through `adb reverse`). When the code
 * changes it reloads in place, keeping state. With no dev server it runs
 * the bundled `app.twl`.
 */
class DevActivity : TwilaActivity() {
    private val server = "http://127.0.0.1:7700"
    @Volatile private var version: String? = null
    @Volatile private var running = true

    /** What this host was built from: `twila dev` says when it does not match its own sources. */
    private val build by lazy { TwilaNative.build() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Thread({ watch() }, "twila-dev").apply { isDaemon = true }.start()
        Thread({ driveLoop() }, "twila-drive").apply { isDaemon = true }.start()
    }

    override fun onDestroy() {
        running = false
        super.onDestroy()
    }

    @Volatile private var mockJson: String? = null

    override fun mocks(): String = mockJson ?: "[]"

    @Volatile private var rewriteLines: String? = null

    override fun rewrites(): String = rewriteLines ?: ""

    /** The dev server's copy of the app's `assets` folder, kept in sync. */
    override fun assetsDir(): String = java.io.File(cacheDir, "assets").path

    /**
     * Fetch the assets that changed: the server lists "name size" per line.
     * Off the main thread.
     */
    private fun syncAssets() {
        val list = get("/assets") ?: return
        val dir = java.io.File(assetsDir()).apply { mkdirs() }
        for (line in list.lines()) {
            val name = line.substringBeforeLast(' ', "").takeIf { it.isNotEmpty() && !it.contains('/') } ?: continue
            val size = line.substringAfterLast(' ').toLongOrNull() ?: continue
            val f = java.io.File(dir, name)
            if (f.exists() && f.length() == size) continue
            val bytes = getBytes("/asset/" + java.net.URLEncoder.encode(name, "UTF-8").replace("+", "%20")) ?: continue
            val tmp = java.io.File(dir, "$name.part")
            tmp.writeBytes(bytes)
            tmp.renameTo(f)
        }
    }

    override fun source(): String {
        var got: List<String?>? = null
        val t = Thread {
            got = listOf(get("/version"), get("/source?host=android&build=${build}"), get("/mocks"), get("/rewrites"), get("/maps"))
            syncAssets()
        }
        t.start()
        t.join(2000)
        val g = got
        if (g != null && g[1] != null) {
            version = g[0]
            mockJson = g[2]
            rewriteLines = g[3]
            // twila.toml's `[maps] style`, as a release build has it.
            g[4]?.trim()?.takeIf { it.startsWith("https://") }?.let { dev.twila.TwilaMaps.style = it }
            return g[1]!!
        }
        // The bundled app; the server's code comes as a reload, and drive
        // commands wait for it.
        version = "0"
        return assets.open("app.twl").bufferedReader().readText()
    }

    override fun onStarted(ms: Double) {
        Log.i("Twila", "first frame in %.1f ms".format(ms))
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
            syncAssets()
            runOnUiThread {
                val start = System.nanoTime()
                reload(src)
                Log.i("Twila", "reloaded in %.1f ms".format((System.nanoTime() - start) / 1e6))
            }
        }
    }

    /** `twila drive` commands: the server holds `/drive-next` until one comes. */
    private fun driveLoop() {
        while (running) {
            // The version says which code this runs: a session ignores
            // a phone still running another one's.
            val cmd = get("/drive-next?host=android&v=${version ?: "0"}&build=${build}", 35_000)
            if (cmd == null) {
                Thread.sleep(500)
                continue
            }
            if (cmd.isEmpty()) continue
            val reply = try {
                runDrive(cmd)
            } catch (e: Exception) {
                "err\n" + (e.message ?: e.toString())
            }
            post("/drive-result", reply)
        }
    }

    private fun runDrive(cmd: String): String {
        val args = JSONArray(cmd)
        if (args.length() < 2 || args.getString(0) != "wait") return onUi { drive(cmd) }
        // Wait on the phone's own clock, checking every 50 ms.
        val text = args.getString(1)
        val given = if (args.length() > 2) args.getString(2) else "5"
        val secs = given.trimEnd('s').toDoubleOrNull() ?: return "err\n`$given` isn't a number of seconds"
        val sees = JSONArray(listOf("sees", text)).toString()
        val deadline = System.nanoTime() + (secs * 1e9).toLong()
        while (true) {
            val r = onUi { drive(sees) }
            if (r.startsWith("ok\n") || r.startsWith("err\nthe app crashed")) return r
            if (System.nanoTime() > deadline) {
                return "err\n\"$text\" didn't show within $given s. The screen shows:\n" + r.substringAfter('\n')
            }
            Thread.sleep(50)
        }
    }

    /** Run [f] on the main thread and wait for its answer. */
    private fun onUi(f: () -> String): String {
        var out = "err\nthe app's main thread didn't answer within 10 s"
        val done = CountDownLatch(1)
        runOnUiThread {
            try {
                out = f()
            } finally {
                done.countDown()
            }
        }
        done.await(10, TimeUnit.SECONDS)
        return out
    }

    private fun post(path: String, body: String) {
        try {
            val c = URL(server + path).openConnection() as HttpURLConnection
            c.connectTimeout = 300
            c.readTimeout = 2000
            c.requestMethod = "POST"
            c.doOutput = true
            val bytes = body.toByteArray()
            c.setFixedLengthStreamingMode(bytes.size)
            c.outputStream.use { it.write(bytes) }
            c.responseCode
            c.disconnect()
        } catch (_: Exception) {
        }
    }

    private fun getBytes(path: String): ByteArray? = try {
        val c = URL(server + path).openConnection() as HttpURLConnection
        c.connectTimeout = 300
        c.readTimeout = 10_000
        try {
            if (c.responseCode == 200) c.inputStream.readBytes() else null
        } finally {
            c.disconnect()
        }
    } catch (_: Exception) {
        null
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
