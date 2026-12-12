package dev.twila

import android.app.Activity
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.SoundPool
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.HapticFeedbackConstants
import android.view.View
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.io.File
import java.nio.ByteBuffer
import java.util.UUID

/**
 * Native code (ADR-017): an app's `extern module` functions and `extern
 * component` views, and the built-in modules only a phone can do. Values
 * cross as JSON: arguments arrive as a [JSONObject] keyed by parameter name;
 * replies are anything [JSONObject.wrap] takes (null for `none`).
 *
 * `twila build` generates typed interfaces for an app's own declarations and
 * registers the app's implementations (`WalletNative`, `StarsNative`) here;
 * the built-in modules register themselves.
 */
object TwilaBridge {
    /** What a function did with a call. */
    sealed class Answer {
        /** The reply now. */
        class Now(val value: Any?) : Answer()
        /** It will call the reply it was given, once, later. */
        object Later : Answer()
    }

    fun interface Function {
        fun call(args: JSONObject, reply: (Any?) -> Unit): Answer
    }

    /** Makes a native view; [TwilaProps] has its arguments and sends its events. */
    fun interface Component {
        fun make(context: Context, props: TwilaProps): View
    }

    private val functions = HashMap<String, Function>()
    private val components = HashMap<String, Component>()
    private val main = Handler(Looper.getMainLooper())

    /** The showing activity: presents the share sheet and the camera. */
    internal var activity: TwilaActivity? = null

    /** The app's, with a screen or without one: the phone may have woken it
     *  for a stop, a region or a refresh with nothing showing. */
    internal val context: Context? get() = activity?.applicationContext ?: TwilaAwake.context
    /** Applies a runtime call's ops (the activity's). */
    internal var send: (() -> ByteBuffer?) -> Unit = {}
    internal var assetsDir: String? = null

    fun register(module: String, name: String, f: Function) {
        functions["$module.$name"] = f
    }

    fun register(component: String, make: Component) {
        components[component] = make
    }

    init {
        BuiltIns.register()
    }

    /** From Rust, mid-call: "=" and the reply, "~" for later, null for no such function. */
    @JvmStatic
    fun call(id: Long, module: String, name: String, args: String): String? {
        val f = functions["$module.$name"] ?: return null
        val parsed = try { JSONObject(args) } catch (_: Exception) { JSONObject() }
        var answered = false
        val reply: (Any?) -> Unit = { value ->
            // The runtime is inside this call now: the answer goes in after it.
            main.post {
                if (!answered) {
                    answered = true
                    val json = json(value)
                    send { TwilaNative.nativeReply(id, json) }
                }
            }
        }
        return when (val a = f.call(parsed, reply)) {
            is Answer.Now -> { answered = true; "=" + json(a.value) }
            Answer.Later -> "~"
        }
    }

    internal fun make(kind: String, node: Int, context: Context): Pair<View, TwilaProps>? {
        val make = components[kind.removePrefix("+")] ?: return null
        val props = TwilaProps(node)
        return make.make(context, props) to props
    }

    internal fun json(v: Any?): String = when (v) {
        null, JSONObject.NULL -> "null"
        is String -> JSONObject.quote(v)
        else -> JSONObject.wrap(v)?.toString() ?: "null"
    }

    internal fun post(f: () -> Unit) { main.post(f) }
}

/** A native view's arguments, kept up to date, and its events. */
class TwilaProps internal constructor(private val node: Int) {
    val values = HashMap<String, Any>()
    private val watchers = ArrayList<() -> Unit>()

    internal fun set(name: String, value: Any?) {
        if (value == null) values.remove(name) else values[name] = value
        watchers.forEach { it() }
    }

    /** Run [f] now and whenever an argument changes (Compose: copy into state). */
    fun watch(f: () -> Unit) { watchers.add(f); f() }

