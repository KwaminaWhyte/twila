package dev.kente

import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/**
 * One try of an HTTP request, called by Rust on a worker thread (never the
 * main one). Gives the status, "name: value" header lines, a blank line and
 * the body; status 0 means no response, with the reason. A download (`to`)
 * goes straight to its file. Says how far it has got through
 * [KenteNative.httpProgress] and stops when [KenteNative.httpCancelled].
 */
object KenteHttp {
    private const val CHUNK = 64 * 1024

    private class Cancelled : Exception()

    private class NotSaved(message: String) : Exception(message)

    @JvmStatic
    fun fetch(
        id: Long,
        method: String,
        url: String,
        headers: String,
        body: ByteArray?,
        to: String?,
        timeoutMs: Int,
    ): String {
        var c: HttpURLConnection? = null
        return try {
            c = URL(url).openConnection() as HttpURLConnection
            // Android's HttpURLConnection (OkHttp inside) takes PATCH too.
            c.requestMethod = method
            c.connectTimeout = timeoutMs
            c.readTimeout = timeoutMs
            for (line in headers.split('\n')) {
                val i = line.indexOf(':')
                if (i > 0) c.setRequestProperty(line.substring(0, i).trim(), line.substring(i + 1).trim())
            }
            if (body != null) {
                c.doOutput = true
                c.setFixedLengthStreamingMode(body.size)
                c.outputStream.use { out ->
                    var sent = 0
                    while (sent < body.size) {
                        if (KenteNative.httpCancelled(id)) throw Cancelled()
                        val n = minOf(CHUNK, body.size - sent)
                        out.write(body, sent, n)
                        sent += n
                        if (body.size > CHUNK) KenteNative.httpProgress(id, sent.toDouble() / body.size)
                    }
                }
            }
            val status = c.responseCode
            val head = StringBuilder("$status\n")
            for ((name, values) in c.headerFields) {
                if (name != null) head.append(name).append(": ").append(values.joinToString(", ")).append('\n')
            }
            head.append('\n')
            if (to != null && status in 200..299) {
                save(id, c.inputStream, c.contentLengthLong, File(to))
                head.toString()
            } else {
                val stream = if (status >= 400) c.errorStream else c.inputStream
                head.append(stream?.bufferedReader()?.use { it.readText() } ?: "").toString()
            }
        } catch (e: Cancelled) {
            "0\ncancelled"
        } catch (e: NotSaved) {
            "0\ncouldn't save the download: ${e.message}"
        } catch (e: SocketTimeoutException) {
            "0\nThe request timed out."
        } catch (e: UnknownHostException) {
            "0\nYou're offline, or the server can't be reached."
        } catch (e: IOException) {
            "0\nYou're offline, or the server can't be reached."
        } catch (e: Exception) {
            "0\nThe request couldn't be made: ${e.message}"
        } finally {
            c?.disconnect()
        }
    }

    /** The body into [dest], whole or not at all. */
    private fun save(id: Long, input: InputStream, length: Long, dest: File) {
        dest.parentFile?.mkdirs()
        if (dest.parentFile?.isDirectory == false) throw NotSaved("can't make ${dest.parent}")
        val part = File(dest.path + ".kente-part")
        input.use { from ->
            part.outputStream().use { out ->
                val buf = ByteArray(CHUNK)
                var got = 0L
                while (true) {
                    if (KenteNative.httpCancelled(id)) {
                        part.delete()
                        throw Cancelled()
                    }
                    val n = from.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    got += n
                    if (length > 0) KenteNative.httpProgress(id, got.toDouble() / length)
                }
            }
        }
        if (!part.renameTo(dest)) {
            dest.delete()
            if (!part.renameTo(dest)) throw NotSaved("can't write ${dest.name}")
        }
    }
}
