package dev.twila

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors

/**
 * `Image(source)`: a URL or an asset's name. Loaded off the main thread,
 * kept in memory (an eighth of the app's heap) and on disk, and decoded
 * no bigger than the view needs.
 */
internal object ImageLoader {
    private val main = Handler(Looper.getMainLooper())
    private val pool = Executors.newFixedThreadPool(2)
    private val memory = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 8 / 1024).toInt()) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount / 1024
    }

    fun load(context: Context, source: String, view: TwilaImage, widthPx: Int) {
        view.tag = source
        memory.get(source)?.let { view.show(it, fade = false); return }
        view.loading()
        val app = context.applicationContext
        pool.execute {
            val bitmap = try {
                fetch(app, source, widthPx.coerceAtLeast(64))
            } catch (e: Exception) {
                null
            }
            if (bitmap != null) memory.put(source, bitmap)
            main.post {
                if (view.tag != source) return@post
                if (bitmap != null) view.show(bitmap, fade = true) else view.failed()
            }
        }
    }

    private fun fetch(context: Context, source: String, widthPx: Int): Bitmap? {
        val bytes = if (source.startsWith("http://") || source.startsWith("https://")) {
            val dir = File(context.cacheDir, "twila-images").apply { mkdirs() }
            val file = File(dir, hash(source))
            if (file.exists()) {
                file.readBytes()
            } else {
                val c = URL(source).openConnection() as HttpURLConnection
                c.connectTimeout = 15_000
                c.readTimeout = 15_000
                try {
                    if (c.responseCode !in 200..299) return null
                    val b = c.inputStream.use { it.readBytes() }
                    // Written whole, then renamed: a half-written image is never read back.
                    val tmp = File(dir, file.name + ".tmp")
                    tmp.writeBytes(b)
                    tmp.renameTo(file)
                    b
                } finally {
                    c.disconnect()
                }
            }
        } else if (source.startsWith("/")) {
            // A file the phone gave: a photo taken or picked.
            File(source).takeIf { it.isFile }?.readBytes() ?: return null
        } else {
            // An asset, shipped with the app (or sent by `twila dev`).
            val dir = TwilaBridge.assetsDir ?: return null
            File(dir, source).takeIf { it.canonicalPath.startsWith(File(dir).canonicalPath + File.separator) }
                ?.readBytes() ?: return null
        }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= widthPx) sample *= 2
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
    }

    private fun hash(s: String): String =
        MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) }
}