    fun string(name: String): String = values[name] as? String ?: ""
    fun double(name: String): Double = values[name] as? Double ?: 0.0
    fun int(name: String): Int = (values[name] as? Double ?: 0.0).toInt()
    fun bool(name: String): Boolean = values[name] as? Boolean ?: false
    /** A record, list or enum case, as parsed JSON. */
    fun json(name: String): Any? = (values[name] as? String)?.let {
        try { JSONTokener(it).nextValue() } catch (_: Exception) { null }
    } ?: values[name]

    /** A list argument as Kotlin values: numbers as Double, null for `none`. */
    fun list(name: String): List<Any?> {
        val a = json(name) as? JSONArray ?: return emptyList()
        return List(a.length()) { i ->
            when (val v = a.opt(i)) {
                JSONObject.NULL -> null
                is Number -> v.toDouble()
                else -> v
            }
        }
    }

    /** Run the view's `fn(...)` parameter [event] with [args]. */
    fun send(event: String, vararg args: Any?) {
        val json = JSONArray(args.map { it ?: JSONObject.NULL }).toString()
        TwilaBridge.post { TwilaBridge.send { TwilaNative.nativeEvent(node, event, json) } }
    }
}

// ------------------------------------------------------------ built-ins

/**
 * `sound`, `haptics`, `share`, `camera`, `notifications` and `biometrics`
 * (core.twl), and the Keystore for `secure stored state`.
 */
internal object BuiltIns {
    const val CAMERA = 0x4B01
    const val NOTIFY = 0x4B02
    private var pool: SoundPool? = null
    private val loaded = HashMap<String, Int>()
    private val waiting = HashMap<Int, Float>()
    private var camera: Pair<File, (Any?) -> Unit>? = null
    private var asked: ((Any?) -> Unit)? = null

