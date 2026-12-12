package dev.twila

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper

// Charts, rings and QR codes (ADR-042). The runtime works out what to draw
// (a chart's heights from 0 to 1, a QR code's modules); these views only
// draw it, in the view's `color:`.

/** Whether the phone's animations are on (Settings, Remove animations). */
internal fun motionOn(context: Context): Boolean = android.provider.Settings.Global.getFloat(
    context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
) > 0f

/** Grows from 0 to 1 over 0.6 seconds the first time [run] is called, or
 *  straight to 1 with animations off; [step] redraws. */
internal class GrowIn(private val view: View, private val step: () -> Unit) {
    var value = 0f
        private set
    private var started = false

    fun run() {
        if (started) return
        started = true
        if (!motionOn(view.context)) {
            value = 1f
            step()
            return
        }
        android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 600
            interpolator = android.view.animation.DecelerateInterpolator(1.5f)
            addUpdateListener { value = it.animatedValue as Float; step() }
            start()
        }
    }
}

internal fun spokenNumber(v: Double): String {
    val r = Math.round(v * 100) / 100.0
    return if (r == Math.rint(r)) r.toLong().toString() else r.toString()
}

/**
 * `Chart(values, labels:, style:, selection:)`: bars, a line or an area,
 * each value over its label. Tapping a bar or point sends its index (or -1
 * to clear a pick) through [picked]. TalkBack reads a summary, then each
 * value in turn (one virtual view per value).
 */
internal class TwilaChart(context: Context) : View(context) {
    var values: List<Double> = emptyList()
        set(v) { field = v; changed() }
    var heights: List<Double> = emptyList()
        set(v) { field = v; changed() }
    var labels: List<String> = emptyList()
        set(v) { field = v; changed() }
    var style = "bar"
        set(v) { field = v; changed() }
    var selection = -1
        set(v) { field = v; changed() }
    var selects = false
        set(v) { field = v; changed() }
    var tint = ViewRenderer.PRIMARY
        set(v) { field = v; invalidate() }
    var says: String? = null
        set(v) { field = v; changed() }
    var hint: String? = null
        set(v) { field = v; changed() }
    var picked: ((Int) -> Unit)? = null

