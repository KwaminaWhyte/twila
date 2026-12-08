package dev.twila

import android.app.Activity
import android.util.Log
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import org.json.JSONArray
import org.json.JSONObject

/**
 * In-app purchases with Google Play Billing (core.twl `Store`, ADR-036):
 * `products`, `buy`, `entitlements` and `restore`, and purchases that
 * complete outside `buy` (a pending payment that clears, a purchase on
 * another phone) for the app's `on purchase(t)`.
 *
 * The Twila library only compiles against Play Billing; `twila build`
 * adds it to apps that sell something, so in other apps every call here
 * answers as if the store sold nothing. A transaction goes to the app with
 * its purchase token as `receipt`, for the app's server to check with
 * Google. Twila acknowledges a purchase once it has handed it to the app
 * (Play refunds one not acknowledged within three days).
 */
internal object Purchases {
    private var client: BillingClient? = null
    private var connected = false
    private val waiting = ArrayList<(Boolean) -> Unit>()
    /** Product details Play gave, by id, for `buy`. */
    private val known = HashMap<String, ProductDetails>()
    /** The `buy` waiting on Play's answer. */
    private var buying: ((Any?) -> Unit)? = null

    /** Whether this app carries Play Billing (`twila build` adds it to apps that sell). */
    private val present: Boolean by lazy {
        try {
            Class.forName("com.android.billingclient.api.BillingClient")
            true
        } catch (_: ClassNotFoundException) {
            false
        }
    }

