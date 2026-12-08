package dev.kente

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
 * `permissions`, `clipboard`, `link`, `phone` and `store` (core.kn,
 * ADR-025): what the app asks the phone to allow, and what it hands to other
 * apps.
 *
 * Android doesn't say whether a permission was asked for before: the first
 * answer is kept, so a permission not granted is `notAsked` until then and
 * `denied` after. A permission the manifest doesn't name (kente.toml's
 * `[permissions]` adds them) is denied, and the log says what to add.
 */
internal object DeviceServices {
    private const val ASK = 0x4B10
    private const val PREFS = "kente-permissions"
    private var asking: Pair<String, (Any?) -> Unit>? = null

    fun register() {
        KenteBridge.register("permissions", "status") { args, _ ->
            val a = KenteBridge.activity ?: return@register KenteBridge.Answer.Now("denied")
            KenteBridge.Answer.Now(status(a, args.optString("kind")))
        }
        KenteBridge.register("permissions", "ask") { args, reply ->
            val a = KenteBridge.activity ?: return@register KenteBridge.Answer.Now(false)
            val kind = args.optString("kind")
            when (status(a, kind)) {
                "granted" -> return@register KenteBridge.Answer.Now(true)
                "restricted" -> return@register KenteBridge.Answer.Now(false)
            }
            val names = names(kind).filter { declared(a, it) }
            if (names.isEmpty()) {
                Log.w("Kente", "the app asked for $kind: add `$kind = \"...\"` to [permissions] in kente.toml")
                return@register KenteBridge.Answer.Now(false)
            }
            // One prompt at a time: an earlier one still out gets a no.
            asking?.second?.invoke(false)
            asking = kind to reply
            a.requestPermissions(names.toTypedArray(), ASK)
            KenteBridge.Answer.Later
        }
        KenteBridge.register("permissions", "openSettings") { _, _ ->
            KenteBridge.activity?.let { a ->
                start(a, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", a.packageName, null)))
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("clipboard", "copy") { args, _ ->
            KenteBridge.activity?.let { a ->
                a.getSystemService(ClipboardManager::class.java)
                    ?.setPrimaryClip(ClipData.newPlainText("", args.optString("text")))
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("clipboard", "text") { _, _ ->
            val a = KenteBridge.activity ?: return@register KenteBridge.Answer.Now(null)
            val clip = a.getSystemService(ClipboardManager::class.java)?.primaryClip
            val text = if (clip != null && clip.itemCount > 0) clip.getItemAt(0).coerceToText(a)?.toString() else null
            KenteBridge.Answer.Now(text)
        }
        KenteBridge.register("link", "open") { args, _ ->
            KenteBridge.activity?.let { a ->
                val url = args.optString("url")
                if (url.isNotEmpty()) start(a, Intent(Intent.ACTION_VIEW, Uri.parse(url)))
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("phone", "call") { args, _ ->
            // The dialler with the number in: the person taps to call, so
            // the app needs no CALL_PHONE permission.
            KenteBridge.activity?.let { a ->
                start(a, Intent(Intent.ACTION_DIAL, Uri.parse("tel:" + dial(args.optString("number")))))
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("phone", "text") { args, _ ->
            KenteBridge.activity?.let { a ->
                val send = Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:" + dial(args.optString("to"))))
                val body = args.optString("body")
                if (body.isNotEmpty()) send.putExtra("sms_body", body)
                start(a, send)
            }
            KenteBridge.Answer.Now(null)
        }
        KenteBridge.register("store", "askForReview") { _, _ ->
            KenteBridge.activity?.let { a ->
                // Google Play decides whether it shows; nothing to do when
                // it won't, or the phone has no Play Store, or the build left
                // Play's library out (the app never asks: `kente build`).
                try {
                    val manager = ReviewManagerFactory.create(a)
                    manager.requestReviewFlow().addOnCompleteListener { t ->
                        if (t.isSuccessful) manager.launchReviewFlow(a, t.result)
                    }
                } catch (e: Exception) {
                    Log.w("Kente", "no review prompt: ${e.message}")
                } catch (_: NoClassDefFoundError) {
                    Log.w("Kente", "no review prompt: this build has no Play review library")
                }
            }
            KenteBridge.Answer.Now(null)
        }
    }

    /** The activity's answer to [ASK]. */
    fun permission(request: Int, results: IntArray) {
        if (request != ASK) return
        val (kind, reply) = asking ?: return
        asking = null
        KenteBridge.activity?.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            ?.edit()?.putBoolean(kind, true)?.apply()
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
        "location" -> listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
        "notifications" -> if (Build.VERSION.SDK_INT >= 33) listOf(Manifest.permission.POST_NOTIFICATIONS) else emptyList()
        "photos" -> if (Build.VERSION.SDK_INT >= 33) {
            listOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
        } else {
            listOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        else -> emptyList()
    }

    /** Whether the app's manifest names [permission]: Android says no to any it doesn't. */
    private fun declared(a: Activity, permission: String): Boolean = try {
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
            Log.w("Kente", "no app here opens ${intent.data}")
        }
    }
}
