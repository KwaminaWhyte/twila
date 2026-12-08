package dev.kente

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import okhttp3.Call
import okhttp3.Callback
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import java.io.IOException
import java.util.concurrent.TimeUnit

/**
 * `http.socket` over OkHttp's WebSocket, `http.events` over an OkHttp call
 * read line by line, and the phone's connection (ConnectivityManager) for
 * `device.online()`. Rust calls [open], [send] and [close] on the main
 * thread; what each connection says goes back on the main thread. Each is
 * one try: the runtime connects again after a drop.
 *
 * OkHttp because Android has no WebSocket of its own; MapLibre (ADR-021)
 * already brings OkHttp 4.12 into every app, so this adds nothing.
 */
object KenteStreams {
    private val main = Handler(Looper.getMainLooper())
    private val live = HashMap<Long, Live>()
    private var watching = false

    // Quiet event streams wait long; pings keep sockets open through NATs.
    private val client: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .readTimeout(5, TimeUnit.MINUTES)
            .pingInterval(30, TimeUnit.SECONDS)
            .build()
    }

    private class Live(var socket: WebSocket? = null, var call: Call? = null)

    /** Hear the phone's connection come and go. Once, from the activity. */
    fun watch(context: Context) {
        if (watching) return
        watching = true
        val cm = context.applicationContext.getSystemService(ConnectivityManager::class.java) ?: return
        fun online(): Boolean {
            val caps = cm.getNetworkCapabilities(cm.activeNetwork ?: return false) ?: return false
            return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }
        KenteNative.setOnline(online())
        val tell = { main.post { val on = online(); KenteBridge.send { KenteNative.setOnline(on) } } }
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { tell() }
            override fun onLost(network: Network) { tell() }
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) { tell() }
        })
    }

    /** What stream [id] said, unless it was closed meanwhile. */
    private fun say(id: Long, kind: Int, event: String? = null, text: String = "", eventId: String? = null) {
        main.post {
            if (!live.containsKey(id)) return@post
            if (kind == 2) live.remove(id)
            KenteBridge.send { KenteNative.streamEvent(id, kind, event, text, eventId) }
        }
    }

    @JvmStatic
    fun open(id: Long, socket: Boolean, url: String, headers: String) {
        val builder = try {
            Request.Builder().url(url)
        } catch (e: IllegalArgumentException) {
            live[id] = Live()
            say(id, 2, text = "not a web address: $url")
            return
        }
        for (line in headers.split('\n')) {
            val i = line.indexOf(':')
            if (i > 0) builder.header(line.substring(0, i).trim(), line.substring(i + 1).trim())
        }
        val l = Live()
        live[id] = l
        if (socket) {
            l.socket = client.newWebSocket(builder.build(), object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) { say(id, 0) }
                override fun onMessage(webSocket: WebSocket, text: String) { say(id, 1, text = text) }
                override fun onMessage(webSocket: WebSocket, bytes: ByteString) { say(id, 1, text = bytes.utf8()) }
                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    webSocket.close(1000, null)
                    say(id, 2, text = "closed by the server ($code)")
                }
                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    say(id, 2, text = t.message ?: "the connection failed")
                }
            })
        } else {
            val call = client.newCall(builder.build())
            l.call = call
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    say(id, 2, text = e.message ?: "the connection failed")
                }

                override fun onResponse(call: Call, response: Response) {
                    response.use { r ->
                        if (r.code != 200) {
                            say(id, 2, text = "HTTP ${r.code}")
                            return
                        }
                        say(id, 0)
                        read(id, r)
                    }
                }
            })
        }
    }

    /** `text/event-stream`, a line at a time; a blank line ends an event. */
    private fun read(id: Long, r: Response) {
        val source = r.body?.source() ?: return say(id, 2, text = "no body")
        var event = ""
        val data = ArrayList<String>()
        var eventId: String? = null
        try {
            while (true) {
                val line = source.readUtf8Line() ?: break
                if (line.isEmpty()) {
                    if (data.isNotEmpty()) say(id, 1, if (event.isEmpty()) "message" else event, data.joinToString("\n"), eventId)
                    event = ""
                    data.clear()
                    continue
                }
                if (line.startsWith(":")) continue
                val i = line.indexOf(':')
                val field = if (i < 0) line else line.substring(0, i)
                var value = if (i < 0) "" else line.substring(i + 1)
                if (value.startsWith(" ")) value = value.substring(1)
                when (field) {
                    "event" -> event = value
                    "data" -> data.add(value)
                    "id" -> eventId = value
                }
            }
            say(id, 2, text = "the server ended it")
        } catch (e: IOException) {
            say(id, 2, text = e.message ?: "the connection dropped")
        }
    }

    @JvmStatic
    fun send(id: Long, text: String) {
        live[id]?.socket?.send(text)
    }

    @JvmStatic
    fun close(id: Long) {
        val l = live.remove(id) ?: return
        l.socket?.close(1000, null)
        l.call?.cancel()
    }
}
