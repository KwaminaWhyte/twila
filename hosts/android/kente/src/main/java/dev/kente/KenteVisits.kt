package dev.kente

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.location.Geocoder
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import org.json.JSONObject
import java.util.Locale

/**
 * `Location.watchVisits()` (ADR-044): the city and country the phone
 * arrives in, for `on visit(place)`, with the app behind or closed.
 *
 * Android has no visits of its own, so the phone sends a rough fix at most
 * every 15 minutes and 1 km, to [KenteRegionReceiver] (which also starts
 * the app when it isn't running); the fix is named on the phone with
 * [Geocoder] and goes to the runtime, which drops a place equal to the last
 * one. Like regions (ADR-037) it needs `.locationAlways`.
 */
internal object KenteVisits {
    private const val PREFS = "kente-visits"
    const val ACTION = "dev.kente.VISIT"
    private const val EVERY_MS = 15 * 60 * 1000L
    private const val METRES = 1000f

    fun register() {
        KenteBridge.register("location", "visits") { args, _ ->
            val c = KenteBridge.activity?.applicationContext ?: KenteAwake.context
            if (c != null) {
                prefs(c).edit().putBoolean("on", args.optBoolean("on")).apply()
                apply(c)
            }
            KenteBridge.Answer.Now(null)
        }
    }

    private fun prefs(c: Context) = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Follow the phone while the app watches visits and may, else stop. */
    @Suppress("MissingPermission")
    fun apply(c: Context) {
        val m = c.getSystemService(LocationManager::class.java) ?: return
        val pending = pending(c)
        m.removeUpdates(pending)
        if (!prefs(c).getBoolean("on", false) || !KenteRegions.allowed(c)) return
        val providers = m.allProviders
        val provider = when {
            Build.VERSION.SDK_INT >= 31 && LocationManager.FUSED_PROVIDER in providers -> LocationManager.FUSED_PROVIDER
            LocationManager.NETWORK_PROVIDER in providers -> LocationManager.NETWORK_PROVIDER
            else -> LocationManager.PASSIVE_PROVIDER
        }
        try {
            m.requestLocationUpdates(provider, EVERY_MS, METRES, pending)
        } catch (e: Exception) {
            Log.w("Kente", "visits: Android won't follow the phone: ${e.message}")
        }
    }

    private fun pending(c: Context): PendingIntent {
        val i = Intent(c, KenteRegionReceiver::class.java).setAction(ACTION)
        val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(c, 1, i, PendingIntent.FLAG_UPDATE_CURRENT or mutable)
    }

    /** A fix came: name its place off the main thread, then wake the app. */
    fun arrived(c: Context, i: Intent, result: BroadcastReceiver.PendingResult) {
        @Suppress("DEPRECATION")
        val l: Location? = i.getParcelableExtra(LocationManager.KEY_LOCATION_CHANGED)
        if (l == null || !Geocoder.isPresent()) return result.finish()
        val app = c.applicationContext
        Thread {
            val json = try {
                @Suppress("DEPRECATION")
                val a = Geocoder(app, Locale.getDefault()).getFromLocation(l.latitude, l.longitude, 1)?.firstOrNull()
                val code = a?.countryCode
                if (code.isNullOrEmpty()) {
                    null
                } else {
                    JSONObject()
                        .put("city", a.locality ?: a.subAdminArea ?: JSONObject.NULL)
                        .put("country", a.countryName ?: code)
                        .put("countryCode", code)
                        .put("latitude", l.latitude)
                        .put("longitude", l.longitude)
                        .put("accuracy", l.accuracy.toDouble())
                        .put("at", l.time / 1000.0)
                        .toString()
                }
            } catch (e: Exception) {
                Log.w("Kente", "visits: couldn't name the place: ${e.message}")
                null
            }
            Handler(Looper.getMainLooper()).post {
                if (json == null) result.finish() else KenteAwake.wake(app, "visit", json, result)
            }
        }.start()
    }
}
