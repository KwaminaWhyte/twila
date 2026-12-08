package dev.twila

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.telephony.euicc.DownloadableSubscription
import android.telephony.euicc.EuiccManager
import android.util.Log

/**
 * `esim` (core.twl, ADR-044): installing an eSIM the person bought in the
 * app, with the platform's `EuiccManager` (Android 9 and later).
 *
 * `downloadSubscription` installs at once for an app the eSIM's profile
 * gives carrier privileges to; for any other app Android shows its own
 * consent screen first, and says how it ended through the same callback:
 * `installed`, or an error. An error after the consent screen with no
 * detail is the person saying no (`cancelled`); with detail it's a real
 * failure (`failed`). Android can't always tell those apart. When it
 * can't download in the app at all, the code goes to Android's own eSIM
 * setup (its install link, else the SIM settings): `handedOff`.
 */
internal object ESims {
    private const val ACTION = "dev.twila.ESIM"
    /** How long Android has to say how a download ended. */
    private const val WAIT_MS = 4 * 60 * 1000L
    /** Consent, then a confirmation code: more than this is a loop. */
    private const val MAX_RESOLUTIONS = 3

    fun register() {
        TwilaBridge.register("esim", "available") { _, _ ->
            val c = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            TwilaBridge.Answer.Now(manager(c) != null)
        }
        TwilaBridge.register("esim", "install") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now("unsupported")
            install(a, args.optString("code"), reply)
            TwilaBridge.Answer.Later
        }
        // The mobile network page: lines, roaming, and which carries data.
        TwilaBridge.register("esim", "openSettings") { _, _ ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            for (action in listOf(Settings.ACTION_DATA_ROAMING_SETTINGS, Settings.ACTION_WIRELESS_SETTINGS)) {
                try {
                    a.startActivity(Intent(action))
                    break
                } catch (_: Exception) {
                }
            }
            TwilaBridge.Answer.Now(null)
        }
    }

    /** The phone's eSIM manager, when it has an eSIM that's on. */
    private fun manager(c: Context): EuiccManager? {
        if (Build.VERSION.SDK_INT < 28) return null
        val m = c.getSystemService(EuiccManager::class.java) ?: return null
        return if (m.isEnabled) m else null
    }

    /** The activation code without "LPA:", as `EuiccManager` wants it. */
    private fun bare(code: String): String {
        val t = code.trim()
        return if (t.startsWith("LPA:", ignoreCase = true)) t.substring(4) else t
    }

    private fun install(a: TwilaActivity, code: String, reply: (Any?) -> Unit) {
        if (Build.VERSION.SDK_INT < 28) return reply("unsupported")
        val m = manager(a) ?: return reply("unsupported")
        if (code.isBlank()) return reply("failed")
        val c = a.applicationContext
        val main = Handler(Looper.getMainLooper())
        var settled = false
        var resolutions = 0
        var receiver: BroadcastReceiver? = null
        val timeout = Runnable { finish(c, receiver, "handedOff", reply).also { settled = true } }

        fun end(how: String) {
            if (settled) return
            settled = true
            main.removeCallbacks(timeout)
            finish(c, receiver, how, reply)
        }

        // Nothing showed yet: Android's own eSIM setup takes the code.
        fun handOff() = end(if (openSetup(a, code)) "handedOff" else "failed")

        try {
            // One action per try, so a late answer to an earlier one can't end this one.
            val action = "$ACTION.${System.nanoTime()}"
            val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            val callback = PendingIntent.getBroadcast(
                c, 0, Intent(action).setPackage(c.packageName), PendingIntent.FLAG_UPDATE_CURRENT or mutable,
            )
            receiver = object : BroadcastReceiver() {
                override fun onReceive(ctx: Context?, i: Intent?) {
                    when (resultCode) {
                        EuiccManager.EMBEDDED_SUBSCRIPTION_RESULT_OK -> end("installed")
                        EuiccManager.EMBEDDED_SUBSCRIPTION_RESULT_RESOLVABLE_ERROR -> {
                            // Android needs the person: its consent screen
                            // reports the end to this same callback.
                            val shown = TwilaBridge.activity
                            if (shown == null || i == null || resolutions >= MAX_RESOLUTIONS) {
                                if (resolutions > 0) end("failed") else handOff()
                                return
                            }
                            try {
                                m.startResolutionActivity(shown, 0, i, callback)
                                resolutions++
                            } catch (e: Exception) {
                                if (resolutions > 0) end("failed") else handOff()
                            }
                        }
                        else -> {
                            val detail = i?.getIntExtra(EuiccManager.EXTRA_EMBEDDED_SUBSCRIPTION_DETAILED_CODE, 0) ?: 0
                            Log.i("Twila", "eSIM: Android said $resultCode, detail $detail")
                            when {
                                resolutions > 0 && detail == 0 -> end("cancelled")
                                resolutions > 0 -> end("failed")
                                else -> handOff()
                            }
                        }
                    }
                }
            }
            if (Build.VERSION.SDK_INT >= 33) {
                c.registerReceiver(receiver, IntentFilter(action), Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("UnspecifiedRegisterReceiverFlag")
                c.registerReceiver(receiver, IntentFilter(action))
            }
            main.postDelayed(timeout, WAIT_MS)
            m.downloadSubscription(DownloadableSubscription.forActivationCode(bare(code)), true, callback)
        } catch (e: Exception) {
            Log.w("Twila", "eSIM: Android won't download it here: ${e.message}")
            handOff()
        }
    }

    private fun finish(c: Context, r: BroadcastReceiver?, how: String, reply: (Any?) -> Unit) {
        r?.let { try { c.unregisterReceiver(it) } catch (_: Exception) {} }
        reply(how)
    }

    /** Android's eSIM install link, else the SIM settings. */
    private fun openSetup(a: TwilaActivity, code: String): Boolean {
        val link = Uri.parse(
            "https://esimsetup.android.com/esim_qrcode_provisioning?carddata=" + Uri.encode("LPA:" + bare(code)),
        )
        val tries = listOf(
            Intent(Intent.ACTION_VIEW, link),
            Intent(EuiccManager.ACTION_MANAGE_EMBEDDED_SUBSCRIPTIONS),
        )
        for (i in tries) {
            if (i.resolveActivity(a.packageManager) == null) continue
            try {
                a.startActivity(i)
                return true
            } catch (_: Exception) {
            }
        }
        return false
    }
}
