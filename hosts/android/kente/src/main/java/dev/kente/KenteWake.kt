package dev.kente

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject

/**
 * Push notifications and background refresh (ADR-034): what the phone
 * wakes the app for.
 *
 * - The runtime asks for a token at launch when the app has `on
 *   pushToken` (`push.register`). It comes from Firebase Cloud Messaging,
 *   in apps `kente build` gave FCM to (kente.toml `[push] android`); the
 *   Kente library only compiles against it ([KentePushService]).
 * - A push that comes while the app runs goes to `on push(message)` and
 *   shows as a notification. Tapping one opens its `link` through `on
 *   open(link)`, as any link does.
 * - With `on backgroundRefresh`, the runtime asks for refreshes at launch
 *   (`background.schedule`): a periodic [JobScheduler] job, every
 *   `dev.kente.refresh_minutes` at the least (kente.toml `[background]
 *   refresh`, 15 or more) when there's a network. [KenteRefresh] runs the
 *   app's handler in the app that's there, or in the built-in program
 *   started with no screen, until the runtime says it's done
 *   (`background.done`).
 */
internal object KenteWake {
    private const val JOB = 0x4B454E54
    const val CHANNEL = "kente.push"

    fun register() {
        KenteBridge.register("push", "register") { _, _ ->
            val c = KenteBridge.activity ?: return@register KenteBridge.Answer.Now(null)
            if (!hasFcm()) {
                Log.w("Kente", "push: this build has no Firebase Cloud Messaging (kente.toml [push] android)")
            } else {
                KentePushService.token(c)
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("background", "schedule") { _, _ ->
            KenteBridge.activity?.let { schedule(it) }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("background", "done") { args, _ ->
            KenteRefresh.done(args.optBoolean("ok", true))
            KenteBridge.Answer.Now(null)
        }
    }

    fun hasFcm(): Boolean = try {
        Class.forName("com.google.firebase.messaging.FirebaseMessaging")
        true
    } catch (_: ClassNotFoundException) {
        false
    }

    /** The token, new or changed: the app's `on pushToken`, if it runs. */
    fun token(token: String) {
        val json = JSONObject().put("token", token).toString()
        KenteBridge.post { if (running()) KenteBridge.send { KenteNative.deviceEvent("pushToken", json) } }
    }

    /** A message, on the main thread: the app's `on push`, if it runs. */
    fun pushed(title: String, body: String, data: Map<String, String>) {
        val json = JSONObject()
            .put("title", title)
            .put("body", body)
            .put("data", JSONObject(data as Map<*, *>))
            .toString()
        if (running()) KenteBridge.send { KenteNative.deviceEvent("push", json) }
    }

    /** The app shows on the screen, its runtime started. */
    fun running(): Boolean = KenteBridge.activity?.running == true

    /**
     * Show a message as a notification. Tapping it opens the app with its
     * `link` (an ACTION_VIEW intent, as a link from elsewhere would), or
     * just opens the app.
     */
    fun show(c: Context, title: String, body: String, link: String?) {
        if (title.isEmpty() && body.isEmpty()) return
        val nm = c.getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Notifications", NotificationManager.IMPORTANCE_HIGH))
        }
        val open = c.packageManager.getLaunchIntentForPackage(c.packageName) ?: return
        if (!link.isNullOrEmpty()) {
            open.action = Intent.ACTION_VIEW
            open.data = Uri.parse(link)
            open.removeCategory(Intent.CATEGORY_LAUNCHER)
        }
        val id = SystemClock.elapsedRealtime().toInt()
        val tap = PendingIntent.getActivity(c, id, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) android.app.Notification.Builder(c, CHANNEL) else android.app.Notification.Builder(c)
        val n = b.setContentTitle(title)
            .setContentText(body)
            .setSmallIcon(c.applicationInfo.icon)
            .setContentIntent(tap)
            .setAutoCancel(true)
            .build()
        try {
            nm.notify(id, n)
        } catch (_: SecurityException) {
            // Android 13+ without POST_NOTIFICATIONS allowed: nothing shows.
        }
    }

    /** The minutes between refreshes, from the manifest (30 if not said). */
    private fun minutes(c: Context): Long {
        val info = c.packageManager.getApplicationInfo(c.packageName, PackageManager.GET_META_DATA)
        return info.metaData?.getInt("dev.kente.refresh_minutes", 30)?.toLong()?.coerceAtLeast(15) ?: 30
    }

    /** Ask for a refresh every [minutes], when there's a network. Kept
     *  over a restart when the app may hear the phone start. */
    fun schedule(c: Context) {
        val js = c.getSystemService(JobScheduler::class.java)
        val every = minutes(c) * 60_000
        if (js.getPendingJob(JOB)?.intervalMillis == every) return
        val boot = c.checkSelfPermission(android.Manifest.permission.RECEIVE_BOOT_COMPLETED) == PackageManager.PERMISSION_GRANTED
        val job = JobInfo.Builder(JOB, ComponentName(c, KenteRefresh::class.java))
            .setPeriodic(every)
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(boot)
            .build()
        if (js.schedule(job) != JobScheduler.RESULT_SUCCESS) Log.w("Kente", "background refresh: Android won't schedule it")
    }
}

/**
 * A background refresh: the app's `on backgroundRefresh`, in the app if
 * it runs, else in the built-in program started with no screen. Time
 * passes here while it runs, as the activity's frames don't come.
 */
class KenteRefresh : JobService() {
    private val main = Handler(Looper.getMainLooper())
    private var params: JobParameters? = null
    private var headless = false
    private var last = 0L
    private val tick = object : Runnable {
        override fun run() {
            if (params == null) return
            val a = KenteBridge.activity
            if (a?.running == true) {
                // The app came up while a headless refresh ran: it starts
                // afresh and loads what it needs, so the refresh is over.
                if (headless) return finish(true)
                a.tickNow()
            } else {
                val now = System.nanoTime()
                KenteNative.tick((now - last).coerceAtLeast(0) / 1e9)
                last = now
                KenteNative.logs()?.lines()?.forEach { Log.i("Kente", it) }
                KenteNative.crashReports()?.let { Log.e("KenteCrash", it) }
            }
            main.postDelayed(this, 50)
        }
    }

    override fun onStartJob(p: JobParameters): Boolean {
        current?.finish(false)
        current = this
        params = p
        val a = KenteBridge.activity
        if (a?.running == true) {
            headless = false
            KenteBridge.send { KenteNative.deviceEvent("backgroundRefresh", "{}") }
        } else {
            headless = true
            KenteNative.setFilesDir(filesDir.path)
            KenteNative.setUtcOffset(java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000L)
            if (a == null) KenteBridge.send = { call -> call() }
            if (!KenteNative.startBackground()) {
                finish(true)
                return false
            }
        }
        // `background.done` may have come already.
        if (params == null) return false
        last = System.nanoTime()
        main.post(tick)
        return true
    }

    override fun onStopJob(p: JobParameters): Boolean {
        params = null
        main.removeCallbacks(tick)
        if (current === this) current = null
        return true
    }

    private fun finish(ok: Boolean) {
        val p = params ?: return
        params = null
        main.removeCallbacks(tick)
        if (current === this) current = null
        Log.i("Kente", "background refresh " + if (ok) "done" else "failed")
        jobFinished(p, false)
    }

    companion object {
        private var current: KenteRefresh? = null

        /** The runtime says the refresh ended. */
        fun done(ok: Boolean) {
            current?.finish(ok)
        }
    }
}