    fun register() {
        DeviceServices.register()
        Purchases.register()
        Pickers.register()
        Pictures.register()
        TwilaCamera.register()
        Media.register()
        TwilaWake.register()
        TwilaRegions.register()
        TwilaVisits.register()
        TwilaStops.register()
        TwilaLook.register()
        ESims.register()
        TwilaWidgets.register()
        TwilaAuth.register()
        TwilaPay.register()
        TwilaBluetooth.register()
        TwilaBridge.register("sound", "play") { args, _ ->
            play(args.optString("file"), args.optDouble("volume", 1.0).toFloat())
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("haptics", "impact") { args, _ ->
            feel(if (args.optString("style") == "heavy") HapticFeedbackConstants.LONG_PRESS else HapticFeedbackConstants.VIRTUAL_KEY)
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("haptics", "notify") { args, _ ->
            val ok = args.optString("kind") == "success"
            feel(if (Build.VERSION.SDK_INT >= 30) (if (ok) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.REJECT) else HapticFeedbackConstants.LONG_PRESS)
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("haptics", "selection") { _, _ ->
            feel(HapticFeedbackConstants.CLOCK_TICK)
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("share", "text") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            val text = listOfNotNull(args.optString("text"), args.optString("url").takeIf { !args.isNull("url") && it.isNotEmpty() })
                .joinToString("\n")
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
            a.startActivity(Intent.createChooser(send, null))
            // Android doesn't say whether it was shared: the sheet showed.
            reply(true)
            TwilaBridge.Answer.Later
        }
        // `Share.file(path)`: a copy goes in the app's cache, where the
        // share sheet's apps may read it (FileProvider, twila_files.xml).
        TwilaBridge.register("share", "file") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            val from = File(args.optString("path"))
            if (!from.isFile) return@register TwilaBridge.Answer.Now(false)
            val file = try {
                from.copyTo(File(sharedDir(a), from.name), overwrite = true)
            } catch (e: Exception) {
                return@register TwilaBridge.Answer.Now(false)
            }
            val type = android.webkit.MimeTypeMap.getSingleton()
                .getMimeTypeFromExtension(file.extension.lowercase()) ?: "application/octet-stream"
            shareFile(a, file, type, args.optString("text"))
            reply(true)
            TwilaBridge.Answer.Later
        }
        // `Share.image { ... }` (ADR-044): the runtime laid the view out off
        // the screen as node `node`; once this batch of ops is in, it's
        // drawn into a PNG and shared.
        TwilaBridge.register("share", "view") { args, reply ->
            val node = args.optInt("node")
            val text = args.optString("text")
            Pictures.whenDrawn(node) { v ->
                val a = TwilaBridge.activity
                if (a == null || v == null || v.width <= 0 || v.height <= 0) return@whenDrawn reply(false)
                try {
                    val bitmap = android.graphics.Bitmap.createBitmap(v.width, v.height, android.graphics.Bitmap.Config.ARGB_8888)
                    val canvas = android.graphics.Canvas(bitmap)
                    // The screen's colour behind it, as the person saw it.
                    canvas.drawColor(ViewRenderer.BG)
                    v.draw(canvas)
                    val file = File(sharedDir(a), "twila-share.png")
                    file.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
                    bitmap.recycle()
                    shareFile(a, file, "image/png", text)
                    reply(true)
                } catch (e: Exception) {
                    android.util.Log.w("Twila", "Share.image: couldn't draw it: ${e.message}")
                    reply(false)
                }
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("camera", "takePhoto") { _, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            Media.withCamera(a, listOf("camera"), { reply(null) }) { takePhoto(a, reply) }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("notifications", "ask") { _, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            if (Build.VERSION.SDK_INT < 33 ||
                a.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED
            ) return@register TwilaBridge.Answer.Now(true)
            asked = reply
            a.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), NOTIFY)
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("notifications", "schedule") { args, _ ->
            val a = TwilaBridge.context ?: return@register TwilaBridge.Answer.Now("")
            val id = UUID.randomUUID().toString()
            val at = System.currentTimeMillis() + (maxOf(1.0, args.optDouble("after", 1.0)) * 1000).toLong()
            // `every:` is "hour", "day" or "week": each time it shows, it sets the next.
            val every = if (args.isNull("every")) "" else args.optString("every")
            val link = if (args.isNull("link")) "" else args.optString("link")
            TwilaAlarm.set(a, id, args.optString("title"), args.optString("body"), at, every, link)
            TwilaBridge.Answer.Now(id)
        }
        TwilaBridge.register("notifications", "cancel") { args, _ ->
            TwilaBridge.context?.let { TwilaAlarm.cancel(it, args.optString("id")) }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("notifications", "cancelAll") { _, _ ->
            TwilaBridge.context?.let { a -> TwilaAlarm.pending(a).forEach { TwilaAlarm.cancel(a, it) } }
            TwilaBridge.Answer.Now(null)
        }
        // `secure stored state`: the runtime asks for and saves values as it
        // needs them, so both answer now.
        TwilaBridge.register("secure", "get") { args, _ ->
            val a = TwilaBridge.context ?: return@register TwilaBridge.Answer.Now(null)
            TwilaBridge.Answer.Now(SecureStore.get(a, args.optString("key")))
        }
        TwilaBridge.register("secure", "set") { args, _ ->
            val a = TwilaBridge.context ?: return@register TwilaBridge.Answer.Now("the app isn't running")
            val key = args.optString("key")
            val error = if (args.isNull("value")) SecureStore.remove(a, key) else SecureStore.set(a, key, args.optString("value"))
            TwilaBridge.Answer.Now(error ?: true)
        }
        TwilaBridge.register("biometrics", "kind") { _, _ ->
            TwilaBridge.Answer.Now(TwilaBridge.activity?.let { Biometrics.kind(it) })
        }
        TwilaBridge.register("biometrics", "check") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            if (Biometrics.kind(a) == null) return@register TwilaBridge.Answer.Now(false)
            Biometrics.check(a, args.optString("reason"), reply)
            TwilaBridge.Answer.Later
        }
    }

    /** Where shared files are copied, emptied of the last share's. */
    private fun sharedDir(a: Activity): File = File(a.cacheDir, "shared").apply { mkdirs() }

    /** The share sheet with [file] and, if there is some, [text]. */
    private fun shareFile(a: Activity, file: File, type: String, text: String) {
        val uri = androidx.core.content.FileProvider.getUriForFile(a, a.packageName + ".twila.files", file)
        val send = Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (text.isNotEmpty()) send.putExtra(Intent.EXTRA_TEXT, text)
        val chooser = Intent.createChooser(send, null)
        chooser.clipData = android.content.ClipData.newRawUri(null, uri)
        chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        a.startActivity(chooser)
    }

    /** The camera app, writing the photo into the app's folder. */
    private fun takePhoto(a: Activity, reply: (Any?) -> Unit) {
        val dir = File(a.filesDir, "photos").apply { mkdirs() }
        val file = File(dir, UUID.randomUUID().toString() + ".jpg")
        val uri = androidx.core.content.FileProvider.getUriForFile(a, a.packageName + ".twila.files", file)
        val take = Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE)
            .putExtra(android.provider.MediaStore.EXTRA_OUTPUT, uri)
            .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        try {
            camera = file to reply
            @Suppress("DEPRECATION")
            a.startActivityForResult(take, CAMERA)
        } catch (_: android.content.ActivityNotFoundException) {
            camera = null
            reply(null)
        }
    }

    /** The activity's result for a request made here. */
    fun result(request: Int, ok: Boolean) {
        if (request == CAMERA) {
            val (file, reply) = camera ?: return
            camera = null
            reply(if (ok && file.length() > 0) file.path else null.also { file.delete() })
        }
    }

    fun permission(request: Int, granted: Boolean) {
        if (request == NOTIFY) {
            asked?.invoke(granted)
            asked = null
        }
    }

    private fun feel(kind: Int) {
        TwilaBridge.activity?.window?.decorView?.performHapticFeedback(kind)
    }

    private fun play(file: String, volume: Float) {
        val dir = TwilaBridge.assetsDir ?: return
        val path = File(dir, file).path
        val p = pool ?: SoundPool.Builder()
            .setMaxStreams(8)
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME).build())
            .build()
            .also { sp ->
                pool = sp
                sp.setOnLoadCompleteListener { s, id, status ->
                    val v = waiting.remove(id)
                    if (status == 0 && v != null) s.play(id, v, v, 1, 0, 1f)
                }
            }
        val id = loaded[path]
        if (id != null) {
            if (p.play(id, volume, volume, 1, 0, 1f) == 0) waiting[id] = volume
        } else {
            // The first time: it plays once it's loaded.
            val nid = p.load(path, 1)
            loaded[path] = nid
            waiting[nid] = volume
        }
    }
}

/**
 * Shows a scheduled notification (`notifications.schedule`), and sets the
 * next one when it repeats. Android forgets alarms when the phone restarts,
 * so each is saved and set again when the phone starts.
 */
class TwilaAlarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            restore(context)
            return
        }
        val id = intent.getStringExtra("id") ?: return
        val nm = context.getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Reminders", NotificationManager.IMPORTANCE_DEFAULT))
        }
        val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
        // `link:` opens through the app's `on open(link)`, as a push's does.
        val link = intent.getStringExtra("link") ?: ""
        if (open != null && link.isNotEmpty()) {
            open.action = Intent.ACTION_VIEW
            open.data = android.net.Uri.parse(link)
            open.removeCategory(Intent.CATEGORY_LAUNCHER)
        }
        val tap = PendingIntent.getActivity(
            context, if (link.isEmpty()) 0 else id.hashCode(), open,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) android.app.Notification.Builder(context, CHANNEL) else android.app.Notification.Builder(context)
        val n = b.setContentTitle(intent.getStringExtra("title"))
            .setContentText(intent.getStringExtra("body"))
            .setSmallIcon(R.drawable.twila_notification)
            .setContentIntent(tap)
            .setAutoCancel(true)
            .build()
        nm.notify(id.hashCode(), n)
        val every = intent.getStringExtra("every") ?: ""
        if (every.isEmpty()) {
            forget(context, id)
            return
        }
        val at = intent.getLongExtra("at", System.currentTimeMillis())
        set(context, id, intent.getStringExtra("title") ?: "", intent.getStringExtra("body") ?: "", next(at, every), every, link)
    }

    companion object {
        private const val CHANNEL = "twila"
        private const val PREFS = "twila-alarms"
        private const val WINDOW = 10 * 60_000L

        /** Shows `title` at [at] (wall-clock ms), and again each [every] ("", "hour", "day", "week"). */
        fun set(c: Context, id: String, title: String, body: String, at: Long, every: String, link: String = "") {
            val i = Intent(c, TwilaAlarm::class.java).putExtra("id", id).putExtra("title", title).putExtra("body", body)
                .putExtra("at", at).putExtra("every", every).putExtra("link", link)
            val p = PendingIntent.getBroadcast(c, id.hashCode(), i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            // `set` lets Android wait up to three quarters of the delay (hours,
            // for tomorrow evening's), and a window can't be under 10 minutes;
            // exact alarms need a permission granted in Settings. So the
            // tighter of the two.
            val alarms = c.getSystemService(AlarmManager::class.java)
            if ((at - System.currentTimeMillis()) * 3 / 4 <= WINDOW) {
                alarms.set(AlarmManager.RTC_WAKEUP, at, p)
            } else {
                alarms.setWindow(AlarmManager.RTC_WAKEUP, at, WINDOW, p)
            }
            val saved = org.json.JSONObject().put("title", title).put("body", body).put("at", at).put("every", every).put("link", link)
            val prefs = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            prefs.edit().putStringSet("ids", pending(c) + id).putString("alarm.$id", saved.toString()).apply()
        }

        /** The first time after now, a calendar step at a time from [at], so a
         *  daily one keeps its clock time across daylight saving. */
        private fun next(at: Long, every: String): Long {
            val t = java.util.Calendar.getInstance().apply { timeInMillis = at }
            val step = when (every) {
                "hour" -> java.util.Calendar.HOUR_OF_DAY
                "week" -> java.util.Calendar.WEEK_OF_YEAR
                else -> java.util.Calendar.DAY_OF_YEAR
            }
            do t.add(step, 1) while (t.timeInMillis <= System.currentTimeMillis())
            return t.timeInMillis
        }

        /** After a restart: each saved alarm again. One missed while the phone
         *  was off shows now; a repeating one goes on from its next time. */
        private fun restore(c: Context) {
            val prefs = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val now = System.currentTimeMillis()
            for (id in pending(c)) {
                val saved = prefs.getString("alarm.$id", null)?.let { org.json.JSONObject(it) } ?: continue
                val every = saved.optString("every")
                var at = saved.optLong("at", now)
                if (at <= now) at = if (every.isEmpty()) now + 1000 else next(at, every)
                set(c, id, saved.optString("title"), saved.optString("body"), at, every, saved.optString("link"))
            }
        }

        private fun forget(c: Context, id: String) {
            val prefs = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            prefs.edit().putStringSet("ids", pending(c) - id).remove("alarm.$id").apply()
        }

        fun pending(c: Context): Set<String> =
            c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getStringSet("ids", emptySet())!!.toSet()

        fun cancel(c: Context, id: String) {
            val i = Intent(c, TwilaAlarm::class.java)
            val p = PendingIntent.getBroadcast(c, id.hashCode(), i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_NO_CREATE)
            if (p != null) c.getSystemService(AlarmManager::class.java).cancel(p)
            forget(c, id)
        }
    }
}