    private val d = resources.displayMetrics.density
    private val grow = GrowIn(this) { invalidate() }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
        strokeCap = Paint.Cap.ROUND
    }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val helper = Helper()

    init {
        ViewCompat.setAccessibilityDelegate(this, helper)
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (values.isNotEmpty()) grow.run()
    }

    private fun changed() {
        if (isAttachedToWindow && values.isNotEmpty()) grow.run()
        invalidate()
        helper.invalidateRoot()
    }

    private val labelRow get() = if (labels.isEmpty()) 0f else 20f * d
    private val slot get() = width / maxOf(1, values.size).toFloat()
    private val plotTop get() = 6f * d
    private val plotBottom get() = height - labelRow - if (style == "bar") 0f else 6f * d

    /** Where value [i] is drawn: its bar, or the centre of its point. */
    private fun mark(i: Int): RectF {
        val h = (heights.getOrNull(i) ?: 0.0).toFloat() * (plotBottom - plotTop)
        return if (style == "bar") {
            RectF(slot * (i + 0.2f), plotBottom - h, slot * (i + 0.8f), plotBottom)
        } else {
            val x = slot * (i + 0.5f)
            RectF(x, plotBottom - h, x, plotBottom - h)
        }
    }

    override fun onDraw(canvas: Canvas) {
        // The line the values stand on, so a chart of zeros still reads as one.
        fill.color = ViewRenderer.LINE
        canvas.drawRect(0f, plotBottom - d, width.toFloat(), plotBottom, fill)
        if (values.isEmpty()) {
            text.color = ViewRenderer.MUTED
            text.textSize = 14f * d * resources.configuration.fontScale.coerceAtMost(1.3f)
            canvas.drawText("No data yet", width / 2f, (plotTop + plotBottom) / 2f, text)
            return
        }
        val k = grow.value
        if (style == "bar") {
            // A pick past the end (the values changed) is no pick.
            val dim = selection in values.indices
            for (i in values.indices) {
                val r = mark(i)
                r.top = r.bottom - r.height() * k
                if (r.height() <= 0f) continue
                fill.color = if (dim && i != selection) (tint and 0x00FFFFFF) or (0x59 shl 24) else tint
                val radius = minOf(6f * d, r.width() / 2, r.height())
                // Rounded at the top only.
                val p = Path()
                p.addRoundRect(r, floatArrayOf(radius, radius, radius, radius, 0f, 0f, 0f, 0f), Path.Direction.CW)
                canvas.drawPath(p, fill)
            }
        } else {
            val pts = values.indices.map { mark(it) }
            canvas.save()
            // The line draws from left to right as it grows in.
            canvas.clipRect(0f, 0f, width * k, height.toFloat())
            val line = Path()
            pts.forEachIndexed { i, r -> if (i == 0) line.moveTo(r.centerX(), r.centerY()) else line.lineTo(r.centerX(), r.centerY()) }
            if (style == "area") {
                val area = Path(line)
                area.lineTo(pts.last().centerX(), plotBottom)
                area.lineTo(pts.first().centerX(), plotBottom)
                area.close()
                fill.color = (tint and 0x00FFFFFF) or (0x2E shl 24)
                canvas.drawPath(area, fill)
            }
            stroke.color = tint
            stroke.strokeWidth = 2.5f * d
            canvas.drawPath(line, stroke)
            pts.getOrNull(selection)?.let { r ->
                fill.color = ViewRenderer.BG
                canvas.drawCircle(r.centerX(), r.centerY(), 7f * d, fill)
                fill.color = tint
                canvas.drawCircle(r.centerX(), r.centerY(), 5f * d, fill)
            }
            canvas.restore()
        }
        if (labels.isEmpty()) return
        text.color = ViewRenderer.MUTED
        text.textSize = 12f * d * resources.configuration.fontScale.coerceAtMost(1.3f)
        for (i in values.indices) {
            val l = labels.getOrNull(i) ?: continue
            canvas.drawText(l, slot * (i + 0.5f), height - 4f * d, text)
        }
    }

    private fun index(x: Float): Int = (x / slot).toInt().coerceIn(0, values.size - 1)

    @android.annotation.SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (!selects || values.isEmpty()) return false
        if (e.action == MotionEvent.ACTION_UP) {
            val i = index(e.x)
            picked?.invoke(if (i == selection) -1 else i)
        }
        return true
    }

    override fun dispatchHoverEvent(e: MotionEvent): Boolean =
        helper.dispatchHoverEvent(e) || super.dispatchHoverEvent(e)

    private fun pick(i: Int) = picked?.invoke(if (i == selection) -1 else i)

    /** The chart as a whole, then a virtual view per value. */
    private inner class Helper : ExploreByTouchHelper(this@TwilaChart) {
        override fun getVirtualViewAt(x: Float, y: Float): Int =
            if (values.isEmpty()) INVALID_ID else index(x)

        override fun getVisibleVirtualViews(ids: MutableList<Int>) {
            ids.addAll(values.indices)
        }

        override fun onPopulateNodeForHost(info: AccessibilityNodeInfoCompat) {
            val n = values.size
            val what = if (style == "bar") (if (n == 1) "bar" else "bars") else (if (n == 1) "point" else "points")
            val sum = if (n == 0) "no values"
            else "$n $what, lowest ${spokenNumber(values.min())}, highest ${spokenNumber(values.max())}"
            info.contentDescription = "${says ?: "Chart"}, $sum"
            hint?.let { info.hintText = it }
        }

        // ExploreByTouchHelper works out screen bounds from these.
        @Suppress("DEPRECATION")
        override fun onPopulateNodeForVirtualView(id: Int, info: AccessibilityNodeInfoCompat) {
            val label = labels.getOrNull(id) ?: (id + 1).toString()
            info.contentDescription = "$label, ${spokenNumber(values.getOrNull(id) ?: 0.0)}"
            val r = if (style == "bar") RectF(slot * id, 0f, slot * (id + 1), height.toFloat()) else mark(id).let {
                RectF(slot * id, it.centerY() - 22f * d, slot * (id + 1), it.centerY() + 22f * d)
            }
            info.setBoundsInParent(Rect(r.left.toInt(), r.top.toInt(), r.right.toInt(), r.bottom.toInt()))
            info.isSelected = id == selection
            if (selects) {
                info.className = "android.widget.Button"
                info.isClickable = true
                info.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
            }
        }

        override fun onPerformActionForVirtualView(id: Int, action: Int, args: Bundle?): Boolean {
            if (action != AccessibilityNodeInfo.ACTION_CLICK || !selects) return false
            pick(id)
            return true
        }
    }
}

