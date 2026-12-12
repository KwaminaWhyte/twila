package dev.twila

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.text.SpannableString
import android.text.Spanned
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.util.TypedValue
import android.view.Gravity
import android.widget.RemoteViews
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Home screen widgets and Live Activities (ADR-045).
 *
 * The runtime draws a `widget` when the app calls `Widgets.update`: a plain
 * tree of views per size, in light and dark (`"#fff/#000"`), as JSON. It is
 * kept in shared preferences, so the provider shows it with the app closed:
 * [TwilaWidgetProvider] builds it as [RemoteViews], nested layouts from this
 * library's `twila_widget_*` resources. `twila build android` writes a small
 * provider per widget (`TwilaWidget_DataLeft`) and its `appwidget-provider`
 * info, with what the build drew from the widget's defaults as the
 * placeholder (`assets/twila-widgets.json`).
 *
 * A Live Activity is an ongoing notification whose content is the widget's
 * `lockScreen` tree.
 */
object TwilaWidgets {
    private const val PREFS = "twila.widgets"
    private const val CHANNEL = "twila.live"

    fun register() {
        TwilaBridge.register("widgets", "update") { args, _ ->
            val c = context() ?: return@register TwilaBridge.Answer.Now(null)
            val name = args.optString("name")
            c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
                .putString(name, args.optString("json")).apply()
            refresh(c, name)
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("widgets", "clear") { _, _ ->
            val c = context() ?: return@register TwilaBridge.Answer.Now(null)
            val prefs = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val names = prefs.all.keys.toList()
            prefs.edit().clear().apply()
            for (n in names + placeholders(c).keys().asSequence().toList()) refresh(c, n)
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("liveactivity", "start") { args, _ ->
            val c = context() ?: return@register TwilaBridge.Answer.Now(false)
            TwilaBridge.Answer.Now(notify(c, args.optString("id"), args.optString("json")))
        }
        TwilaBridge.register("liveactivity", "update") { args, _ ->
            val c = context() ?: return@register TwilaBridge.Answer.Now(null)
            if (!args.isNull("json")) notify(c, args.optString("id"), args.optString("json"))
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("liveactivity", "end") { args, _ ->
            val c = context() ?: return@register TwilaBridge.Answer.Now(null)
            val nm = c.getSystemService(NotificationManager::class.java)
            nm?.cancel(args.optString("id"), 1)
            TwilaBridge.Answer.Now(null)
        }
    }

    private fun context(): Context? = TwilaBridge.activity?.applicationContext

    /** Draw widget [name] again wherever it's on the home screen. */
    fun refresh(c: Context, name: String) {
        val provider = ComponentName(c.packageName, "${c.packageName}.TwilaWidget_$name")
        val manager = AppWidgetManager.getInstance(c)
        val ids = try { manager.getAppWidgetIds(provider) } catch (_: Exception) { IntArray(0) }
        for (id in ids) draw(c, manager, id, name)
    }

    /** What the build drew from each widget's defaults. */
    private fun placeholders(c: Context): JSONObject = try {
        JSONObject(c.assets.open("twila-widgets.json").bufferedReader().readText())
    } catch (_: Exception) {
        JSONObject()
    }

    /** The drawing that shows now: the last entry that's due, else the first. */
    private fun drawing(c: Context, name: String): JSONObject? {
        val saved = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(name, null)
        if (saved != null) {
            val entries = try { JSONObject(saved).optJSONArray("entries") } catch (_: Exception) { null }
            if (entries != null && entries.length() > 0) {
                val now = System.currentTimeMillis() / 1000.0
                var pick = entries.getJSONObject(0)
                for (i in 0 until entries.length()) {
                    val e = entries.getJSONObject(i)
                    if (e.optDouble("at", 0.0) <= now) pick = e
                }
                return pick
            }
        }
        return placeholders(c).optJSONObject(name)
    }

    /** Draw widget [name] into home screen widget [id], at the size it has. */
    fun draw(c: Context, manager: AppWidgetManager, id: Int, name: String) {
        val drawn = drawing(c, name) ?: return
        val views = drawn.optJSONObject("views") ?: return
        val size = size(manager.getAppWidgetOptions(id), views)
        val tree = views.optJSONObject(size) ?: return
        // A planned entry shows when the provider next updates: its
        // `updatePeriodMillis` is 30 minutes, the most often Android allows.
        manager.updateAppWidget(id, remote(c, tree, true))
    }

    /** The size the launcher gives the widget, as one the widget comes in. */
    private fun size(options: Bundle, views: JSONObject): String {
        val w = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 110)
        val h = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 110)
        val want = when {
            w >= 250 && h >= 250 -> listOf("large", "medium", "small")
            w >= 250 -> listOf("medium", "small", "large")
            else -> listOf("small", "medium", "large")
        }
        return want.firstOrNull { views.has(it) } ?: views.keys().asSequence().firstOrNull() ?: "small"
    }

    // ---------------------------------------------------------- Live Activities

    /** Show or update an ongoing notification with the activity's `lockScreen` view. */
    private fun notify(c: Context, id: String, json: String): Boolean {
        val drawn = try { JSONObject(json) } catch (_: Exception) { return false }
        val tree = drawn.optJSONObject("views")?.optJSONObject("lockScreen") ?: return false
        if (Build.VERSION.SDK_INT >= 33 &&
            c.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return false
        }
        val nm = c.getSystemService(NotificationManager::class.java) ?: return false
        if (!nm.areNotificationsEnabled()) return false
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            if (nm.getNotificationChannel(CHANNEL) == null) {
                nm.createNotificationChannel(
                    NotificationChannel(CHANNEL, "Live updates", NotificationManager.IMPORTANCE_LOW)
                )
            }
            Notification.Builder(c, CHANNEL)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(c)
        }
        val views = remote(c, tree, false)
        builder.setSmallIcon(R.drawable.twila_notification)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setStyle(Notification.DecoratedCustomViewStyle())
            .setCustomContentView(views)
            .setCustomBigContentView(views)
        link(tree)?.let { builder.setContentIntent(open(c, it)) }
        nm.notify(id, 1, builder.build())
        return true
    }

