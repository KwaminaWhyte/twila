package dev.twila

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import com.google.android.play.core.review.ReviewManagerFactory

/**
 * `permissions`, `clipboard`, `link`, `phone` and `store` (core.twl,
 * ADR-025): what the app asks the phone to allow, and what it hands to other
 * apps.
 *
 * Android doesn't say whether a permission was asked for before: the first
 * answer is kept, so a permission not granted is `notAsked` until then and
 * `denied` after. A permission the manifest doesn't name (twila.toml's
 * `[permissions]` adds them) is denied, and the log says what to add.
 */
internal object DeviceServices {
    private const val ASK = 0x4B10
    private const val PREFS = "twila-permissions"
    private var asking: Pair<String, (Any?) -> Unit>? = null

    fun register() {
        TwilaBridge.register("permissions", "status") { args, _ ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now("denied")
            TwilaBridge.Answer.Now(status(a, args.optString("kind")))
        }
        TwilaBridge.register("permissions", "ask") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            ask(a, args.optString("kind")) { reply(it) }
            TwilaBridge.Answer.Later
        }
        // `Location.current()` and `on location` (ADR-032): asked for
        // first, like `Permissions.ask(.location)`.
        TwilaBridge.register("location", "current") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            val precise = args.optBoolean("precise", true)
            val timeout = args.optDouble("timeout", 15.0)
            ask(a, "location") { ok ->
                if (ok) Locating.current(a, precise, timeout) { reply(it) } else reply(null)
            }
            TwilaBridge.Answer.Later
        }
        // What's at a place, in the person's language: no permission, as the
        // app gives the place (ADR-058).
        TwilaBridge.register("location", "name") { args, reply ->
            val c = TwilaBridge.activity?.applicationContext
            val of = args.optJSONObject("of")
            if (c == null || of == null || !android.location.Geocoder.isPresent()) return@register TwilaBridge.Answer.Now(null)
            Pictures.away(reply) {
                @Suppress("DEPRECATION")
                val a = android.location.Geocoder(c, java.util.Locale.getDefault())
                    .getFromLocation(of.optDouble("latitude"), of.optDouble("longitude"), 1)?.firstOrNull()
                a?.let {
                    buildMap<String, Any> {
                        put("country", it.countryName ?: "")
                        put("countryCode", it.countryCode ?: "")
                        (it.locality ?: it.subAdminArea)?.let { x -> put("city", x) }
                        it.subLocality?.let { x -> put("area", x) }
                        // A building or shop by name; a bare house number or
                        // plus code says nothing, so the street then.
                        val feature = it.featureName?.takeIf { x -> x.any(Char::isLetter) && '+' !in x }
                        (feature ?: it.thoroughfare)?.let { x -> put("name", x) }
                        it.adminArea?.let { x -> put("region", x) }
                    }
                }
            }
            TwilaBridge.Answer.Later
        }
        // Updates never ask by themselves: they start once it's allowed.
        TwilaBridge.register("location", "watch") { args, _ ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            Locating.watch(a, args.optBoolean("on"))
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("permissions", "openSettings") { _, _ ->
            TwilaBridge.activity?.let { a ->
                start(a, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", a.packageName, null)))
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("clipboard", "copy") { args, _ ->
            TwilaBridge.activity?.let { a ->
                a.getSystemService(ClipboardManager::class.java)
                    ?.setPrimaryClip(ClipData.newPlainText("", args.optString("text")))
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("clipboard", "text") { _, _ ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            val clip = a.getSystemService(ClipboardManager::class.java)?.primaryClip
            val text = if (clip != null && clip.itemCount > 0) clip.getItemAt(0).coerceToText(a)?.toString() else null
            TwilaBridge.Answer.Now(text)
        }
        TwilaBridge.register("link", "open") { args, _ ->
            TwilaBridge.activity?.let { a ->
                val url = args.optString("url")
                if (url.isNotEmpty()) start(a, Intent(Intent.ACTION_VIEW, Uri.parse(url)))
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("phone", "hideKeyboard") { _, _ ->
            TwilaBridge.activity?.let { a ->
                // Not now: losing focus can tell the program, which is
                // still running.
                a.window.decorView.post {
                    val on = a.currentFocus ?: a.window.decorView
                    a.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                        ?.hideSoftInputFromWindow(on.windowToken, 0)
                    a.currentFocus?.clearFocus()
                }
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("phone", "call") { args, _ ->
            // The dialler with the number in: the person taps to call, so
            // the app needs no CALL_PHONE permission.
            TwilaBridge.activity?.let { a ->
                start(a, Intent(Intent.ACTION_DIAL, Uri.parse("tel:" + dial(args.optString("number")))))
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("phone", "text") { args, _ ->
            TwilaBridge.activity?.let { a ->
                val send = Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:" + dial(args.optString("to"))))
                val body = args.optString("body")
                if (body.isNotEmpty()) send.putExtra("sms_body", body)
                start(a, send)
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("store", "askForReview") { _, _ ->
            TwilaBridge.activity?.let { a ->
                // Google Play decides whether it shows; nothing to do when
                // it won't, or the phone has no Play Store, or the build left
                // Play's library out (the app never asks: `twila build`).
                try {
                    val manager = ReviewManagerFactory.create(a)
                    manager.requestReviewFlow().addOnCompleteListener { t ->
                        if (t.isSuccessful) manager.launchReviewFlow(a, t.result)
                    }
                } catch (e: Exception) {
                    Log.w("Twila", "no review prompt: ${e.message}")
                } catch (_: NoClassDefFoundError) {
                    Log.w("Twila", "no review prompt: this build has no Play review library")
                }
            }
            TwilaBridge.Answer.Now(null)
        }
    }

    /**
     * Ask the person for [kind] (`Permissions.ask`), then [then] with the
     * answer: at once when it's known, after the phone's prompt when not.
     */
    fun ask(a: Activity, kind: String, then: (Boolean) -> Unit) {
        when (status(a, kind)) {
            "granted" -> return then(true)
            "restricted" -> return then(false)
        }
        // "Always" comes after "while using", in a prompt of its own
        // (Android 11 and later show Settings for it), ADR-037.
        if (kind == "locationAlways" && status(a, "location") != "granted") {
            return ask(a, "location") { ok ->
                if (ok) TwilaBridge.post { ask(a, kind, then) } else then(false)
            }
        }
        val names = names(kind).filter { declared(a, it) }
        if (names.isEmpty()) {
            Log.w("Twila", "the app asked for $kind: add `$kind = \"...\"` to [permissions] in twila.toml")
            return then(false)
        }
        // One prompt at a time: an earlier one still out gets a no.
        asking?.second?.invoke(false)
        asking = kind to { v -> then(v == true) }
        a.requestPermissions(names.toTypedArray(), ASK)
    }

    /** The activity's answer to [ASK]. */
    fun permission(request: Int, results: IntArray) {
        if (request != ASK) return
        val (kind, reply) = asking ?: return
        asking = null
        TwilaBridge.activity?.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            ?.edit()?.putBoolean(kind, true)?.apply()
        if (kind == "location" || kind == "locationAlways") {
            TwilaBridge.activity?.let {
                Locating.retry(it)
                TwilaRegions.apply(it.applicationContext)
                TwilaVisits.apply(it.applicationContext)
                TwilaStops.apply(it.applicationContext)
            }
        }
        reply(results.any { it == PackageManager.PERMISSION_GRANTED })
    }

    /** `PermissionStatus`'s case for [kind]. */
    fun status(a: Activity, kind: String): String {
        if (kind == "notifications" && Build.VERSION.SDK_INT < 33) {
            val on = a.getSystemService(NotificationManager::class.java)?.areNotificationsEnabled() ?: true
            return if (on) "granted" else "denied"
        }
        val names = names(kind)
        if (names.isEmpty() || names.none { declared(a, it) }) return "denied"
        // Location: rough is enough; photos: some of them (Android 14).
        if (names.any { a.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }) return "granted"
        if (Build.VERSION.SDK_INT >= 34 && kind == "photos" &&
            a.checkSelfPermission(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) == PackageManager.PERMISSION_GRANTED
        ) return "granted"
        val asked = a.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(kind, false)
        return if (asked) "denied" else "notAsked"
    }

    /** The Android permissions behind each `Permission`. */
    private fun names(kind: String): List<String> = when (kind) {
        "camera" -> listOf(Manifest.permission.CAMERA)
        "microphone" -> listOf(Manifest.permission.RECORD_AUDIO)
        "contacts" -> listOf(Manifest.permission.READ_CONTACTS)
        "calendar" -> listOf(Manifest.permission.READ_CALENDAR)
        // "Nearby devices" from Android 12; scanning needed location before (ADR-056).
        "bluetooth" -> if (Build.VERSION.SDK_INT >= 31) {
            listOf(Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT)
        } else {
            listOf(Manifest.permission.ACCESS_FINE_LOCATION)
        }
        "location" -> listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
        // Before Android 10, location while in use is location always.
        "locationAlways" -> if (Build.VERSION.SDK_INT >= 29) {
            listOf(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
        } else {
            listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
        }
        "notifications" -> if (Build.VERSION.SDK_INT >= 33) listOf(Manifest.permission.POST_NOTIFICATIONS) else emptyList()
        "photos" -> if (Build.VERSION.SDK_INT >= 33) {
            listOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
        } else {
            listOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        else -> emptyList()
    }

    /** Whether the app's manifest names [permission]: Android says no to any it doesn't. */
    fun declared(a: Activity, permission: String): Boolean = try {
        @Suppress("DEPRECATION")
        val info = a.packageManager.getPackageInfo(a.packageName, PackageManager.GET_PERMISSIONS)
        info.requestedPermissions?.contains(permission) == true
    } catch (_: PackageManager.NameNotFoundException) {
        false
    }

    /** A number as dialled: its digits and a leading `+`. */
    fun dial(number: String): String =
        number.filterIndexed { i, c -> c in '0'..'9' || (i == 0 && c == '+') }

    private fun start(a: Activity, intent: Intent) {
        try {
            a.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            Log.w("Twila", "no app here opens ${intent.data}")
        }
    }
}

/**
 * The phone's location (ADR-032) from the platform's LocationManager, with
 * no Play services: `Location.current()`'s one fix, and the updates `on
 * location` hears while something showing has one.
 */
internal object Locating {
    private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private var following: android.location.LocationListener? = null
    /** Something showing has `on location`. */
    private var wanted = false

    private fun manager(a: Activity) = a.getSystemService(android.location.LocationManager::class.java)

    /** The best provider on: the fused one (Android 12+), GPS, then the network's. */
    private fun provider(m: android.location.LocationManager, precise: Boolean): String? {
        val on = m.getProviders(true)
        if (Build.VERSION.SDK_INT >= 31 && android.location.LocationManager.FUSED_PROVIDER in on) {
            return android.location.LocationManager.FUSED_PROVIDER
        }
        val order = if (precise) {
            listOf(android.location.LocationManager.GPS_PROVIDER, android.location.LocationManager.NETWORK_PROVIDER)
        } else {
            listOf(android.location.LocationManager.NETWORK_PROVIDER, android.location.LocationManager.GPS_PROVIDER)
        }
        return order.firstOrNull { it in on } ?: on.firstOrNull()
    }

    fun json(l: android.location.Location): Any = org.json.JSONObject()
        .put("latitude", l.latitude)
        .put("longitude", l.longitude)
        .put("accuracy", if (l.hasAccuracy()) l.accuracy.toDouble() else 0.0)

    @Suppress("MissingPermission")
    fun current(a: Activity, precise: Boolean, timeout: Double, reply: (Any?) -> Unit) {
        val m = manager(a) ?: return reply(null)
        try {
            // A recent fix the phone already has.
            val recent = m.getProviders(true).mapNotNull { m.getLastKnownLocation(it) }
                .filter { System.currentTimeMillis() - it.time < 10_000 && (!precise || it.accuracy <= 100f) }
                .minByOrNull { it.accuracy }
            if (recent != null) return reply(json(recent))
            val p = provider(m, precise) ?: return reply(null)
            var answered = false
            lateinit var once: android.location.LocationListener
            val done = { l: android.location.Location? ->
                if (!answered) {
                    answered = true
                    m.removeUpdates(once)
                    reply(l?.let { json(it) })
                }
            }
            once = android.location.LocationListener { done(it) }
            m.requestLocationUpdates(p, 0L, 0f, once, android.os.Looper.getMainLooper())
            main.postDelayed({ done(null) }, (maxOf(1.0, timeout) * 1000).toLong())
        } catch (e: SecurityException) {
            reply(null)
        }
    }

    /** The app is behind: a fix keeps time passing a moment. */
    private var behind = false

    /** The app went behind: stop following until it's back ([retry]), or
     *  with `[background] location` go on in a foreground service. */
    fun pause(a: Activity) {
        behind = true
        if (following != null && TwilaLocationService.wanted(a)) {
            TwilaLocationService.start(a)
            return
        }
        following?.let { manager(a)?.removeUpdates(it) }
        following = null
    }

    /** Back on the screen, or location may have been allowed (the
     *  prompt, Settings): follow if wanted. */
    fun retry(a: Activity) {
        behind = false
        TwilaLocationService.stop(a)
        if (wanted && following == null) watch(a, true)
    }

    @Suppress("MissingPermission")
    fun watch(a: Activity, on: Boolean) {
        val m = manager(a) ?: return
        wanted = on
        following?.let { m.removeUpdates(it) }
        following = null
        if (!on) TwilaLocationService.stop(a)
        // Updates start once location is allowed, never asking.
        if (!on || DeviceServices.status(a, "location") != "granted") return
        val p = provider(m, true) ?: return
        val l = android.location.LocationListener { fix ->
            val json = json(fix).toString()
            TwilaBridge.post {
                TwilaBridge.send { TwilaNative.deviceEvent("location", json) }
                // Behind, time passes a moment for what `on location` does.
                if (behind) TwilaAwake.keepAwake(5000)
            }
        }
        try {
            // Every 2 s at most, when the phone has moved 10 m.
            m.requestLocationUpdates(p, 2000L, 10f, l, android.os.Looper.getMainLooper())
            following = l
        } catch (_: SecurityException) {
        }
    }
}