/** `Progress(value, style:, label:)`: the platform's bar, or a ring that
 *  fills clockwise from the top with its label in the middle. */
internal class TwilaProgress(context: Context) : FrameLayout(context) {
    var value = 0.0
        set(v) { field = v; update() }
    var ring = false
        set(v) { if (v != field) { field = v; update() } }
    var label: String? = null
        set(v) { field = v; update() }
    var says: String? = null
        set(v) { field = v; update() }
    var tint = ViewRenderer.PRIMARY
        set(v) { field = v; update() }

    private val d = resources.displayMetrics.density
    private val bar = ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal).apply {
        max = 1000
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }
    private val words = TextView(context).apply {
        gravity = android.view.Gravity.CENTER
        maxLines = 2
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        typeface = android.graphics.Typeface.DEFAULT_BOLD
    }
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
    }
    private val grow = GrowIn(this) { invalidate() }

    init {
        setWillNotDraw(false)
        addView(bar, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, android.view.Gravity.CENTER_VERTICAL))
        addView(words, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = "android.widget.ProgressBar"
                info.rangeInfo = AccessibilityNodeInfoCompat.RangeInfoCompat.obtain(
                    AccessibilityNodeInfoCompat.RangeInfoCompat.RANGE_TYPE_PERCENT, 0f, 100f,
                    (value.coerceIn(0.0, 1.0) * 100).toFloat(),
                )
            }
        })
        update()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (ring) grow.run()
    }

    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) {
        super.onSizeChanged(w, h, ow, oh)
        val side = minOf(w, h) / d
        words.setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, maxOf(11f, side * 0.12f))
        val pad = (minOf(w, h) * 0.2f).toInt()
        words.setPadding(pad, pad, pad, pad)
    }

    private fun update() {
        val x = value.coerceIn(0.0, 1.0)
        bar.progress = (x * 1000).toInt()
        bar.progressTintList = android.content.res.ColorStateList.valueOf(tint)
        bar.visibility = if (ring) GONE else VISIBLE
        words.visibility = if (ring) VISIBLE else GONE
        val pct = "${Math.round(x * 100)}%"
        words.text = label ?: pct
        words.setTextColor(ViewRenderer.INK)
        contentDescription = says ?: label
        ViewCompat.setStateDescription(this, pct)
        if (ring && isAttachedToWindow) grow.run()
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        if (!ring) return
        val side = minOf(width, height).toFloat()
        val thick = maxOf(4f * d, side * 0.08f)
        paint.strokeWidth = thick
        val r = RectF(
            (width - side) / 2 + thick / 2, (height - side) / 2 + thick / 2,
            (width + side) / 2 - thick / 2, (height + side) / 2 - thick / 2,
        )
        paint.color = ViewRenderer.LINE
        canvas.drawArc(r, 0f, 360f, false, paint)
        paint.color = tint
        val sweep = 360f * value.coerceIn(0.0, 1.0).toFloat() * grow.value
        if (sweep > 0f) canvas.drawArc(r, -90f, sweep, false, paint)
    }
}