    fun register() {
        TwilaBridge.register("store", "products") { args, reply ->
            val ids = args.optJSONArray("ids")?.let { a -> (0 until a.length()).map { a.optString(it) } } ?: emptyList()
            details(ids) { found -> reply(JSONArray(ids.mapNotNull { found[it]?.let(::product) })) }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("store", "buy") { args, reply ->
            val id = args.optJSONObject("product")?.optString("id") ?: ""
            buy(id, reply)
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("store", "entitlements") { _, reply ->
            owned { reply(it) }
            TwilaBridge.Answer.Later
        }
        // Play keeps what the person owns with their account: asking it
        // again is the restore.
        TwilaBridge.register("store", "restore") { _, reply ->
            owned { reply(it) }
            TwilaBridge.Answer.Later
        }
    }

    /** At launch: purchases that completed while the app was away go to `on purchase`. */
    fun start(a: Activity) {
        if (!present) return
        connect(a) { ok ->
            if (!ok) return@connect
            purchases { all ->
                all.filter { it.purchaseState == Purchase.PurchaseState.PURCHASED && !it.isAcknowledged }
                    .forEach { handOver(it) }
            }
        }
    }

    private fun connect(a: Activity, then: (Boolean) -> Unit) {
        val c = client ?: try {
            BillingClient.newBuilder(a.applicationContext)
                .setListener { result, purchases -> updated(result, purchases) }
                .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
                .enableAutoServiceReconnection()
                .build()
                .also { client = it }
        } catch (_: NoClassDefFoundError) {
            Log.w("Twila", "this build has no Play Billing library: the app doesn't sell anything")
            return then(false)
        }
        if (connected && c.isReady) return then(true)
        waiting.add(then)
        if (waiting.size > 1) return
        c.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) {
                TwilaBridge.post {
                    connected = result.responseCode == BillingClient.BillingResponseCode.OK
                    if (!connected) Log.w("Twila", "Google Play Billing: ${result.debugMessage}")
                    val all = waiting.toList()
                    waiting.clear()
                    all.forEach { it(connected) }
                }
            }

            override fun onBillingServiceDisconnected() {
                connected = false
            }
        })
    }

    private fun ready(then: (BillingClient?) -> Unit) {
        val a = TwilaBridge.activity
        if (a == null || !present) return then(null)
        connect(a) { ok -> then(if (ok) client else null) }
    }

    /** Details for [ids], one-time products and subscriptions both. */
    private fun details(ids: List<String>, done: (Map<String, ProductDetails>) -> Unit) {
        if (ids.isEmpty()) return done(emptyMap())
        ready { c ->
            if (c == null) return@ready done(emptyMap())
            val found = HashMap<String, ProductDetails>()
            var left = 2
            for (type in listOf(BillingClient.ProductType.INAPP, BillingClient.ProductType.SUBS)) {
                val params = QueryProductDetailsParams.newBuilder()
                    .setProductList(ids.map {
                        QueryProductDetailsParams.Product.newBuilder().setProductId(it).setProductType(type).build()
                    })
                    .build()
                c.queryProductDetailsAsync(params) { result, list ->
                    TwilaBridge.post {
                        if (result.responseCode == BillingClient.BillingResponseCode.OK) {
                            list.productDetailsList.forEach { found[it.productId] = it }
                        }
                        left -= 1
                        if (left == 0) {
                            known.putAll(found)
                            done(found)
                        }
                    }
                }
            }
        }
    }

    private fun buy(id: String, reply: (Any?) -> Unit) {
        val a = TwilaBridge.activity ?: return reply(failed("The app isn't showing"))
        val go = { d: ProductDetails ->
            val params = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(d)
            // A subscription buys its base plan.
            d.subscriptionOfferDetails?.let { offers ->
                (offers.firstOrNull { it.offerId == null } ?: offers.firstOrNull())?.let { params.setOfferToken(it.offerToken) }
            }
            buying?.invoke(cancelled())
            buying = reply
            val result = client?.launchBillingFlow(
                a,
                BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(params.build())).build(),
            )
            if (result == null || result.responseCode != BillingClient.BillingResponseCode.OK) {
                buying = null
                reply(failed(result?.debugMessage?.takeIf { it.isNotEmpty() } ?: "Google Play couldn't start the purchase"))
            }
        }
        known[id]?.let { return go(it) }
        details(listOf(id)) { found ->
            found[id]?.let(go) ?: reply(failed("Google Play doesn't sell $id"))
        }
    }

    /** Play's answer to a `buy`, or a purchase that changed outside one. */
    private fun updated(result: BillingResult, purchases: List<Purchase>?) {
        TwilaBridge.post {
            val reply = buying
            buying = null
            when (result.responseCode) {
                BillingClient.BillingResponseCode.OK -> {
                    val list = purchases ?: emptyList()
                    if (reply == null) {
                        list.filter { it.purchaseState == Purchase.PurchaseState.PURCHASED }.forEach { handOver(it) }
                        return@post
                    }
                    val p = list.firstOrNull()
                    when (p?.purchaseState) {
                        Purchase.PurchaseState.PURCHASED -> {
                            reply(JSONObject().put("status", "purchased").put("transaction", transaction(p)).put("error", JSONObject.NULL))
                            acknowledge(p)
                            list.drop(1).filter { it.purchaseState == Purchase.PurchaseState.PURCHASED }.forEach { handOver(it) }
                        }
                        Purchase.PurchaseState.PENDING -> reply(status("pending"))
                        else -> reply(failed("Google Play didn't complete the purchase"))
                    }
                }
                BillingClient.BillingResponseCode.USER_CANCELED -> reply?.invoke(cancelled())
                else -> reply?.invoke(failed(result.debugMessage.ifEmpty { "Google Play couldn't take the payment" }))
            }
        }
    }

    /** A purchase completed outside `buy`: the app's `on purchase(t)`, then acknowledged. */
    private fun handOver(p: Purchase) {
        val json = transaction(p).toString()
        TwilaBridge.send { TwilaNative.deviceEvent("purchase", json) }
        acknowledge(p)
    }

    private fun acknowledge(p: Purchase) {
        if (p.isAcknowledged) return
        val params = AcknowledgePurchaseParams.newBuilder().setPurchaseToken(p.purchaseToken).build()
        client?.acknowledgePurchase(params) { r ->
            if (r.responseCode != BillingClient.BillingResponseCode.OK) {
                Log.w("Twila", "Google Play didn't take the acknowledgement: ${r.debugMessage}")
            }
        }
    }

    /** Every purchase Play has for the person: one-time products and active subscriptions. */
    private fun purchases(done: (List<Purchase>) -> Unit) {
        val c = client ?: return done(emptyList())
        val all = ArrayList<Purchase>()
        var left = 2
        for (type in listOf(BillingClient.ProductType.INAPP, BillingClient.ProductType.SUBS)) {
            c.queryPurchasesAsync(QueryPurchasesParams.newBuilder().setProductType(type).build()) { r, list ->
                TwilaBridge.post {
                    if (r.responseCode == BillingClient.BillingResponseCode.OK) all.addAll(list)
                    left -= 1
                    if (left == 0) done(all)
                }
            }
        }
    }

    private fun owned(reply: (Any?) -> Unit) {
        ready { c ->
            if (c == null) return@ready reply(JSONArray())
            purchases { all ->
                reply(JSONArray(all.filter { it.purchaseState == Purchase.PurchaseState.PURCHASED }.map(::transaction)))
            }
        }
    }

    private fun product(d: ProductDetails): JSONObject {
        val o = JSONObject().put("id", d.productId).put("title", d.name).put("description", d.description)
        val sub = d.subscriptionOfferDetails?.let { offers -> offers.firstOrNull { it.offerId == null } ?: offers.firstOrNull() }
        if (sub != null) {
            // The phase that repeats: after any free or cheaper start.
            val phase = sub.pricingPhases.pricingPhaseList.lastOrNull()
            o.put("price", phase?.formattedPrice ?: "").put("period", phase?.let { period(it.billingPeriod) } ?: JSONObject.NULL)
        } else {
            o.put("price", d.oneTimePurchaseOfferDetails?.formattedPrice ?: "").put("period", JSONObject.NULL)
        }
        return o
    }

    /** An ISO 8601 period ("P1M", "P3M", "P1Y") as `Product.period` says it. */
    private fun period(iso: String): String {
        val m = Regex("P(\\d+)([DWMY])").matchEntire(iso) ?: return "month"
        val n = m.groupValues[1].toIntOrNull() ?: 1
        val unit = when (m.groupValues[2]) { "D" -> "day"; "W" -> "week"; "Y" -> "year"; else -> "month" }
        return if (n == 1) unit else "$n ${unit}s"
    }

    private fun transaction(p: Purchase): JSONObject = JSONObject()
        .put("id", p.orderId ?: p.purchaseToken)
        .put("product", p.products.firstOrNull() ?: "")
        .put("at", p.purchaseTime / 1000.0)
        // Play doesn't tell the phone when a subscription runs out: the
        // app's server asks Google with the token.
        .put("expires", JSONObject.NULL)
        .put("receipt", p.purchaseToken)
        .put("store", "googlePlay")

    private fun status(s: String) = JSONObject().put("status", s).put("transaction", JSONObject.NULL).put("error", JSONObject.NULL)
    private fun cancelled() = status("cancelled")
    private fun failed(why: String) = JSONObject().put("status", "failed").put("transaction", JSONObject.NULL).put("error", why)
}
