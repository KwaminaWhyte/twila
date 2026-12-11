package dev.twila

import android.app.Activity
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothStatusCodes
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelUuid
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/**
 * `bluetooth` (core.twl, ADR-056): Bluetooth Low Energy devices nearby,
 * with the platform's `BluetoothLeScanner` and `BluetoothGatt`, no library.
 *
 * The runtime sends UUIDs in Twila's form (short "180D" for the Bluetooth
 * SIG's own, else the full one) and takes either back. A failure answers
 * `{"error": case}` with a `BluetoothError` case. Android 12 and later ask
 * for "Nearby devices" (`BLUETOOTH_SCAN`, `BLUETOOTH_CONNECT`); before
 * that, scanning needs location (`twila build` writes both into the
 * manifest from `[permissions] bluetooth`).
 *
 * GATT does one thing at a time on a connection: reads, writes and
 * subscriptions wait in a queue per device, each going when the one
 * before it answers. Callbacks come on a binder thread; everything here
 * runs on the main thread.
 */
@Suppress("MissingPermission")
internal object TwilaBluetooth {
    private val main = Handler(Looper.getMainLooper())
    /** The Client Characteristic Configuration descriptor: notifications on or off. */
    private val CCCD: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
    private const val BASE = "-0000-1000-8000-00805F9B34FB"

    private var scanner: ScanCallback? = null
    private val links = HashMap<String, Link>()

    /** A connection: its GATT, the call waiting to connect, and the queue. */
    private class Link(val id: String) {
        var gatt: BluetoothGatt? = null
        var connecting: ((Any?) -> Unit)? = null
        var ready = false
        val queue = ArrayDeque<Op>()
        var doing: Op? = null
    }

    /** One GATT operation: what starts it, and the reply waiting. */
    private class Op(val kind: String, val service: UUID, val ch: UUID, val bytes: ByteArray?, val reply: (Any?) -> Unit)

