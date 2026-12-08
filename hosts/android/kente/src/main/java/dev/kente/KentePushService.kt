package dev.kente

import android.content.Context
import android.util.Log
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/**
 * Firebase Cloud Messaging for push (ADR-034). The Kente library compiles
 * against it but doesn't carry it: `kente build android` adds it, with the
 * app's google-services.json, to apps with `on push` or `on pushToken`,
 * and names this service in their manifest. Nothing else touches FCM's
 * classes, so apps without it never load them.
 *
 * A message with a notification part that comes while the app is behind
 * is shown by FCM itself, and a tap brings its data in the launch intent
 * ([KenteActivity] opens its `link`). Everything else comes here.
 */
class KentePushService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        KenteWake.token(token)
    }

    /** On FCM's thread: shown, and to the app's `on push` if it runs. */
    override fun onMessageReceived(m: RemoteMessage) {
        val n = m.notification
        val data = HashMap(m.data)
        val title = n?.title ?: data["title"] ?: ""
        val body = n?.body ?: data["body"] ?: ""
        val link = data["link"] ?: n?.link?.toString()
        if (link != null) data["link"] = link
        KenteWake.show(applicationContext, title, body, link)
        KenteBridge.post { KenteWake.pushed(title, body, data) }
    }

    companion object {
        /** The current token, for the app's `on pushToken`. */
        fun token(c: Context) {
            try {
                FirebaseMessaging.getInstance().token.addOnCompleteListener { t ->
                    if (t.isSuccessful) {
                        t.result?.let { KenteWake.token(it) }
                    } else {
                        Log.w("Kente", "push: no token from FCM: ${t.exception?.message}")
                    }
                }
            } catch (e: IllegalStateException) {
                // No google-services.json: Firebase didn't start.
                Log.w("Kente", "push: Firebase isn't set up in ${c.packageName}: ${e.message}")
            }
        }
    }
}
