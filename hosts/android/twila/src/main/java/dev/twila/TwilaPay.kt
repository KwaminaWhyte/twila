package dev.twila

import android.app.Activity
import android.content.Intent
import com.google.android.gms.common.api.ResolvableApiException
import com.google.android.gms.wallet.AutoResolveHelper
import com.google.android.gms.wallet.IsReadyToPayRequest
import com.google.android.gms.wallet.PaymentData
import com.google.android.gms.wallet.PaymentDataRequest
import com.google.android.gms.wallet.PaymentsClient
import com.google.android.gms.wallet.Wallet
import com.google.android.gms.wallet.WalletConstants
import org.json.JSONObject

/**
 * `Pay.available` and `Pay.request` (core.twl, ADR-043): Google Pay's sheet.
 * The runtime writes Google Pay's requests from twila.toml's `[pay]` (the
 * cards taken, the gateway that makes the token, the amount), so this only
 * passes them on. A payment answers `{googlePay: <PaymentData JSON>}`, which
 * the runtime reads; null when the person closed the sheet; `{error}` when
 * it failed.
 *
 * Google Pay is Play services' wallet library: the Twila library only
 * compiles against it, and `twila build android` adds it to apps that call
 * `Pay`, with the manifest's wallet switch.
 */
internal object TwilaPay {
    private const val REQUEST = 0x4b50
    /** The `request` waiting on the sheet. */
    private var waiting: ((Any?) -> Unit)? = null

    /** Whether this app carries Google Pay (`twila build` adds it to apps that pay). */
    private val present: Boolean by lazy {
        try {
            Class.forName("com.google.android.gms.wallet.Wallet")
            true
        } catch (_: ClassNotFoundException) {
            false
        }
    }

    private fun client(a: Activity, environment: String): PaymentsClient =
        Wallet.getPaymentsClient(
            a,
            Wallet.WalletOptions.Builder()
                .setEnvironment(
                    if (environment == "production") WalletConstants.ENVIRONMENT_PRODUCTION
                    else WalletConstants.ENVIRONMENT_TEST,
                )
                .build(),
        )

    fun register() {
        TwilaBridge.register("pay", "available") { args, reply ->
            val a = TwilaBridge.activity
            if (a == null || !present) return@register TwilaBridge.Answer.Now(false)
            try {
                val request = IsReadyToPayRequest.fromJson(args.optString("google"))
                client(a, args.optString("environment")).isReadyToPay(request)
                    .addOnCompleteListener { t -> reply(t.isSuccessful && t.result == true) }
            } catch (_: Exception) {
                return@register TwilaBridge.Answer.Now(false)
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("pay", "request") { args, reply ->
            val a = TwilaBridge.activity
                ?: return@register TwilaBridge.Answer.Now(null)
            if (!present) {
                return@register TwilaBridge.Answer.Now(mapOf("error" to "this build has no Google Pay"))
            }
            val request = try {
                PaymentDataRequest.fromJson(args.optString("google"))
            } catch (e: Exception) {
                return@register TwilaBridge.Answer.Now(mapOf("error" to "Google Pay's request isn't right: ${e.message}"))
            }
            // A sheet still open from before is given up.
            waiting?.invoke(null)
            waiting = reply
            // The sheet is a resolution of the task: it shows over the
            // activity, which hands its result to `result`. A task that
            // finishes without one (rare) answers here.
            client(a, args.optString("environment")).loadPaymentData(request).addOnCompleteListener { t ->
                val e = t.exception
                when {
                    t.isSuccessful -> done(JSONObject().put("googlePay", t.result.toJson()))
                    e is ResolvableApiException -> try {
                        e.startResolutionForResult(a, REQUEST)
                    } catch (x: Exception) {
                        done(mapOf("error" to "Google Pay couldn't show: ${x.message}"))
                    }
                    else -> done(mapOf("error" to (e?.message ?: "Google Pay couldn't take the payment")))
                }
            }
            TwilaBridge.Answer.Later
        }
    }

    /** Answer the `request` waiting, once. */
    private fun done(value: Any?) {
        val reply = waiting ?: return
        waiting = null
        reply(value)
    }

    /** The sheet closed: what it gave, from the activity's result. */
    fun result(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode != REQUEST) return
        when (resultCode) {
            Activity.RESULT_OK -> {
                val paid = data?.let { PaymentData.getFromIntent(it) }
                done(
                    if (paid == null) mapOf("error" to "Google Pay gave no payment")
                    else JSONObject().put("googlePay", paid.toJson()),
                )
            }
            AutoResolveHelper.RESULT_ERROR -> {
                val status = AutoResolveHelper.getStatusFromIntent(data)
                done(mapOf("error" to (status?.statusMessage ?: "Google Pay couldn't take the payment")))
            }
            // The person closed it.
            else -> done(null)
        }
    }
}
