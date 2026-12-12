package dev.twila

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.util.Log
import org.json.JSONObject

/**
 * `Location.watchStops()` (ADR-059): the phone stayed somewhere, or left,
 * for `on stop(stop)`, with the app behind or closed.
 *
 * Android has no stops of its own without Play services, so it sends a
 * rough fix every couple of minutes (a few an hour once the app has been
 * behind for a while, as Android limits them) to [TwilaRegionReceiver],
 * and this keeps where the phone has been since when. Fixes near each
 * other for long enough are a stop: only then, and when it leaves, is the
 * app woken. Like regions (ADR-037) it needs `.locationAlways`.
 */
internal object TwilaStops {
    private const val PREFS = "twila-stops"
    const val ACTION = "dev.twila.STOP_FIX"
    private const val EVERY_MS = 2 * 60 * 1000L
    /** Fixes this close are one place, or as close as they're accurate. */
    private const val METRES = 120f
    /** A fix vaguer than this says nothing about staying or leaving. */
    private const val VAGUE = 400f

    fun register() {
        TwilaBridge.register("location", "stops") { args, _ ->
            val c = TwilaBridge.activity?.applicationContext ?: TwilaAwake.context
            if (c != null) {
                val p = prefs(c)
                val on = args.optBoolean("on")
                val e = p.edit().putBoolean("on", on).putLong("after", (args.optDouble("after", 300.0) * 1000).toLong())
                if (!on) e.remove("since")
                e.apply()
                apply(c)
            }
            TwilaBridge.Answer.Now(null)
        }
    }

    private fun prefs(c: Context) = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Follow the phone while the app watches stops and may, else stop. */
    @Suppress("MissingPermission")
    fun apply(c: Context) {
        val m = c.getSystemService(LocationManager::class.java) ?: return
        val pending = pending(c)
        m.removeUpdates(pending)
        if (!prefs(c).getBoolean("on", false) || !TwilaRegions.allowed(c)) return
        val providers = m.allProviders
        val provider = when {
            Build.VERSION.SDK_INT >= 31 && LocationManager.FUSED_PROVIDER in providers -> LocationManager.FUSED_PROVIDER
            LocationManager.NETWORK_PROVIDER in providers -> LocationManager.NETWORK_PROVIDER
            else -> LocationManager.GPS_PROVIDER
        }
        try {
            m.requestLocationUpdates(provider, EVERY_MS, 0f, pending)
        } catch (e: Exception) {
            Log.w("Twila", "stops: Android won't follow the phone: ${e.message}")
        }
    }

    private fun pending(c: Context): PendingIntent {
        val i = Intent(c, TwilaRegionReceiver::class.java).setAction(ACTION)
        val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(c, 2, i, PendingIntent.FLAG_UPDATE_CURRENT or mutable)
    }

    /** A fix came: still here, stopped here now, or gone. */
    fun fix(c: Context, i: Intent, result: BroadcastReceiver.PendingResult) {
        @Suppress("DEPRECATION")
        val l: Location? = i.getParcelableExtra(LocationManager.KEY_LOCATION_CHANGED)
        if (l == null || l.accuracy > VAGUE) return result.finish()
        val p = prefs(c)
        val since = p.getLong("since", 0)
        val here = Location("twila").apply {
            latitude = Double.fromBits(p.getLong("lat", 0))
            longitude = Double.fromBits(p.getLong("lng", 0))
        }
        val told = p.getBoolean("told", false)
        if (since > 0 && l.distanceTo(here) <= maxOf(METRES, l.accuracy)) {
            val stopped = !told && l.time - since >= p.getLong("after", 300_000)
            p.edit().putLong("seen", l.time).putBoolean("told", told || stopped).apply()
            if (stopped) return wake(c, here, l.accuracy, since, null, result)
            return result.finish()
        }
        // Somewhere new: the clock starts again here.
        val seen = p.getLong("seen", since)
        p.edit()
            .putLong("lat", l.latitude.toRawBits()).putLong("lng", l.longitude.toRawBits())
            .putLong("since", l.time).putLong("seen", l.time).putBoolean("told", false)
            .apply()
        if (told) wake(c, here, l.accuracy, since, seen, result) else result.finish()
    }

    private fun wake(c: Context, at: Location, accuracy: Float, since: Long, left: Long?, result: BroadcastReceiver.PendingResult) {
        val json = JSONObject()
            .put("latitude", at.latitude).put("longitude", at.longitude)
            .put("accuracy", accuracy.toDouble()).put("arrived", since / 1000.0)
        if (left != null) json.put("left", left / 1000.0)
        TwilaAwake.wake(c.applicationContext, "stop", json.toString(), result)
    }
}
