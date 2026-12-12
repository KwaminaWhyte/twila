package dev.twila

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.location.LocationManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/**
 * Regions the phone watches (ADR-037), with the platform's proximity
 * alerts: no Play services, as with the rest of location (ADR-032).
 *
 * The runtime gives the whole list (`location.regions`) at launch and as
 * it changes; it's kept here so the alerts come back after a restart
 * ([TwilaRegionReceiver] hears the phone start). Only regions that changed
 * are added again, so a region the phone is in isn't "entered" at every
 * launch. A region watched with the phone in it counts as going in. The
 * phone watches only with `.locationAlways` allowed (background location
 * on Android 10 and later).
 */
internal object TwilaRegions {
    private const val PREFS = "twila-regions"
    const val ACTION = "dev.twila.REGION"

    fun register() {
        TwilaBridge.register("location", "regions") { args, _ ->
            val c = TwilaBridge.activity?.applicationContext ?: TwilaAwake.context
            if (c != null) set(c, args.optJSONArray("regions") ?: JSONArray())
            TwilaBridge.Answer.Now(null)
        }
    }

    private fun prefs(c: Context) = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun set(c: Context, list: JSONArray) {
        prefs(c).edit().putString("wanted", list.toString()).apply()
        apply(c)
    }

    /** "Always" allowed: proximity alerts come with the app behind or closed. */
    fun allowed(c: Context): Boolean {
        val fine = c.checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        if (!fine) return false
        return Build.VERSION.SDK_INT < 29 ||
            c.checkSelfPermission(android.Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED
    }

    /** The phone restarted: its alerts are gone, so add them all again. */
    fun rewatch(c: Context) {
        prefs(c).edit().remove("watched").apply()
        apply(c)
    }

    /** Watch what the app watches, and stop watching the rest. */
    @Suppress("MissingPermission")
    fun apply(c: Context) {
        val m = c.getSystemService(LocationManager::class.java) ?: return
        val p = prefs(c)
        val wanted = regions(p.getString("wanted", "[]"))
        val watched = regions(p.getString("watched", "[]"))
        val now = if (allowed(c)) wanted else emptyMap()
        for ((id, r) in watched) {
            if (now[id]?.toString() != r.toString()) m.removeProximityAlert(pending(c, id))
        }
        val kept = JSONArray()
        for ((id, r) in now) {
            try {
                if (watched[id]?.toString() != r.toString()) {
                    m.addProximityAlert(
                        r.getDouble("latitude"), r.getDouble("longitude"),
                        r.getDouble("radius").toFloat(), -1, pending(c, id),
                    )
                }
                kept.put(r)
            } catch (e: SecurityException) {
                Log.w("Twila", "region $id: Android won't watch it: ${e.message}")
            }
        }
        p.edit().putString("watched", kept.toString()).apply()
    }

    private fun regions(json: String?): Map<String, JSONObject> {
        val out = LinkedHashMap<String, JSONObject>()
        val a = try { JSONArray(json ?: "[]") } catch (_: Exception) { JSONArray() }
        for (i in 0 until a.length()) {
            val r = a.optJSONObject(i) ?: continue
            out[r.optString("id")] = r
        }
        return out
    }

    /** One per region: its id in the address keeps them apart. Mutable,
     *  as Android adds whether the phone went in. */
    private fun pending(c: Context, id: String): PendingIntent {
        val i = Intent(c, TwilaRegionReceiver::class.java)
            .setAction(ACTION)
            .setData(Uri.fromParts("twila-region", id, null))
            .putExtra("id", id)
        val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_UPDATE_CURRENT or mutable)
    }
}

/** A watched region crossed, a fix for `on visit` (ADR-044) or
 *  `on stop` (ADR-059), or the
 *  phone started (its alerts come back). */
class TwilaRegionReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        when (i.action) {
            Intent.ACTION_BOOT_COMPLETED -> {
                TwilaRegions.rewatch(c)
                TwilaVisits.apply(c)
                TwilaStops.apply(c)
            }
            TwilaVisits.ACTION -> TwilaVisits.arrived(c, i, goAsync())
            TwilaStops.ACTION -> TwilaStops.fix(c, i, goAsync())
            TwilaRegions.ACTION -> {
                val id = i.getStringExtra("id") ?: return
                val entered = i.getBooleanExtra(LocationManager.KEY_PROXIMITY_ENTERING, false)
                val json = JSONObject().put("id", id).put("entered", entered).toString()
                TwilaAwake.wake(c.applicationContext, "region", json, goAsync())
            }
        }
    }
}

/**
 * Time passing with the app behind, where the activity's frames don't
 * come: for a background refresh ([TwilaRefresh]), a woken handler (`on
 * region`, ADR-037) until the runtime says it's done, or a moment after a
 * location fix (`[background] location`). One ticker for all of them.
 * With the app not running, the built-in program starts with no screen.
 */
