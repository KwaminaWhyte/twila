package dev.kente

import android.content.Context
import android.view.View
import android.view.ViewGroup

/**
 * A view group that puts each child exactly where Rust's layout said
 * (`Frame` ops, in dp, relative to this box). It does no layout of its own.
 */
open class KenteBox(context: Context) : ViewGroup(context) {
    class Params : ViewGroup.LayoutParams(0, 0) {
        var x = 0
        var y = 0
    }

    override fun generateDefaultLayoutParams() = Params()
    override fun checkLayoutParams(p: ViewGroup.LayoutParams?) = p is Params
    override fun generateLayoutParams(p: ViewGroup.LayoutParams?) = Params()

    /** Height of the content: the lowest child's bottom. */
    var contentHeight = 0
        private set

    /** Width of the content: the rightmost child's edge (a sideways scroll). */
    var contentWidth = 0
        private set

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        contentHeight = 0
        contentWidth = 0
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            val p = c.layoutParams as? Params ?: continue
            c.measure(
                MeasureSpec.makeMeasureSpec(p.width.coerceAtLeast(0), MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(p.height.coerceAtLeast(0), MeasureSpec.EXACTLY),
            )
            contentHeight = maxOf(contentHeight, p.y + p.height)
            contentWidth = maxOf(contentWidth, p.x + p.width)
        }
        val w = when (MeasureSpec.getMode(widthMeasureSpec)) {
            MeasureSpec.UNSPECIFIED -> contentWidth
            else -> MeasureSpec.getSize(widthMeasureSpec)
        }
        val h = when (MeasureSpec.getMode(heightMeasureSpec)) {
            MeasureSpec.UNSPECIFIED -> contentHeight
            else -> MeasureSpec.getSize(heightMeasureSpec)
        }
        setMeasuredDimension(w, h)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            val p = c.layoutParams as? Params ?: continue
            c.layout(p.x, p.y, p.x + p.width, p.y + p.height)
        }
    }

    override fun shouldDelayChildPressedState() = false
}

/** Place [v] at a frame given in dp. */
internal fun place(v: View, x: Float, y: Float, w: Float, h: Float, density: Float) {
    val p = (v.layoutParams as? KenteBox.Params) ?: KenteBox.Params()
    p.x = Math.round(x * density)
    p.y = Math.round(y * density)
    p.width = Math.round(w * density)
    p.height = Math.round(h * density)
    v.layoutParams = p
}
