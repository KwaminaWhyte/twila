package dev.twila

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import org.json.JSONObject

/**
 * Sign-in (ADR-033). The runtime runs OAuth with PKCE and trades the code
 * for tokens; this opens the provider's page in a Custom Tab and hands back
 * the address the page sends the person to (the app's own scheme, which
 * `twila build android` registers), or null when they close the tab.
 *
 * Hosted checkout (`browser.checkout`, ADR-043) is the same: a page that
 * comes back to the app's scheme. `browser.open` shows a page in a Custom
 * Tab and answers when the person comes back from it.
 *
 * A Custom Tab is a VIEW intent with the session extra, so no androidx
 * library is needed; a phone without Custom Tabs opens its browser.
 * Sign in with Apple has no Android sheet: `auth.apple` isn't here, and
 * `Auth.available("apple")` is false (ADR-033).
 */
internal object TwilaAuth {
    private var waiting: ((Any?) -> Unit)? = null
    /** The scheme the page comes back to; "" for a page that doesn't. */
    private var scheme = ""
    /** The app went behind the tab since it opened. */
    private var left = false

    fun register() {
        TwilaBridge.register("auth", "browse") { args, reply -> browse(args, args.optString("scheme"), reply) }
        TwilaBridge.register("browser", "checkout") { args, reply -> browse(args, args.optString("scheme"), reply) }
        TwilaBridge.register("browser", "open") { args, reply -> browse(args, "", reply) }
    }

    /** Open `url` in a Custom Tab until it comes back to `back` (or the
     *  person comes back to the app, for a page that doesn't). */
    private fun browse(args: JSONObject, back: String, reply: (Any?) -> Unit): TwilaBridge.Answer {
        val a = TwilaBridge.activity ?: return TwilaBridge.Answer.Now(null)
        // A page still open from before is given up.
        waiting?.invoke(null)
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(args.optString("url")))
        intent.putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
        try {
            a.startActivity(intent)
        } catch (_: Exception) {
            waiting = null
            return TwilaBridge.Answer.Now(null)
        }
        waiting = reply
        scheme = back.lowercase()
        left = false
        return TwilaBridge.Answer.Later
    }

    /** A link opened the app: true when it's the redirect a page waits for. */
    fun redirect(url: String): Boolean {
        val reply = waiting ?: return false
        if (scheme.isEmpty() || !url.lowercase().startsWith("$scheme:")) return false
        waiting = null
        reply(url)
        return true
    }

    fun paused() {
        if (waiting != null) left = true
    }

    /** Back in the app without the redirect: the person closed the tab.
     *  A redirect comes in onNewIntent, before onResume. */
    fun resumed() {
        if (waiting == null || !left) return
        TwilaBridge.post {
            val reply = waiting ?: return@post
            waiting = null
            reply(null)
        }
    }
}
