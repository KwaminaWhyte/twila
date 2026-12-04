package dev.kente

import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/**
 * One HTTP request, called by Rust on a worker thread (never the main one).
 * Gives "status\nbody"; status 0 means no response, with the reason.
 */
object KenteHttp {
    @JvmStatic
    fun fetch(method: String, url: String, body: String?, timeoutMs: Int): String {
        var c: HttpURLConnection? = null
        return try {
            c = URL(url).openConnection() as HttpURLConnection
            c.requestMethod = method
            c.connectTimeout = timeoutMs
            c.readTimeout = timeoutMs
            c.setRequestProperty("Accept", "application/json")
            if (body != null) {
                c.doOutput = true
                c.setRequestProperty("Content-Type", "application/json")
                c.outputStream.use { it.write(body.toByteArray()) }
            }
            val status = c.responseCode
            val stream = if (status >= 400) c.errorStream else c.inputStream
            val text = stream?.bufferedReader()?.use { it.readText() } ?: ""
            "$status\n$text"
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
}