/** `Path(points)`: the line the runtime worked out, as SVG commands (`M`,
 *  `L`, `Q` and `Z`, between spaces). Touches go through it. */
internal class TwilaPath(context: Context) : View(context) {
    private val d = resources.displayMetrics.density
    private val path = Path()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 2f * d
    }
    private val inside = Paint(Paint.ANTI_ALIAS_FLAG)
    var tint: Int = ViewRenderer.INK
        set(v) { field = v; invalidate() }
    var fill: Int? = null
        set(v) { field = v; invalidate() }
    var thickness = 2f
        set(v) { field = v; line.strokeWidth = v * d; invalidate() }
    var commands = ""
        set(v) { if (v != field) { field = v; read(v); invalidate() } }

    private fun read(s: String) {
        path.rewind()
        val w = s.split(' ')
        var i = 0
        fun n() = (w.getOrNull(i++)?.toFloatOrNull() ?: 0f) * d
        while (i < w.size) when (w[i++]) {
            "M" -> path.moveTo(n(), n())
            "L" -> path.lineTo(n(), n())
            "Q" -> path.quadTo(n(), n(), n(), n())
            "Z" -> path.close()
        }
    }

    override fun onDraw(canvas: Canvas) {
        fill?.let { inside.color = it; canvas.drawPath(path, inside) }
        line.color = tint
        canvas.drawPath(path, line)
    }
}

/** A box's look, with what `GradientDrawable` can't do at once: `shadow:`
 *  under it, as deep as iOS draws it, without changing which view is on
 *  top (as elevation would). */
internal class BoxDrawable(
    private val density: Float,
    private val depth: Float,
    private val opaque: Boolean,
) : GradientDrawable() {
    private val shade = Paint(Paint.ANTI_ALIAS_FLAG)
    private val r = RectF()

    override fun draw(canvas: Canvas) {
        if (depth > 0f && opaque) {
            r.set(bounds)
            val y = depth * density
            // The blur reaches twice its sigma, as a layer's shadowRadius.
            shade.color = android.graphics.Color.BLACK
            shade.setShadowLayer(y * 3f, 0f, y, android.graphics.Color.argb(38, 0, 0, 0))
            canvas.save()
            // Only the shadow: the box is drawn over it.
            hole.rewind()
            hole.addRoundRect(r, cornerRadius, cornerRadius, Path.Direction.CW)
            if (android.os.Build.VERSION.SDK_INT >= 26) canvas.clipOutPath(hole)
            else @Suppress("DEPRECATION") canvas.clipPath(hole, android.graphics.Region.Op.DIFFERENCE)
            canvas.drawRoundRect(r, cornerRadius, cornerRadius, shade)
            canvas.restore()
        }
        super.draw(canvas)
    }

    private val hole = Path()
}

/** `QRCode(value)`: the runtime's modules (a line per row, `1` dark, the
 *  quiet zone included), each a whole number of pixels so scanners read
 *  crisp edges. The view's background shows round it. */
internal class TwilaQR(context: Context) : View(context) {
    var modules = ""
        set(v) { if (v != field) { field = v; rows = v.split('\n').filter { it.isNotEmpty() }; invalidate() } }
    var tint = 0xFF000000.toInt()
        set(v) { field = v; invalidate() }
    private var rows: List<String> = emptyList()
    private val paint = Paint().apply { isAntiAlias = false }

    init {
        contentDescription = "QR code"
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    override fun onDraw(canvas: Canvas) {
        val n = rows.size
        if (n == 0) return
        val cell = maxOf(1, minOf(width, height) / n)
        val ox = (width - cell * n) / 2
        val oy = (height - cell * n) / 2
        paint.color = tint
        rows.forEachIndexed { y, row ->
            row.forEachIndexed { x, m ->
                if (m == '1') {
                    val l = (ox + x * cell).toFloat()
                    val t = (oy + y * cell).toFloat()
                    canvas.drawRect(l, t, l + cell, t + cell, paint)
                }
            }
        }
    }
}
