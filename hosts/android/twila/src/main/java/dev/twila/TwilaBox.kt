package dev.twila

import android.content.Context
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup

/**
 * A view group that puts each child exactly where Rust's layout said
 * (`Frame` ops, in dp, relative to this box). It does no layout of its own.
 */
open class TwilaBox(context: Context) : ViewGroup(context) {
    init {
        // What's moved past its box still shows (a turned page, a shadow),
        // as on iOS; `radius:` cuts it, with an outline.
        clipChildren = false
    }

    class Params : ViewGroup.LayoutParams(0, 0) {
        var x = 0
        var y = 0

        /** How far `bleed:` takes it past what layout gave. */
        var bledTop = 0
        var bledBottom = 0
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

    /**
     * A presented screen's drag (a modal or sheet): a vertical drag that
     * starts in its top 64 dp. Called with how far it moved (px, down is
     * positive) and, when the finger lifts, its speed (px/s); `done` then.
     */
    var drag: ((dy: Float, vy: Float, done: Boolean) -> Unit)? = null
    private var startY = -1f
    private var dragging = false
    private var tracker: VelocityTracker? = null
    private val slop = ViewConfiguration.get(context).scaledTouchSlop

    private fun near(ev: MotionEvent) = ev.y < 64 * resources.displayMetrics.density

    override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
        if (drag == null) return false
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                startY = if (near(ev)) ev.rawY else -1f
                dragging = false
                tracker?.recycle()
                tracker = VelocityTracker.obtain().also { it.addMovement(ev) }
            }
            MotionEvent.ACTION_MOVE -> if (startY >= 0 && Math.abs(ev.rawY - startY) > slop) {
                dragging = true
                return true
            }
        }
        return false
    }

    override fun onTouchEvent(ev: MotionEvent): Boolean {
        val d = drag ?: return super.onTouchEvent(ev)
        if (ev.actionMasked == MotionEvent.ACTION_DOWN && near(ev)) {
            // Nothing under the finger took it: the drag can start here.
            startY = ev.rawY
            tracker?.recycle()
            tracker = VelocityTracker.obtain().also { it.addMovement(ev) }
            return true
        }
        if (startY < 0) return super.onTouchEvent(ev)
        tracker?.addMovement(ev)
        when (ev.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                if (dragging || Math.abs(ev.rawY - startY) > slop) {
                    dragging = true
                    d(ev.rawY - startY, 0f, false)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                tracker?.computeCurrentVelocity(1000)
                if (dragging) d(ev.rawY - startY, tracker?.yVelocity ?: 0f, true)
                dragging = false
                startY = -1f
                tracker?.recycle()
                tracker = null
            }
        }
        return true
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            val p = c.layoutParams as? Params ?: continue
            c.layout(p.x, p.y, p.x + p.width, p.y + p.height)
            // Size its background now. Android does it while drawing, and a
            // drawable that had other bounds then invalidates the view in
            // the middle of the draw: a second, identical frame each time a
            // view with a background changes size (a recycled chat bubble).
            c.background?.let { bg ->
                val r = bg.bounds
                if (r.left != 0 || r.top != 0 || r.right != p.width || r.bottom != p.height) {
                    bg.setBounds(0, 0, p.width, p.height)
                }
            }
        }
    }

    override fun shouldDelayChildPressedState() = false
}

/** Place [v] at a frame given in dp. */
internal fun place(v: View, x: Float, y: Float, w: Float, h: Float, density: Float) {
    val p = (v.layoutParams as? TwilaBox.Params) ?: TwilaBox.Params()
    p.x = Math.round(x * density)
    p.y = Math.round(y * density)
    p.width = Math.round(w * density)
    p.height = Math.round(h * density)
    p.bledTop = 0
    p.bledBottom = 0
    v.layoutParams = p
}