    // ---------------------------------------------------------- views

    private fun dark(c: Context) =
        (c.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

    private fun link(tree: JSONObject): String? = tree.optString("link").takeIf { it.isNotEmpty() }

    private fun open(c: Context, url: String): PendingIntent {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).setPackage(c.packageName)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return PendingIntent.getActivity(
            c, url.hashCode(), intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    /** The tree as [RemoteViews]; [home] for the home screen (its own background and corners). */
    fun remote(c: Context, tree: JSONObject, home: Boolean): RemoteViews {
        val d = dark(c)
        val root = RemoteViews(c.packageName, if (home) R.layout.twila_widget_root else R.layout.twila_widget_column)
        val bg = color(tree.opt("background"), d) ?: if (home) (if (d) 0xFF1C1C1E.toInt() else Color.WHITE) else null
        if (bg != null && home) {
            if (Build.VERSION.SDK_INT >= 31) {
                root.setColorStateList(R.id.twila_box, "setBackgroundTintList", ColorStateList.valueOf(bg))
            } else {
                root.setInt(R.id.twila_box, "setBackgroundColor", bg)
            }
        }
        val pad = dp(c, tree.optDouble("padding", if (home) 16.0 else 0.0))
        root.setViewPadding(R.id.twila_box, pad, pad, pad, pad)
        // The launcher puts an update into the views it already shows.
        root.removeAllViews(R.id.twila_box)
        for (child in children(tree)) root.addView(R.id.twila_box, node(c, child, d, true))
        link(tree)?.let { root.setOnClickPendingIntent(R.id.twila_box, open(c, it)) }
        return root
    }

    private fun children(n: JSONObject): List<JSONObject> {
        val a = n.optJSONArray("children") ?: JSONArray()
        return (0 until a.length()).mapNotNull { a.optJSONObject(it) }
    }

    /** One view; [vertical]: its parent is a column (a `Spacer` grows down). */
    private fun node(c: Context, n: JSONObject, d: Boolean, vertical: Boolean): RemoteViews {
        val view = n.optString("view")
        // One that grows fills the room it gets, so `justify:` has some to share.
        val grows = n.optDouble("grow", 0.0) > 0
        val r = when (view) {
            "Column", "Widget" -> box(c, n, d, if (grows) R.layout.twila_widget_column_fill else R.layout.twila_widget_column, true)
            "Row" -> box(c, n, d, if (grows) R.layout.twila_widget_row_fill else R.layout.twila_widget_row, false)
            "Stack" -> box(c, n, d, R.layout.twila_widget_stack, true)
            "Spacer" -> RemoteViews(c.packageName, if (vertical) R.layout.twila_widget_spacer_v else R.layout.twila_widget_spacer_h)
            "Divider" -> RemoteViews(c.packageName, R.layout.twila_widget_divider).also {
                it.setInt(R.id.twila_box, "setBackgroundColor", if (d) 0x33FFFFFF else 0x22000000)
            }
            "Text", "Badge", "Link" -> text(c, n, d)
            "Image" -> image(c, n)
            "Icon" -> icon(c, n, d)
            "Progress" -> progress(c, n, d)
            else -> box(c, n, d, R.layout.twila_widget_column, true)
        }
        if (view == "Link") n.optString("to").takeIf { it.isNotEmpty() }?.let {
            r.setOnClickPendingIntent(R.id.twila_box, open(c, it))
        }
        if (grows) {
            val g = RemoteViews(c.packageName, if (vertical) R.layout.twila_widget_grow_v else R.layout.twila_widget_grow_h)
            g.addView(R.id.twila_box, r)
            return g
        }
        return r
    }

    private fun box(c: Context, n: JSONObject, d: Boolean, layout: Int, vertical: Boolean): RemoteViews {
        val r = RemoteViews(c.packageName, layout)
        val gap = n.optDouble("gap", 0.0)
        val kids = children(n)
        for ((i, child) in kids.withIndex()) {
            if (i > 0 && gap > 0 && layout != R.layout.twila_widget_stack) {
                val g = RemoteViews(c.packageName, R.layout.twila_widget_gap)
                val px = dp(c, gap)
                g.setViewPadding(R.id.twila_box, 0, 0, if (vertical) 0 else px, if (vertical) px else 0)
                r.addView(R.id.twila_box, g)
            }
            r.addView(R.id.twila_box, node(c, child, d, vertical))
        }
        val align = n.optString("align")
        val justify = n.optString("justify")
        if (layout != R.layout.twila_widget_stack) {
            val cross = when (align) {
                "center" -> if (vertical) Gravity.CENTER_HORIZONTAL else Gravity.CENTER_VERTICAL
                "end", "trailing", "bottom" -> if (vertical) Gravity.END else Gravity.BOTTOM
                "start", "leading", "top" -> if (vertical) Gravity.START else Gravity.TOP
                else -> if (vertical) Gravity.START else Gravity.CENTER_VERTICAL
            }
            val main = when (justify) {
                "center" -> if (vertical) Gravity.CENTER_VERTICAL else Gravity.CENTER_HORIZONTAL
                "end" -> if (vertical) Gravity.BOTTOM else Gravity.END
                else -> 0
            }
            r.setInt(R.id.twila_box, "setGravity", cross or main)
        }
        styleBox(c, r, n, d)
        return r
    }

    private fun styleBox(c: Context, r: RemoteViews, n: JSONObject, d: Boolean) {
        val pad = dp(c, n.optDouble("padding", 0.0))
        if (pad > 0) r.setViewPadding(R.id.twila_box, pad, pad, pad, pad)
        color(n.opt("background"), d)?.let { bg ->
            r.setInt(R.id.twila_box, "setBackgroundColor", bg)
            if (Build.VERSION.SDK_INT >= 31 && n.has("radius")) {
                r.setViewOutlinePreferredRadius(R.id.twila_box, n.optDouble("radius").toFloat(), TypedValue.COMPLEX_UNIT_DIP)
                r.setBoolean(R.id.twila_box, "setClipToOutline", true)
            }
        }
        if (Build.VERSION.SDK_INT >= 31) {
            if (n.has("width")) r.setViewLayoutWidth(R.id.twila_box, n.optDouble("width").toFloat(), TypedValue.COMPLEX_UNIT_DIP)
            if (n.has("height")) r.setViewLayoutHeight(R.id.twila_box, n.optDouble("height").toFloat(), TypedValue.COMPLEX_UNIT_DIP)
        }
        if (n.has("opacity")) r.setFloat(R.id.twila_box, "setAlpha", n.optDouble("opacity", 1.0).toFloat())
    }

    private fun text(c: Context, n: JSONObject, d: Boolean): RemoteViews {
        val view = n.optString("view")
        val r = RemoteViews(c.packageName, R.layout.twila_widget_text)
        val words = n.optString("value")
        val (size, bold) = font(n)
        val s = SpannableString(words)
        if (bold) s.setSpan(StyleSpan(Typeface.BOLD), 0, s.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (n.optBoolean("italic")) s.setSpan(StyleSpan(Typeface.ITALIC), 0, s.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (n.optBoolean("strike")) s.setSpan(StrikethroughSpan(), 0, s.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        r.setTextViewText(R.id.twila_box, s)
        r.setTextViewTextSize(R.id.twila_box, TypedValue.COMPLEX_UNIT_SP, if (view == "Badge") 12f else size)
        val fallback = when {
            n.optString("style") == "caption" || n.optString("style") == "muted" -> if (d) 0xFF9AA3B2.toInt() else 0xFF6B6A66.toInt()
            else -> if (d) Color.WHITE else 0xFF101828.toInt()
        }
        r.setTextColor(R.id.twila_box, color(n.opt("color"), d) ?: fallback)
        if (n.has("lines")) r.setInt(R.id.twila_box, "setMaxLines", n.optInt("lines"))
        if (view == "Badge") {
            val px = dp(c, 8.0)
            r.setViewPadding(R.id.twila_box, px, dp(c, 2.0), px, dp(c, 2.0))
        }
        styleBox(c, r, n, d)
        return r
    }

    /** A theme text style's size and weight, or the view's own. */
    private fun font(n: JSONObject): Pair<Float, Boolean> {
        val (size, bold) = when (n.optString("style")) {
            "title" -> 22f to true
            "headline" -> 17f to true
            "caption" -> 12f to false
            else -> 15f to false
        }
        val weight = n.optString("fontWeight")
        return (if (n.has("fontSize")) n.optDouble("fontSize").toFloat() else size) to
            (if (weight.isNotEmpty()) weight == "bold" || weight == "semibold" else bold)
    }

    private fun image(c: Context, n: JSONObject): RemoteViews {
        val r = RemoteViews(c.packageName, R.layout.twila_widget_image)
        val source = n.optString("source")
        val bitmap = try {
            when {
                source.startsWith("http") -> {
                    // Saved by the app when it drew the widget, if it had it.
                    val f = File(c.cacheDir, "twila-widget-images/${source.hashCode()}")
                    if (f.exists()) BitmapFactory.decodeFile(f.path) else null
                }
                // A picture in the app's folder.
                source.startsWith("/") -> BitmapFactory.decodeFile(source)
                else -> c.assets.open("twila-assets/$source").use { BitmapFactory.decodeStream(it) }
            }
        } catch (_: Exception) {
            null
        }
        bitmap?.let { r.setImageViewBitmap(R.id.twila_box, scaled(it)) }
        styleBox(c, r, n, false)
        return r
    }

    /** Small enough to cross to the launcher. */
    private fun scaled(b: Bitmap): Bitmap {
        val most = 600
        if (b.width <= most && b.height <= most) return b
        val k = most.toFloat() / maxOf(b.width, b.height)
        return Bitmap.createScaledBitmap(b, (b.width * k).toInt(), (b.height * k).toInt(), true)
    }

    private fun icon(c: Context, n: JSONObject, d: Boolean): RemoteViews {
        val r = RemoteViews(c.packageName, R.layout.twila_widget_image)
        val size = n.optDouble("size", 24.0)
        val px = dp(c, size).coerceAtLeast(1)
        val path = glyph(n.optString("name"))?.let { androidx.core.graphics.PathParser.createPathFromPathData(it) }
        if (path != null) {
            val b = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(b)
            canvas.scale(px / 24f, px / 24f)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG)
            paint.color = color(n.opt("color"), d) ?: if (d) Color.WHITE else 0xFF101828.toInt()
            canvas.drawPath(path, paint)
            r.setImageViewBitmap(R.id.twila_box, b)
        }
        styleBox(c, r, n, d)
        return r
    }

    private fun progress(c: Context, n: JSONObject, d: Boolean): RemoteViews {
        val ring = n.optString("style") == "ring"
        val r = RemoteViews(c.packageName, if (ring) R.layout.twila_widget_ring else R.layout.twila_widget_bar)
        val value = (n.optDouble("value", 0.0).coerceIn(0.0, 1.0) * 1000).toInt()
        r.setProgressBar(R.id.twila_progress, 1000, value, false)
        color(n.opt("color"), d)?.let {
            if (Build.VERSION.SDK_INT >= 31) {
                r.setColorStateList(R.id.twila_progress, "setProgressTintList", ColorStateList.valueOf(it))
            }
        }
        if (ring) {
            r.setTextViewText(R.id.twila_label, n.optString("label"))
            r.setTextColor(R.id.twila_label, if (d) Color.WHITE else 0xFF101828.toInt())
        }
        return r
    }

    /** `"#RRGGBB"`, `"#light/#dark"`, or a theme color's name the theme doesn't set. */
    private fun color(v: Any?, d: Boolean): Int? {
        val s = v as? String ?: return null
        val pick = if ('/' in s) s.split('/').let { if (d) it[1] else it[0] } else s
        if (pick.startsWith("#")) {
            return try { Color.parseColor(pick) } catch (_: IllegalArgumentException) { null }
        }
        return when (pick) {
            "primary" -> 0xFF2F6FED.toInt()
            "success" -> 0xFF1E7A46.toInt()
            "danger", "error" -> 0xFFB3261E.toInt()
            "warning" -> 0xFFB26A00.toInt()
            "muted", "secondary" -> if (d) 0xFF9AA3B2.toInt() else 0xFF6B6A66.toInt()
            "text", "ink" -> if (d) Color.WHITE else 0xFF101828.toInt()
            "onPrimary" -> Color.WHITE
            "surface", "background" -> if (d) 0xFF1C1C1E.toInt() else Color.WHITE
            else -> null
        }
    }

    private fun dp(c: Context, v: Double): Int =
        (v * c.resources.displayMetrics.density + 0.5).toInt()
}

/**
 * A home screen widget drawn from what the app last drew (ADR-045). `twila
 * build android` writes one subclass per `widget`: `class
 * TwilaWidget_DataLeft : TwilaWidgetProvider("DataLeft")`.
 */
open class TwilaWidgetProvider(private val name: String) : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) TwilaWidgets.draw(context, manager, id, name)
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        TwilaWidgets.draw(context, manager, id, name)
    }
}
