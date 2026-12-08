package dev.twila

import android.content.res.Resources
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import kotlin.math.ceil

/**
 * Measures text the way [android.widget.TextView] draws it (ADR-008).
 * Rust calls [measure] only for text it hasn't measured before.
 */
object TextMeasurer {
    private val paint = TextPaint(TextPaint.ANTI_ALIAS_FLAG)

    /** Size in dp, packed: width's float bits high, height's low. */
    @JvmStatic
    fun measure(text: String, font: Float, bold: Boolean, family: String, maxWidth: Float): Long {
        // As `setTextSize(SP)` draws it: the phone's text size setting,
        // non-linear for large text on Android 14 and later.
        val metrics = Resources.getSystem().displayMetrics
        val density = metrics.density
        paint.textSize = android.util.TypedValue.applyDimension(
            android.util.TypedValue.COMPLEX_UNIT_SP, font, metrics)
        if (family.isNotEmpty()) {
            // As the view draws it: the file's one face, made bold.
            paint.typeface = face(family, false, false)
            paint.isFakeBoldText = bold
        } else {
            paint.typeface = if (bold) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            paint.isFakeBoldText = false
        }
        val limit = if (maxWidth > 0f) (maxWidth * density).toInt() else Int.MAX_VALUE / 2
        val natural = ceil(Layout.getDesiredWidth(text, paint)).toInt()
        val width = maxOf(1, minOf(natural, limit))
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, paint, width)
            .setIncludePad(true)
            .build()
        var widest = 0f
        for (i in 0 until layout.lineCount) widest = maxOf(widest, layout.getLineWidth(i))
        // One spare pixel: TextView wraps text that is a fraction too wide.
        val w = (ceil(widest) + 1f) / density
        val h = layout.height / density
        return (java.lang.Float.floatToRawIntBits(w).toLong() shl 32) or
            (java.lang.Float.floatToRawIntBits(h).toLong() and 0xffffffffL)
    }

    /** The typeface [measure] assumed for this size, for views to match. */
    fun typeface(font: Float): Typeface = if (font >= 18f) Typeface.DEFAULT_BOLD else Typeface.DEFAULT

    private val own = HashMap<String, Typeface>()

    /**
     * A font of the app's own: `family` is a file in its `assets` folder
     * (`Fraunces` is `Fraunces.ttf` or `.otf`); the system's if it has none.
     */
    fun face(family: String, bold: Boolean, italic: Boolean): Typeface {
        // Not kept when missing: in dev the file may come with the next sync.
        val base = own[family] ?: load(family)?.also { own[family] = it } ?: Typeface.DEFAULT
        val style = when {
            bold && italic -> Typeface.BOLD_ITALIC
            bold -> Typeface.BOLD
            italic -> Typeface.ITALIC
            else -> Typeface.NORMAL
        }
        return if (style == Typeface.NORMAL) base else Typeface.create(base, style)
    }

    private fun load(family: String): Typeface? {
        val dir = TwilaBridge.assetsDir ?: return null
        for (ext in listOf("ttf", "otf")) {
            val f = java.io.File(dir, "$family.$ext")
            if (f.isFile) try { return Typeface.createFromFile(f) } catch (_: RuntimeException) {}
        }
        return null
    }

    /** A theme's text token: bold for `semibold` and `bold`, as measured. */
    fun typeface(bold: Boolean, italic: Boolean): Typeface = Typeface.create(
        Typeface.DEFAULT,
        when {
            bold && italic -> Typeface.BOLD_ITALIC
            bold -> Typeface.BOLD
            italic -> Typeface.ITALIC
            else -> Typeface.NORMAL
        },
    )
}