    fun register() {
        TwilaBridge.register("bluetooth", "scan") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(error("unsupported"))
            val services = args.optJSONArray("services") ?: JSONArray()
            ready(a, "scan") { problem ->
                if (problem != null) reply(error(problem)) else scan(a, List(services.length()) { services.optString(it) }, reply)
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("bluetooth", "stopScan") { _, _ ->
            TwilaBridge.activity?.let { stopScan(it) }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("bluetooth", "connect") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(error("unsupported"))
            val id = args.optString("device")
            val timeout = args.optDouble("timeout", 10.0)
            ready(a, "connect") { problem ->
                if (problem != null) reply(error(problem)) else connect(a, id, timeout, reply)
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("bluetooth", "disconnect") { args, _ ->
            drop(args.optString("device"))
            TwilaBridge.Answer.Now(null)
        }
        for (kind in listOf("read", "write", "subscribe")) {
            TwilaBridge.register("bluetooth", kind) { args, reply ->
                val link = links[args.optString("device")]
                if (link == null || !link.ready) return@register TwilaBridge.Answer.Now(error("disconnected"))
                val service = uuid(args.optString("service")) ?: return@register TwilaBridge.Answer.Now(error("notFound"))
                val ch = uuid(args.optString("characteristic")) ?: return@register TwilaBridge.Answer.Now(error("notFound"))
                val bytes = args.optJSONArray("bytes")?.let { b -> ByteArray(b.length()) { b.optInt(it).toByte() } }
                enqueue(link, Op(kind, service, ch, bytes, reply))
                TwilaBridge.Answer.Later
            }
        }
    }

    private fun error(case: String): Any = JSONObject().put("error", case)

    private fun adapter(c: Context): BluetoothAdapter? =
        c.getSystemService(BluetoothManager::class.java)?.adapter

    /**
     * Bluetooth can be used now: then with null, else with the
     * `BluetoothError` case. Asks for `.bluetooth` the first time.
     */
    private fun ready(a: Activity, what: String, then: (String?) -> Unit) {
        val adapter = adapter(a)
        if (adapter == null || !a.packageManager.hasSystemFeature("android.hardware.bluetooth_le")) return then("unsupported")
        DeviceServices.ask(a, "bluetooth") { ok ->
            when {
                !ok -> then("denied")
                !adapter.isEnabled -> then("off")
                else -> then(null)
            }
            if (!ok) Log.w("Twila", "Bluetooth.$what: Bluetooth isn't allowed")
        }
    }

    /** "180D" as the full UUID Android wants; null if it isn't one. */
    fun uuid(text: String): UUID? = try {
        UUID.fromString(if (text.length == 4) "0000$text$BASE" else text)
    } catch (_: IllegalArgumentException) {
        null
    }

    /** A UUID in Twila's form: short for the Bluetooth SIG's own. */
    fun short(u: UUID): String {
        val s = u.toString().uppercase()
        return if (s.startsWith("0000") && s.endsWith(BASE)) s.substring(4, 8) else s
    }

    private fun scan(a: Activity, services: List<String>, reply: (Any?) -> Unit) {
        val le = adapter(a)?.bluetoothLeScanner ?: return reply(error("off"))
        stopScan(a)
        val filters = services.mapNotNull { uuid(it) }.map { ScanFilter.Builder().setServiceUuid(ParcelUuid(it)).build() }
        val settings = ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build()
        var answered = false
        val callback = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, result: ScanResult) {
                val json = found(result).toString()
                main.post { TwilaBridge.send { TwilaNative.deviceEvent("bluetooth.found", json) } }
            }

            override fun onBatchScanResults(results: MutableList<ScanResult>) {
                results.forEach { onScanResult(0, it) }
            }

            override fun onScanFailed(errorCode: Int) {
                Log.w("Twila", "Bluetooth.scan failed: $errorCode")
                main.post {
                    scanner = null
                    if (!answered) {
                        answered = true
                        reply(error("failed"))
                    }
                }
            }
        }
        try {
            le.startScan(filters, settings, callback)
            scanner = callback
            // startScan says nothing when it starts: a failure comes at once.
            main.postDelayed({
                if (!answered) {
                    answered = true
                    reply(null)
                }
            }, 100)
        } catch (e: SecurityException) {
            reply(error("denied"))
        }
    }

    private fun found(r: ScanResult): JSONObject {
        val name = r.scanRecord?.deviceName ?: try { r.device.name } catch (_: SecurityException) { null }
        val services = JSONArray()
        r.scanRecord?.serviceUuids?.forEach { services.put(short(it.uuid)) }
        return JSONObject()
            .put("id", r.device.address)
            .put("name", name ?: JSONObject.NULL)
            .put("rssi", r.rssi)
            .put("services", services)
    }

    private fun stopScan(a: Activity) {
        val callback = scanner ?: return
        scanner = null
        try {
            adapter(a)?.bluetoothLeScanner?.stopScan(callback)
        } catch (_: Exception) {
        }
    }

    private fun connect(a: Activity, id: String, timeout: Double, reply: (Any?) -> Unit) {
        links[id]?.let { if (it.ready) return reply(null) }
        val device: BluetoothDevice = try {
            adapter(a)?.getRemoteDevice(id) ?: return reply(error("unsupported"))
        } catch (_: IllegalArgumentException) {
            return reply(error("notFound"))
        }
        drop(id)
        val link = Link(id)
        link.connecting = reply
        links[id] = link
        val gatt = try {
            device.connectGatt(a.applicationContext, false, callback(link), BluetoothDevice.TRANSPORT_LE)
        } catch (e: SecurityException) {
            links.remove(id)
            return reply(error("denied"))
        }
        link.gatt = gatt
        // A device that's off or away never answers: say so in time.
        main.postDelayed({
            if (link.connecting != null && links[id] === link) {
                link.connecting?.invoke(error("notFound"))
                link.connecting = null
                drop(id)
            }
        }, (maxOf(1.0, timeout) * 1000).toLong())
    }

    /** Close the connection to [id], failing what waits on it. */
    private fun drop(id: String) {
        val link = links.remove(id) ?: return
        link.connecting?.invoke(error("disconnected"))
        link.connecting = null
        link.doing?.let { it.reply(error("disconnected")) }
        link.queue.forEach { it.reply(error("disconnected")) }
        link.queue.clear()
        link.doing = null
        try {
            link.gatt?.disconnect()
            link.gatt?.close()
        } catch (_: SecurityException) {
        }
    }

    private fun enqueue(link: Link, op: Op) {
        link.queue.addLast(op)
        if (link.doing == null) next(link)
    }

    /** Start the next operation on [link], if none is going. */
    private fun next(link: Link) {
        val gatt = link.gatt ?: return
        while (link.doing == null) {
            val op = link.queue.removeFirstOrNull() ?: return
            val ch = gatt.getService(op.service)?.getCharacteristic(op.ch)
            if (ch == null) {
                op.reply(error("notFound"))
                continue
            }
            link.doing = op
            val started = try {
                start(gatt, ch, op)
            } catch (_: SecurityException) {
                false
            }
            if (!started) {
                link.doing = null
                op.reply(error("failed"))
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun start(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, op: Op): Boolean = when (op.kind) {
        "read" -> gatt.readCharacteristic(ch)
        "write" -> {
            val bytes = op.bytes ?: ByteArray(0)
            // With a response when the characteristic gives one.
            val type = if (ch.properties and BluetoothGattCharacteristic.PROPERTY_WRITE != 0) {
                BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
            } else {
                BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
            }
            if (Build.VERSION.SDK_INT >= 33) {
                gatt.writeCharacteristic(ch, bytes, type) == BluetoothStatusCodes.SUCCESS
            } else {
                ch.writeType = type
                ch.value = bytes
                gatt.writeCharacteristic(ch)
            }
        }
        else -> {
            val indicate = ch.properties and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0 &&
                ch.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY == 0
            val value = if (indicate) BluetoothGattDescriptor.ENABLE_INDICATION_VALUE else BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            val d = ch.getDescriptor(CCCD)
            when {
                !gatt.setCharacteristicNotification(ch, true) -> false
                // No descriptor to write: notifications come as they are.
                d == null -> {
                    main.post { done(gatt, null) }
                    true
                }
                Build.VERSION.SDK_INT >= 33 -> gatt.writeDescriptor(d, value) == BluetoothStatusCodes.SUCCESS
                else -> {
                    d.value = value
                    gatt.writeDescriptor(d)
                }
            }
        }
    }

    /** The operation going on [gatt] ended: with [result], or failed. */
    private fun done(gatt: BluetoothGatt, result: Any?) {
        val link = links.values.firstOrNull { it.gatt === gatt } ?: return
        val op = link.doing ?: return
        link.doing = null
        op.reply(result)
        next(link)
    }

    private fun bytes(b: ByteArray): JSONArray = JSONArray().also { a -> b.forEach { a.put(it.toInt() and 0xff) } }

    private fun reading(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, value: ByteArray) {
        val json = JSONObject()
            .put("device", gatt.device.address)
            .put("service", short(ch.service.uuid))
            .put("characteristic", short(ch.uuid))
            .put("bytes", bytes(value))
            .toString()
        main.post { TwilaBridge.send { TwilaNative.deviceEvent("bluetooth.reading", json) } }
    }

    private fun callback(link: Link) = object : BluetoothGattCallback() {
        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
            main.post {
                if (links[link.id] !== link) return@post
                if (newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
                    try {
                        if (!gatt.discoverServices()) {
                            link.connecting?.invoke(error("failed"))
                            link.connecting = null
                            drop(link.id)
                        }
                    } catch (_: SecurityException) {
                        link.connecting?.invoke(error("denied"))
                        link.connecting = null
                        drop(link.id)
                    }
                } else if (newState == BluetoothProfile.STATE_DISCONNECTED) {
                    val waiting = link.connecting
                    link.connecting = null
                    waiting?.invoke(error(if (status == BluetoothGatt.GATT_SUCCESS) "disconnected" else "notFound"))
                    drop(link.id)
                }
            }
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            main.post {
                val waiting = link.connecting ?: return@post
                link.connecting = null
                if (status == BluetoothGatt.GATT_SUCCESS) {
                    link.ready = true
                    waiting(null)
                } else {
                    waiting(error("failed"))
                    drop(link.id)
                }
            }
        }

        // Android 13 and later give the value with the call.
        override fun onCharacteristicRead(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, value: ByteArray, status: Int) {
            val copy = value.copyOf()
            main.post { done(gatt, if (status == BluetoothGatt.GATT_SUCCESS) bytes(copy) else error("failed")) }
        }

        @Deprecated("Before Android 13")
        @Suppress("DEPRECATION")
        override fun onCharacteristicRead(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, status: Int) {
            val copy = ch.value?.copyOf() ?: ByteArray(0)
            main.post { done(gatt, if (status == BluetoothGatt.GATT_SUCCESS) bytes(copy) else error("failed")) }
        }

        override fun onCharacteristicWrite(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, status: Int) {
            main.post { done(gatt, if (status == BluetoothGatt.GATT_SUCCESS) null else error("failed")) }
        }

        override fun onDescriptorWrite(gatt: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
            main.post { done(gatt, if (status == BluetoothGatt.GATT_SUCCESS) null else error("failed")) }
        }

        override fun onCharacteristicChanged(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic, value: ByteArray) {
            reading(gatt, ch, value.copyOf())
        }

        @Deprecated("Before Android 13")
        @Suppress("DEPRECATION")
        override fun onCharacteristicChanged(gatt: BluetoothGatt, ch: BluetoothGattCharacteristic) {
            reading(gatt, ch, ch.value?.copyOf() ?: ByteArray(0))
        }
    }
}