internal object TwilaAwake {
    private val main = Handler(Looper.getMainLooper())
    /** The app's context while it runs with no screen. */
    var context: Context? = null
    private var started = false
    private var woken = 0
    private var wokenUntil = 0L
    private var awakeUntil = 0L
    private var refreshing = false
    private var ticking = false
    private var last = 0L
    private val results = ArrayList<BroadcastReceiver.PendingResult>()

    private fun now() = SystemClock.elapsedRealtime()

    /** The app runs, on the screen or with no screen. False with no
     *  program to start (the dev host). */
    fun startIfNeeded(c: Context): Boolean {
        if (TwilaBridge.activity?.running == true || started) return true
        context = c.applicationContext
        TwilaNative.setFilesDir(c.filesDir.path)
        TwilaNative.setUtcOffset(java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000L)
        if (TwilaBridge.activity == null) TwilaBridge.send = { call -> call() }
        started = TwilaNative.startBackground()
        return started
    }

    /** The phone woke the app for [name]: it goes to the app, and time
     *  passes until the runtime says it's done ([done]), 25 s at most. */
    fun wake(c: Context, name: String, json: String, result: BroadcastReceiver.PendingResult?) {
        if (!startIfNeeded(c)) {
            result?.finish()
            return
        }
        result?.let { results.add(it) }
        woken += 1
        wokenUntil = maxOf(wokenUntil, now() + 25_000)
        TwilaBridge.send { TwilaNative.deviceEvent(name, json) }
        start()
    }

    /** A woken handler ended (`background.done` for a region). */
    fun done() {
        woken = maxOf(0, woken - 1)
    }

    /** Time passes [ms] more: requests are answered and sleeps end. */
    fun keepAwake(ms: Long) {
        awakeUntil = maxOf(awakeUntil, now() + ms)
        start()
    }

    /** A background refresh runs, or ended. */
    fun refreshing(on: Boolean) {
        refreshing = on
        if (on) start()
    }

    private fun start() {
        if (ticking) return
        ticking = true
        last = System.nanoTime()
        main.post(tick)
    }

    private val tick = object : Runnable {
        override fun run() {
            val t = now()
            if (!refreshing && t >= awakeUntil && (woken == 0 || t >= wokenUntil)) {
                ticking = false
                woken = 0
                results.forEach { it.finish() }
                results.clear()
                return
            }
            val a = TwilaBridge.activity
            if (a?.running == true) {
                // The app came up while it ran with no screen: it starts
                // afresh and loads what it needs, so that work is over.
                if (started) {
                    started = false
                    woken = 0
                    TwilaRefresh.cameUp()
                }
                a.tickNow()
            } else {
                val n = System.nanoTime()
                TwilaNative.tick((n - last).coerceAtLeast(0) / 1e9)
                last = n
                TwilaNative.logs()?.lines()?.forEach { Log.i("Twila", it) }
                TwilaNative.crashReports()?.let { Log.e("TwilaCrash", it) }
            }
            main.postDelayed(this, 50)
        }
    }
}

/**
 * `[background] location` (ADR-037): while the app is behind and
 * something has `on location`, this foreground service keeps the phone's
 * updates coming, with the notification Android requires.
 */
class TwilaLocationService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val nm = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Location", NotificationManager.IMPORTANCE_LOW))
        }
        val open = packageManager.getLaunchIntentForPackage(packageName)
        val tap = open?.let { PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE) }
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        val n = b.setContentTitle(applicationInfo.loadLabel(packageManager))
            .setContentText("Using your location")
            .setSmallIcon(R.drawable.twila_notification)
            .setContentIntent(tap)
            .setOngoing(true)
            .build()
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
            } else {
                startForeground(ID, n)
            }
        } catch (e: Exception) {
            Log.w("Twila", "location in the background: Android won't start it: ${e.message}")
            stopSelf()
        }
        return START_NOT_STICKY
    }

    companion object {
        private const val CHANNEL = "twila.location"
        private const val ID = 0x4B4C

        /** Kept on with the app behind: twila.toml `[background] location`. */
        fun wanted(c: Context): Boolean = try {
            val info = c.packageManager.getApplicationInfo(c.packageName, PackageManager.GET_META_DATA)
            info.metaData?.getBoolean("dev.twila.background_location", false) == true
        } catch (_: PackageManager.NameNotFoundException) {
            false
        }

        fun start(c: Context) {
            try {
                val i = Intent(c, TwilaLocationService::class.java)
                if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i) else c.startService(i)
            } catch (e: Exception) {
                // Android 12 and later may not allow it from behind.
                Log.w("Twila", "location in the background: Android won't start it: ${e.message}")
            }
        }

        fun stop(c: Context) {
            c.stopService(Intent(c, TwilaLocationService::class.java))
        }
    }
}
