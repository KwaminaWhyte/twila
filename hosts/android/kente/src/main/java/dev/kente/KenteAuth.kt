package dev.kente

import android.content.Intent
import android.net.Uri
import android.os.Bundle

/**
 * Sign-in (ADR-033). The runtime runs OAuth with PKCE and trades the code
 * for tokens; this opens the provider's page in a Custom Tab and hands back
 * the address the page sends the person to (the app's own scheme, which
 * `kente build android` registers), or null when they close the tab.
 *
 * A Custom Tab is a VIEW intent with the session extra, so no androidx
 * library is needed; a phone without Custom Tabs opens its browser.
 * Sign in with Apple has no Android sheet: `auth.apple` isn't here, and
 * `Auth.available("apple")` is false (ADR-033).
 */
internal object KenteAuth {
    private var waiting: ((Any?) -> Unit)? = null
    private var scheme = ""
    /** The app went behind the tab since it opened. */
    private var left = false

    fun register() {
        KenteBridge.register("auth", "browse") { args, reply ->
            val a = KenteBridge.activity ?: return@register KenteBridge.Answer.Now(null)
            // A page still open from before is given up.
            waiting?.invoke(null)
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(args.optString("url")))
            intent.putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            try {
                a.startActivity(intent)
            } catch (_: Exception) {
                waiting = null
                return@register KenteBridge.Answer.Now(null)
            }
            waiting = reply
            scheme = args.optString("scheme").lowercase()
            left = false
            KenteBridge.Answer.Later
        }
    }

    /** A link opened the app: true when it's the redirect a sign-in waits for. */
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
        KenteBridge.post {
            val reply = waiting ?: return@post
            waiting = null
            reply(null)
        }
    }
}
