package dev.twila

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
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject

/**
 * Push notifications and background refresh (ADR-034): what the phone
 * wakes the app for.
 *
 * - The runtime asks for a token at launch when the app has `on
 *   pushToken` (`push.register`). It comes from Firebase Cloud Messaging,
 *   in apps `twila build` gave FCM to (twila.toml `[push] android`); the
 *   Twila library only compiles against it ([TwilaPushService]).
 * - A push that comes while the app runs goes to `on push(message)` and
 *   shows as a notification. Tapping one opens its `link` through `on
 *   open(link)`, as any link does.
 * - With `on backgroundRefresh`, the runtime asks for refreshes at launch
 *   (`background.schedule`): a periodic [JobScheduler] job, every
 *   `dev.twila.refresh_minutes` at the least (twila.toml `[background]
 *   refresh`, 15 or more) when there's a network. [TwilaRefresh] runs the
 *   app's handler in the app that's there, or in the built-in program
 *   started with no screen, until the runtime says it's done
 *   (`background.done`).
 */
internal object TwilaWake {
    private const val JOB = 0x4B454E54
    const val CHANNEL = "twila.push"

    fun register() {
        TwilaBridge.register("push", "register") { _, _ ->
            val c = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            if (!hasFcm()) {
                Log.w("Twila", "push: this build has no Firebase Cloud Messaging (twila.toml [push] android)")
            } else {
                TwilaPushService.token(c)
            }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("background", "schedule") { _, _ ->
            TwilaBridge.activity?.let { schedule(it) }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("background", "done") { args, _ ->
            if (args.optString("what") in listOf("region", "visit", "stop")) {
                TwilaAwake.done()
            } else {
                TwilaRefresh.done(args.optBoolean("ok", true))
            }
            TwilaBridge.Answer.Now(null)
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
        TwilaBridge.post { if (running()) TwilaBridge.send { TwilaNative.deviceEvent("pushToken", json) } }
    }

    /** A message, on the main thread: the app's `on push`, if it runs. */
    fun pushed(title: String, body: String, data: Map<String, String>) {
        val json = JSONObject()
            .put("title", title)
            .put("body", body)
            .put("data", JSONObject(data as Map<*, *>))
            .toString()
        if (running()) TwilaBridge.send { TwilaNative.deviceEvent("push", json) }
    }

    /** The app shows on the screen, its runtime started. */
    fun running(): Boolean = TwilaBridge.activity?.running == true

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
            .setSmallIcon(R.drawable.twila_notification)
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
        return info.metaData?.getInt("dev.twila.refresh_minutes", 30)?.toLong()?.coerceAtLeast(15) ?: 30
    }

    /** Ask for a refresh every [minutes], when there's a network. Kept
     *  over a restart when the app may hear the phone start. */
    fun schedule(c: Context) {
        val js = c.getSystemService(JobScheduler::class.java)
        val every = minutes(c) * 60_000
        if (js.getPendingJob(JOB)?.intervalMillis == every) return
        val boot = c.checkSelfPermission(android.Manifest.permission.RECEIVE_BOOT_COMPLETED) == PackageManager.PERMISSION_GRANTED
        val job = JobInfo.Builder(JOB, ComponentName(c, TwilaRefresh::class.java))
            .setPeriodic(every)
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(boot)
            .build()
        if (js.schedule(job) != JobScheduler.RESULT_SUCCESS) Log.w("Twila", "background refresh: Android won't schedule it")
    }
}

/**
 * A background refresh: the app's `on backgroundRefresh`, in the app if
 * it runs, else in the built-in program started with no screen. Time
 * passes for it through [TwilaAwake], as the activity's frames don't come.
 */
class TwilaRefresh : JobService() {
    private var params: JobParameters? = null
    private var headless = false

    override fun onStartJob(p: JobParameters): Boolean {
        current?.finish(false)
        current = this
        params = p
        headless = TwilaBridge.activity?.running != true
        if (!TwilaAwake.startIfNeeded(this)) {
            finish(true)
            return false
        }
        TwilaAwake.refreshing(true)
        TwilaBridge.send { TwilaNative.deviceEvent("backgroundRefresh", "{}") }
        // `background.done` may have come already.
        return params != null
    }

    override fun onStopJob(p: JobParameters): Boolean {
        params = null
        TwilaAwake.refreshing(false)
        if (current === this) current = null
        return true
    }

    private fun finish(ok: Boolean) {
        val p = params ?: return
        params = null
        TwilaAwake.refreshing(false)
        if (current === this) current = null
        Log.i("Twila", "background refresh " + if (ok) "done" else "failed")
        jobFinished(p, false)
    }

    companion object {
        private var current: TwilaRefresh? = null

        /** The runtime says the refresh ended. */
        fun done(ok: Boolean) {
            current?.finish(ok)
        }

        /** The app came up while a refresh ran with no screen: it starts
         *  afresh and loads what it needs, so the refresh is over. */
        fun cameUp() {
            current?.takeIf { it.headless }?.finish(true)
        }
    }
}