/**
 * `secure stored state` on Android: each value encrypted with an AES key
 * the Keystore holds (it never leaves the secure hardware where there is
 * some), and kept as Base64 in the app's private preferences. Uninstalling
 * the app removes both. No library: `EncryptedSharedPreferences` is
 * deprecated, and the platform has all it needs.
 */
internal object SecureStore {
    private const val ALIAS = "dev.twila.secure"
    private const val PREFS = "twila-secure"

    private fun key(): javax.crypto.SecretKey {
        val ks = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? javax.crypto.SecretKey)?.let { return it }
        val gen = javax.crypto.KeyGenerator.getInstance(android.security.keystore.KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            android.security.keystore.KeyGenParameterSpec.Builder(
                ALIAS,
                android.security.keystore.KeyProperties.PURPOSE_ENCRYPT or android.security.keystore.KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(android.security.keystore.KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(android.security.keystore.KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }

    private fun prefs(c: Context) = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun get(c: Context, name: String): String? {
        val stored = prefs(c).getString(name, null) ?: return null
        return try {
            val bytes = android.util.Base64.decode(stored, android.util.Base64.NO_WRAP)
            val cipher = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(javax.crypto.Cipher.DECRYPT_MODE, key(), javax.crypto.spec.GCMParameterSpec(128, bytes, 0, 12))
            String(cipher.doFinal(bytes, 12, bytes.size - 12), Charsets.UTF_8)
        } catch (_: Exception) {
            // The key is gone (a restore onto another phone): it can't be read.
            null
        }
    }

    /** Null when saved, else what went wrong. */
    fun set(c: Context, name: String, value: String): String? = try {
        val cipher = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(javax.crypto.Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        val ok = prefs(c).edit().putString(name, android.util.Base64.encodeToString(sealed, android.util.Base64.NO_WRAP)).commit()
        if (ok) null else "couldn't write the app's preferences"
    } catch (e: Exception) {
        e.message ?: e.toString()
    }

    fun remove(c: Context, name: String): String? =
        if (prefs(c).edit().remove(name).commit()) null else "couldn't write the app's preferences"
}

/**
 * `biometrics` on Android: the platform's `BiometricPrompt` (Android 9+),
 * so the activity needn't be a `FragmentActivity` and no library is added.
 * Older phones answer `none`.
 */
internal object Biometrics {
    /** "face", "fingerprint", or null when nothing is set up. */
    fun kind(a: Activity): String? {
        if (Build.VERSION.SDK_INT < 28) return null
        val pm = a.packageManager
        val ready = if (Build.VERSION.SDK_INT >= 30) {
            val m = a.getSystemService(android.hardware.biometrics.BiometricManager::class.java)
            m?.canAuthenticate(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK) ==
                android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS
        } else if (Build.VERSION.SDK_INT >= 29) {
            val m = a.getSystemService(android.hardware.biometrics.BiometricManager::class.java)
            @Suppress("DEPRECATION")
            m?.canAuthenticate() == android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS
        } else {
            // Android 9 can't say whether a finger is enrolled; the prompt
            // fails at once if not.
            pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT) &&
                a.getSystemService(android.app.KeyguardManager::class.java)?.isDeviceSecure == true
        }
        if (!ready) return null
        val face = Build.VERSION.SDK_INT >= 29 && pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FACE)
        val finger = pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT)
        return if (face && !finger) "face" else "fingerprint"
    }

    fun check(a: Activity, reason: String, reply: (Any?) -> Unit) {
        if (Build.VERSION.SDK_INT < 28) { reply(false); return }
        val label = a.applicationInfo.loadLabel(a.packageManager).toString()
        val prompt = android.hardware.biometrics.BiometricPrompt.Builder(a)
            .setTitle(label)
            .apply { if (reason.isNotEmpty()) setSubtitle(reason) }
            .setNegativeButton(a.getString(android.R.string.cancel), a.mainExecutor) { _, _ -> reply(false) }
            .build()
        prompt.authenticate(
            android.os.CancellationSignal(),
            a.mainExecutor,
            object : android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: android.hardware.biometrics.BiometricPrompt.AuthenticationResult) = reply(true)
                // Cancelled, locked out, or no finger enrolled. A single
                // finger that doesn't match leaves the prompt up to try again.
                override fun onAuthenticationError(code: Int, message: CharSequence) = reply(false)
            },
        )
    }
}
