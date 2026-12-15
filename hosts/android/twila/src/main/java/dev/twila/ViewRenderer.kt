package dev.twila

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import androidx.core.graphics.ColorUtils
import android.text.Editable
import android.text.TextWatcher
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.CompoundButton
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Applies mount ops from Rust to real Android views: one buffer per event
 * or frame, decoded and applied in place. Views go where `Frame` ops say.
 */
class ViewRenderer(private val context: Context, private val host: FrameLayout) {
    private val density = context.resources.displayMetrics.density

    private class Node(val id: Int, val kind: String, val view: View, val slot: ViewGroup?) {
        val children = ArrayList<Int>()
        var parent = 0
        val props = HashMap<String, Any>()
        /** Set while we change the view, so its listener doesn't echo back. */
        var updating = false
        /** An expandable sheet the person dragged up to full height. */
        var expanded = false
        var title: TextView? = null
        var subtitle: TextView? = null
        /** A `Screen`'s up arrow: shown on a screen deeper than the first. */
        var back: View? = null
        var message: TextView? = null
        /** A `Screen`'s `leading:`/`trailing:` rows: over the content, not in it. */
        var bars: TwilaBox? = null
        /** `Tabs`: the bar and which tab shows (the host's own state). */
        var bar: LinearLayout? = null
        var selected = 0
        /** `Sheet`, `Alert`: the dialog while it shows. */
        var dialog: android.app.Dialog? = null
        /** A native view's arguments (`+Stars`, ADR-017). */
        var native: TwilaProps? = null
        /** `List`: the RecyclerView inside its pull-to-refresh frame. */
        var list: androidx.recyclerview.widget.RecyclerView? = null
        /** `Picker(style: .segmented)`: its buttons. */
        var segments: LinearLayout? = null
    }

    private val nodes = HashMap<Int, Node>()
    /** The navigation stack: the root `App`'s children, bottom first, as
     *  last shown. The runtime keeps them all mounted; the top one shows. */
    private var rootId = 0
    private var stack: List<Int> = emptyList()
    private val changedLists = LinkedHashSet<Node>()

    /** Ops applied, for budgets. */
    var applied = 0L
        private set

    /** Rows bound and the time it took, for budgets. */
    var binds = 0L
    var bindNanos = 0L
    /** Main-thread time of each event and row bind (call plus apply), in ns. */
    val timings = LongArray(4096)
    var timed = 0
        private set

    /** Main-thread CPU time per event: what the work costs, without the
     *  time the thread spent waiting for a busy CPU. */
    private val cpuTimings = LongArray(4096)
    private var cpuTimed = 0

    fun recordCpu(nanos: Long) {
        cpuTimings[cpuTimed % cpuTimings.size] = nanos
        cpuTimed++
    }

    fun cpuReport(): String {
        val n = minOf(cpuTimed, cpuTimings.size)
        if (n == 0) return "no events"
        val s = cpuTimings.copyOf(n).sorted()
        fun ms(i: Int) = "%.2f".format(s[i.coerceIn(0, n - 1)] / 1e6)
        return "n=$n, p50=${ms(n / 2)} ms, p95=${ms(n * 95 / 100)} ms, max=${ms(n - 1)} ms"
    }

    fun record(nanos: Long) {
        timings[timed % timings.size] = nanos
        timed++
    }

    /** "n=…, p50=… ms, p95=… ms, max=… ms" over the recorded calls. */
    fun timingReport(): String {
        val n = minOf(timed, timings.size)
        if (n == 0) return "no calls"
        val s = timings.copyOf(n).sorted()
        fun ms(i: Int) = "%.2f".format(s[i.coerceIn(0, n - 1)] / 1e6)
        return "n=$n, p50=${ms(n / 2)} ms, p95=${ms(n * 95 / 100)} ms, max=${ms(n - 1)} ms"
    }

    fun viewOf(id: Int): View? = nodes[id]?.view

    /** Done once, before the next ops: the app's colors changed. */
    var beforeNext: (() -> Unit)? = null

    fun apply(buffer: ByteBuffer?, start: Int = 0) {
        val b = owned(buffer) ?: return
        beforeNext?.let { beforeNext = null; it() }
        // In a Perfetto or systrace capture: each op buffer and its size.
        android.os.Trace.beginSection(if (traced()) "Twila apply ${b.limit() - start} bytes" else "Twila apply")
        try {
            applyOps(b, start)
        } finally {
            android.os.Trace.endSection()
        }
    }

    private fun traced() = android.os.Build.VERSION.SDK_INT >= 29 && android.os.Trace.isEnabled()

    private fun applyOps(b: ByteBuffer, start: Int) {
        b.order(ByteOrder.LITTLE_ENDIAN)
        b.position(start)
        if (b.remaining() < 2 || b.get() != 'K'.code.toByte()) return
        val version = b.get().toInt()
        check(version == 3) { "op buffer version $version, but this host reads 3" }
        animated = false
        // `animate { }`: the whole update animates. Views that move or
        // resize slide there; new ones fade in.
        if (b.remaining() > 0 && b.get(b.position()) == 9.toByte()) {
            b.get()
            val curve = str(b)
            val duration = b.float
            val motion = android.provider.Settings.Global.getFloat(
                context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
            )
            if (motion > 0f) {
                val t = android.transition.TransitionSet()
                    .addTransition(android.transition.ChangeBounds())
                    .addTransition(android.transition.Fade(android.transition.Fade.IN))
                    .addTransition(android.transition.ChangeTransform())
                t.duration = if (duration > 0f) (duration * 1000).toLong() else when (curve) {
                    "spring" -> 500L
                    "bouncy" -> 600L
                    "quick" -> 200L
                    else -> 350L
                }
                t.interpolator = when (curve) {
                    "bouncy" -> android.view.animation.OvershootInterpolator(1.2f)
                    "spring" -> android.view.animation.DecelerateInterpolator(1.6f)
                    "quick" -> android.view.animation.DecelerateInterpolator()
                    else -> android.view.animation.AccelerateDecelerateInterpolator()
                }
                animated = true
                t.addListener(object : android.transition.Transition.TransitionListener {
                    override fun onTransitionEnd(transition: android.transition.Transition) {
                        // Unless a later one has taken over.
                        if (slide !== t) return
                        sliding.clear()
                        slide = null
                        landed()
                    }
                    override fun onTransitionStart(transition: android.transition.Transition) {}
                    override fun onTransitionCancel(transition: android.transition.Transition) {}
                    override fun onTransitionPause(transition: android.transition.Transition) {}
                    override fun onTransitionResume(transition: android.transition.Transition) {}
                })
                val cut = slide != null
                slide = t
                android.transition.TransitionManager.beginDelayedTransition(host, t)
                if (cut) landed()
            }
        }
        while (b.hasRemaining()) {
            applied++
            when (b.get().toInt()) {
                1 -> create(b.int, str(b))
                2 -> {
                    val id = b.int
                    val name = str(b)
                    val value: Any = when (b.get().toInt()) {
                        1 -> str(b)
                        2 -> b.double
                        3 -> b.get().toInt() != 0
                        4 -> Col(str(b))
                        5 -> Tok(str(b))
                        6 -> Pair(b.double, b.double)
                        else -> error("bad prop tag")
                    }
                    nodes[id]?.let { set(it, name, value) }
                }
                3 -> {
                    val id = b.int
                    val name = str(b)
                    nodes[id]?.let { it.props.remove(name); set(it, name, null) }
                }
                4 -> insert(b.int, b.int, b.int)
                5 -> remove(b.int, b.int)
                6 -> move(b.int, b.int, b.int)
                7 -> root(b.int)
                // Only first in a buffer means anything (above).
                9 -> { str(b); b.float }
                8 -> {
                    val id = b.int
                    val x = b.float
                    val y = b.float
                    val w = b.float
                    val h = b.float
                    nodes[id]?.let { n ->
                        // The message fills the banner above its children,
                        // whose frames start below the space layout made for it.
                        if (n.kind == "Banner") n.message?.let { place(it, 14f, 12f, w - 28f, h - 24f, density) }
                        if (n.kind == "Sheet") {
                            // Laid out on its own; the dialog holds it.
                            n.view.layoutParams = FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, dp(h))
                        } else if (n.parent != 0) {
                            place(n.view, x, y, w, h, density)
                            if (n.props["bleed"] == true) bleeding.add(id)
                            if (n.kind == "Image") (n.props["source"] as? String)?.let { loadImage(n, it, w) }
                        } else if (n.kind == "Cell") {
                            // A list row: the RecyclerView gives it its width.
                            n.view.layoutParams = FrameLayout.LayoutParams(
                                FrameLayout.LayoutParams.MATCH_PARENT, dp(h),
                            )
                        }
                    }
                }
                else -> error("bad op tag")
            }
        }
        bleedOut()
        // Lists change once all their properties are in.
        if (changedLists.isNotEmpty()) {
            for (n in changedLists) {
                val rv = n.list ?: continue
                (rv.adapter as TwilaListAdapter).update(
                    rv,
                    ((n.props["count"] as? Double) ?: 0.0).toInt(),
                    n.props["head"] as? String,
                    n.props["sections"] as? String ?: "",
                )
                (rv.adapter as TwilaListAdapter).seek(rv)
            }
            changedLists.clear()
        }
        settleStack()
        statusBar()
        showConfirm()
    }

    /** A slide holds its views' layout while it runs. One that another cut
     *  short leaves them part of the way there, and nothing lays them out
     *  again: whatever isn't where its frame says is. */
    private fun landed() {
        for (n in nodes.values) {
            val v = n.view
            val p = v.layoutParams as? TwilaBox.Params ?: continue
            if (v.left != p.x || v.top != p.y || v.width != p.width || v.height != p.height) v.requestLayout()
        }
    }

    /** Views with `bleed:`, placed at least once, and the room the phone's
     *  bars take, in pixels. */
    private val bleeding = LinkedHashSet<Int>()
    private var edgeTop = 0
    private var edgeBottom = 0

    fun edges(top: Int, bottom: Int) {
        if (top == edgeTop && bottom == edgeBottom) return
        edgeTop = top
        edgeBottom = bottom
        bleedOut()
    }

    /** `bleed: true`: a view that reaches the top or bottom of its screen
     *  runs on under the phone's bars. The layout doesn't know: what
     *  scrolls in it keeps clear of them with padding. */
    private fun bleedOut() {
        val ids = bleeding.iterator()
        while (ids.hasNext()) {
            val n = nodes[ids.next()]
            if (n == null || n.props["bleed"] != true) { ids.remove(); continue }
            val p = n.view.layoutParams as? TwilaBox.Params ?: continue
            // What layout gave it, from its screen's top.
            val y = p.y + p.bledTop
            val h = p.height - p.bledTop - p.bledBottom
            var at = y
            var up = n.view.parent as? ViewGroup
            while (up != null && up.tag != SCREEN_TAG) {
                (up.layoutParams as? TwilaBox.Params)?.let { at += it.y + it.bledTop }
                up = up.parent as? ViewGroup
            }
            val screen = up ?: continue
            val tall = (screen.layoutParams as? TwilaBox.Params)?.height ?: host.height
            val top = if (at <= 1) edgeTop else 0
            val bottom = if (at + h >= tall - 2) edgeBottom else 0
            // What holds it lets it out.
            up = n.view.parent as? ViewGroup
            while (up != null && up.id != android.R.id.content) {
                up.clipChildren = false
                up.clipToPadding = false
                up = up.parent as? ViewGroup
            }
            if (top == p.bledTop && bottom == p.bledBottom) continue
            p.y = y - top
            p.height = h + top + bottom
            p.bledTop = top
            p.bledBottom = bottom
            (n.view as? TwilaCamera)?.hide(top, bottom)
            val scroll = n.list ?: if (n.kind == "Scroll") (n.view as? ViewGroup)?.getChildAt(0) as? ViewGroup else null
            scroll?.apply {
                clipToPadding = false
                if (n.list == null) setPadding(paddingLeft, top, paddingRight, bottom)
            }
            if (n.list != null) padList(n)
            n.view.requestLayout()
        }
    }

    /** The camera or a dark view runs under the status bar: its icons go
     *  light to show on it. */
    var onDarkTop: ((Boolean) -> Unit)? = null
    private var darkTop = false

    private fun statusBar() {
        val screen = stack.lastOrNull()?.let { nodes[it]?.view }
        val dark = bleeding.any { id ->
            val n = nodes[id] ?: return@any false
            if (((n.view.layoutParams as? TwilaBox.Params)?.bledTop ?: 0) == 0) return@any false
            var up: View? = n.view
            while (up != null && up !== screen) up = up.parent as? View
            if (up == null) return@any false
            val c = color(n.props["background"])
            n.view is TwilaCamera || (c != null && android.graphics.Color.alpha(c) > 128 && android.graphics.Color.luminance(c) < 0.15f)
        }
        if (dark == darkTop) return
        darkTop = dark
        onDarkTop?.invoke(dark)
    }

    /** A list's `padding:`, and what `bleed:` adds: rows scroll through it. */
    private fun padList(n: Node) {
        val rv = n.list ?: return
        val p = dp(((n.props["padding"] as? Double) ?: 0.0).toFloat())
        val over = n.view.layoutParams as? TwilaBox.Params
        val top = !rv.canScrollVertically(-1)
        rv.clipToPadding = false
        rv.setPadding(p, p + (over?.bledTop ?: 0), p, p + (over?.bledBottom ?: 0))
        if (top && (rv.adapter as? TwilaListAdapter)?.at == null) rv.scrollToPosition(0)
    }

    /** The leave guard's question (`Screen(confirmLeave:)`), or `confirm(...)`'s,
     *  as a dialog: its first button goes back (says yes), anything else stays. */
    private fun showConfirm() {
        val app = nodes[rootId] ?: return
        for (id in app.children) {
            val n = nodes[id] ?: continue
            if (n.kind != "Confirm" || n.dialog != null) continue
            val buttons = n.children.mapNotNull { nodes[it] }
            val go = buttons.firstOrNull { (it.props["style"] as? Tok)?.name != "cancel" }
            val stay = buttons.firstOrNull { it !== go }
            val b = android.app.AlertDialog.Builder(context, dialogTheme())
                .setTitle(n.props["title"] as? String ?: "")
            go?.let { g -> b.setPositiveButton(g.props["label"] as? String ?: "") { _, _ -> n.dialog = null; send { TwilaNative.tap(g.id) } } }
            stay?.let { k -> b.setNegativeButton(k.props["label"] as? String ?: "") { _, _ -> n.dialog = null; send { TwilaNative.tap(k.id) } } }
            val d = b.create()
            // Back or a tap outside: stay.
            d.setOnDismissListener { if (n.dialog === d) { n.dialog = null; stay?.let { k -> send { TwilaNative.tap(k.id) } } } }
            n.dialog = d
            d.show()
            if ((go?.props?.get("style") as? Tok)?.name == "destructive") {
                d.getButton(android.app.AlertDialog.BUTTON_POSITIVE)?.setTextColor(DANGER)
            }
        }
    }

    /** How a stack screen came on: its presentation (`push`, `modal`,
     *  `fullScreen`, `sheet`) and its transition, the platform's for that
     *  presentation unless it says otherwise. */
    private fun style(n: Node): Pair<String, String> {
        val present = (n.props["presentation"] as? Tok)?.name ?: "push"
        var move = (n.props["transition"] as? Tok)?.name ?: "platform"
        if (move == "platform") move = if (present == "push") "slide" else "slideUp"
        return present to move
    }

    /** Views listening for a long press to show their `menu:`. */
    private val menus = mutableSetOf<Int>()
    /** The update being applied is an `animate { }`. */
    private var animated = false
    /** Views the running `animate { }` moves by `offset:`, `rotation:` or `scale:`. */
    private val sliding = mutableSetOf<Int>()
    private var slide: android.transition.Transition? = null
    /** Views whose component hears gestures (`listen`). */
    private val listening: MutableSet<View> = java.util.Collections.newSetFromMap(java.util.WeakHashMap())

    /** A view's `menu:` as a popup by it: its buttons, a destructive one in red. */
    private fun showMenu(p: Node): Boolean {
        val m = p.children.mapNotNull { nodes[it] }.firstOrNull { it.kind == "ContextMenu" } ?: return false
        val buttons = mutableListOf<Node>()
        fun add(n: Node) {
            if (n.kind == "Button") buttons.add(n) else n.children.mapNotNull { nodes[it] }.forEach(::add)
        }
        m.children.mapNotNull { nodes[it] }.forEach(::add)
        if (buttons.isEmpty()) return false
        p.view.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
        val popup = android.widget.PopupMenu(context, p.view, android.view.Gravity.END)
        buttons.forEachIndexed { i, b ->
            val label = b.props["label"] as? String ?: ""
            val title: CharSequence = if ((b.props["style"] as? Tok)?.name == "destructive") {
                android.text.SpannableString(label).apply {
                    setSpan(android.text.style.ForegroundColorSpan(DANGER), 0, label.length, 0)
                }
            } else {
                label
            }
            popup.menu.add(0, b.id, i, title).isEnabled = b.props["enabled"] as? Boolean != false
        }
        popup.setOnMenuItemClickListener { item -> send { TwilaNative.tap(item.itemId) }; true }
        popup.show()
        return true
    }

    /** `opacity:`, 1 when not given. */
    private fun opacity(n: Node): Float = ((n.props["opacity"] as? Double) ?: 1.0).toFloat().coerceIn(0f, 1f)

    /** A component tapped as a whole gives under the finger and springs
     *  back (ADR-062). It reads the view's own `scale:` and `opacity:` as it
     *  goes, so a change the tap makes wins. */
    private inner class Press(private val n: Node) {
        private var depth = 0f
        private var run: android.animation.ValueAnimator? = null
        private val start = Runnable { play(1f, 90, android.view.animation.DecelerateInterpolator()) }
        private val wait = 50L
        private var waiting = false
        private var held = false

        fun down() {
            held = true
            waiting = true
            n.view.postDelayed(start, wait)
        }

        fun up(tapped: Boolean) {
            if (!held) return
            held = false
            n.view.removeCallbacks(start)
            // Quicker than the wait is still a press.
            if (waiting && depth == 0f && tapped && run == null) depth = 1f
            waiting = false
            if (depth > 0f || run != null) play(0f, 260, android.view.animation.OvershootInterpolator(2.5f))
        }

        /** Something else moves the view now. */
        fun drop() {
            run?.cancel()
            run = null
            depth = 0f
        }

        private fun play(to: Float, ms: Long, how: android.animation.TimeInterpolator) {
            run?.cancel()
            if (!motion()) { set(to); return }
            run = android.animation.ValueAnimator.ofFloat(depth, to).apply {
                duration = ms
                interpolator = how
                addUpdateListener { set(it.animatedValue as Float) }
                addListener(object : android.animation.AnimatorListenerAdapter() {
                    override fun onAnimationEnd(a: android.animation.Animator) { if (run === a) run = null }
                })
                start()
            }
        }

        private fun set(to: Float) {
            depth = to
            val v = n.view
            val most = dp(8f).toFloat() / maxOf(v.width, v.height, 1)
            val k = ((n.props["scale"] as? Double) ?: 1.0).toFloat() * (if (motion()) 1f - depth * minOf(0.08f, most) else 1f)
            v.scaleX = k
            v.scaleY = k
            v.alpha = opacity(n) * (1f - depth.coerceIn(0f, 1f) * 0.12f)
        }
    }

    private val presses = java.util.WeakHashMap<View, Press>()

    /** `offset:`, `rotation:` (degrees) and `scale:`, around the centre. */
    private fun moved(n: Node) {
        val v = n.view
        presses[v]?.drop()
        if (animated) {
            sliding.add(n.id)
        } else if (n.id in sliding) {
            // Put somewhere at once while it's still sliding (it lands a
            // frame after its time): the slide would have the last word.
            sliding.clear()
            android.transition.TransitionManager.endTransitions(host)
        }
        val at = n.props["offset"] as? Pair<*, *>
        v.translationX = dp(((at?.first as? Double) ?: 0.0).toFloat()).toFloat()
        v.translationY = dp(((at?.second as? Double) ?: 0.0).toFloat()).toFloat()
        v.rotation = ((n.props["rotation"] as? Double) ?: 0.0).toFloat()
        val k = ((n.props["scale"] as? Double) ?: 1.0).toFloat()
        v.scaleX = k
        v.scaleY = k
    }

    /** The gestures a component's `on` handlers hear: one touch listener
     *  that tells taps, holds, flicks, drags and pinches apart. */
    @android.annotation.SuppressLint("ClickableViewAccessibility")
    /** What TalkBack says for it: `says:`, `hint:`, `role:`. A container
     * that `says:` something is one stop; one tapped as a whole is a button
     * that reads the words inside it. */
    private fun accessibility(n: Node) {
        val v = (n.view as? TwilaField)?.edit ?: n.view
        val says = n.props["says"] as? String
        val role = (n.props["role"] as? Tok)?.name
        if (role == "decoration") {
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            return
        }
        // A chart reads its own values; a ring its label and how far.
        if (v is TwilaChart) {
            v.says = says
            v.hint = n.props["hint"] as? String
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            return
        }
        if (v is TwilaProgress) {
            v.says = says
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            return
        }
        if (v is TwilaQR) {
            v.contentDescription = says ?: "QR code"
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            return
        }
        v.importantForAccessibility = if (says != null) View.IMPORTANT_FOR_ACCESSIBILITY_YES else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
        if (says != null) v.contentDescription = says
        else if (n.kind != "Image" && n.kind != "Icon") v.contentDescription = null
        val tappable = (n.props["gestures"] as? String)?.split(' ')?.contains("tap") == true
        if (n.slot != null && (says != null || tappable)) {
            androidx.core.view.ViewCompat.setScreenReaderFocusable(v, true)
        }
        val style = (n.props["style"] as? Tok)?.name
        val heading = role == "header" || n.kind == "SectionHeader" ||
            (n.kind == "Text" && (style == "title" || style == "headline"))
        val hint = n.props["hint"] as? String
        androidx.core.view.ViewCompat.setAccessibilityHeading(v, heading)
        androidx.core.view.ViewCompat.setAccessibilityDelegate(v, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                when {
                    tappable || role == "button" -> info.className = "android.widget.Button"
                    role == "image" -> info.className = "android.widget.ImageView"
                    role == "link" || n.kind == "Link" -> info.roleDescription = "Link"
                }
                if (hint != null) {
                    if (host.isClickable) {
                        // TalkBack says "double-tap to <hint>".
                        info.addAction(androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat(
                            android.view.accessibility.AccessibilityNodeInfo.ACTION_CLICK, hint))
                    } else {
                        info.hintText = hint
                    }
                }
            }
        })
    }

    private fun listen(n: Node, has: Set<String>) {
        val v = n.view
        val id = n.id
        if (has.isEmpty()) {
            v.setOnTouchListener(null)
            v.setOnClickListener(null)
            v.isClickable = false
            listening.remove(v)
            presses.remove(v)?.drop()
            if (n.id in menus) heldByListener(v)
            return
        }
        listening.add(v)
        val d = context.resources.displayMetrics.density
        fun g(kind: Int, a: Float = 0f, b: Float = 0f, c: Float = 0f, e: Float = 0f, f: Float = 0f, h: Float = 0f) =
            send { TwilaNative.gesture(id, kind, a, b, c, e, f, h) }
        // TalkBack's double tap clicks it.
        if ("tap" in has) v.setOnClickListener { send { TwilaNative.tap(id) } }
        val drags = "drag" in has || "dragEnd" in has
        val pinches = "pinch" in has || "pinchEnd" in has
        val turns = "rotate" in has || "rotateEnd" in has
        var dragging = false
        var pinching = false
        val detector = android.view.GestureDetector(context, object : android.view.GestureDetector.SimpleOnGestureListener() {
            override fun onDown(e: android.view.MotionEvent) = true
            override fun onSingleTapUp(e: android.view.MotionEvent): Boolean {
                if ("tap" in has && "doubleTap" !in has) v.performClick()
                return true
            }
            override fun onSingleTapConfirmed(e: android.view.MotionEvent): Boolean {
                if ("tap" in has && "doubleTap" in has) v.performClick()
                return true
            }
            override fun onDoubleTap(e: android.view.MotionEvent): Boolean {
                if ("doubleTap" in has) g(1)
                return true
            }
            override fun onLongPress(e: android.view.MotionEvent) {
                if (dragging || pinching) return
                val on = IntArray(2)
                v.rootView.getLocationOnScreen(on)
                // A `menu:` inside it, or its own.
                val held = menuAt(n, e.rawX - on[0], e.rawY - on[1])
                if (held != null && (held !== n || "longPress" !in has)) {
                    v.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
                    showMenu(held)
                } else if ("longPress" in has) {
                    v.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
                    g(2)
                }
            }
            override fun onFling(e1: android.view.MotionEvent?, e2: android.view.MotionEvent, vx: Float, vy: Float): Boolean {
                // With a drag, the swipe comes after its end (below), as on iOS.
                if ("swipe" in has && !drags && !pinching && maxOf(kotlin.math.abs(vx), kotlin.math.abs(vy)) / d > 600f) {
                    g(3, vx / d, vy / d)
                }
                return true
            }
        })
        var scale = 1f
        val pinch = android.view.ScaleGestureDetector(context, object : android.view.ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScaleBegin(s: android.view.ScaleGestureDetector): Boolean {
                pinching = true
                scale = 1f
                return pinches
            }
            override fun onScale(s: android.view.ScaleGestureDetector): Boolean {
                scale *= s.scaleFactor
                if ("pinch" in has) g(6, scale)
                return true
            }
            override fun onScaleEnd(s: android.view.ScaleGestureDetector) {
                if ("pinchEnd" in has) g(7, scale)
            }
        })
        // Two fingers turning: how far, in degrees, since they went down.
        var turned = 0f
        var last = Float.NaN
        var turnedAt = 0L
        var spin = 0f
        var turning = false
        fun turn(e: android.view.MotionEvent) {
            val two = e.pointerCount >= 2
            val angle = if (!two) 0f else Math.toDegrees(
                kotlin.math.atan2((e.getY(1) - e.getY(0)).toDouble(), (e.getX(1) - e.getX(0)).toDouble()),
            ).toFloat()
            when (e.actionMasked) {
                android.view.MotionEvent.ACTION_POINTER_DOWN -> if (e.pointerCount == 2) {
                    turned = 0f
                    spin = 0f
                    last = angle
                    turnedAt = e.eventTime
                    turning = false
                }
                android.view.MotionEvent.ACTION_MOVE -> if (two && !last.isNaN()) {
                    // The short way round, past half a turn too.
                    val step = ((angle - last + 540f) % 360f) - 180f
                    last = angle
                    turned += step
                    spin = step * 1000f / (e.eventTime - turnedAt).coerceAtLeast(1)
                    turnedAt = e.eventTime
                    if (kotlin.math.abs(turned) > 2f) { turning = true; pinching = true }
                    if (turning && "rotate" in has) g(8, turned, spin)
                }
                android.view.MotionEvent.ACTION_POINTER_UP, android.view.MotionEvent.ACTION_CANCEL -> {
                    // A finger is left: that's the end of it.
                    if (turning && "rotateEnd" in has) g(9, turned, spin)
                    turning = false
                    last = Float.NaN
                }
            }
        }
        val slop = android.view.ViewConfiguration.get(context).scaledTouchSlop
        var x0 = 0f
        var y0 = 0f
        var tracker: android.view.VelocityTracker? = null
        val press = if ("tap" in has) Press(n).also { presses[v] = it } else null
        var downX = 0f
        var downY = 0f
        v.setOnTouchListener { _, e ->
            if (e.actionMasked == android.view.MotionEvent.ACTION_DOWN) pinching = false
            when (e.actionMasked) {
                android.view.MotionEvent.ACTION_DOWN -> { downX = e.rawX; downY = e.rawY; press?.down() }
                android.view.MotionEvent.ACTION_MOVE ->
                    if (kotlin.math.hypot(e.rawX - downX, e.rawY - downY) > slop) press?.up(false)
                android.view.MotionEvent.ACTION_UP -> press?.up(true)
                android.view.MotionEvent.ACTION_CANCEL -> press?.up(false)
            }
            if (pinches || turns) {
                if (e.actionMasked == android.view.MotionEvent.ACTION_POINTER_DOWN) {
                    v.parent?.requestDisallowInterceptTouchEvent(true)
                }
                // As its parent sees the fingers: the view may be growing or
                // turning under them.
                val still = android.view.MotionEvent.obtain(e)
                still.transform(v.matrix)
                pinch.onTouchEvent(still)
                if (turns) turn(still)
                still.recycle()
            }
            detector.onTouchEvent(e)
            if (drags) {
                when (e.actionMasked) {
                    android.view.MotionEvent.ACTION_DOWN -> {
                        x0 = e.rawX
                        y0 = e.rawY
                        dragging = false
                        tracker?.recycle()
                        tracker = android.view.VelocityTracker.obtain().also { it.addMovement(e) }
                    }
                    android.view.MotionEvent.ACTION_MOVE -> {
                        tracker?.addMovement(e)
                        val dx = e.rawX - x0
                        val dy = e.rawY - y0
                        if (!dragging && !pinching && kotlin.math.hypot(dx, dy) > slop) {
                            dragging = true
                            v.parent?.requestDisallowInterceptTouchEvent(true)
                        }
                        if (dragging && "drag" in has) {
                            tracker?.computeCurrentVelocity(1000)
                            g(4, e.x / d, e.y / d, dx / d, dy / d, (tracker?.xVelocity ?: 0f) / d, (tracker?.yVelocity ?: 0f) / d)
                        }
                    }
                    android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL -> {
                        tracker?.addMovement(e)
                        tracker?.computeCurrentVelocity(1000)
                        val dx = e.rawX - x0
                        val dy = e.rawY - y0
                        var vx = tracker?.xVelocity ?: 0f
                        var vy = tracker?.yVelocity ?: 0f
                        // Too few moves to measure: the whole drag's pace.
                        if (vx == 0f && vy == 0f) {
                            val secs = (e.eventTime - e.downTime).coerceAtLeast(16) / 1000f
                            vx = dx / secs
                            vy = dy / secs
                        }
                        if (dragging && "dragEnd" in has) g(5, e.x / d, e.y / d, dx / d, dy / d, vx / d, vy / d)
                        if (dragging && "swipe" in has && e.actionMasked == android.view.MotionEvent.ACTION_UP &&
                            maxOf(kotlin.math.abs(vx), kotlin.math.abs(vy)) / d > 600f
                        ) {
                            g(3, vx / d, vy / d)
                        }
                        dragging = false
                        tracker?.recycle()
                        tracker = null
                    }
                }
            }
            true
        }
    }

    /** Animations are on (the system's animator scale isn't 0). */
    private fun motion(): Boolean = android.provider.Settings.Global.getFloat(
        context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
    ) > 0f

    /** Where a view with `transition:` comes from and goes to: x, y (px), scale. */
    private fun offsets(t: String): Triple<Float, Float, Float> = when (t) {
        "slide" -> Triple(dp(32f).toFloat(), 0f, 1f)
        "slideUp" -> Triple(0f, dp(24f).toFloat(), 1f)
        "scale" -> Triple(0f, 0f, 0.85f)
        else -> Triple(0f, 0f, 1f)
    }

    private fun offstage(v: View, t: String) {
        val (dx, dy, sc) = offsets(t)
        v.alpha = 0f
        v.translationX = dx
        v.translationY = dy
        v.scaleX = sc
        v.scaleY = sc
    }

    /** How far down an expandable sheet (`Screen(expands: true)`) sits while
     *  it shows its lower part: it's laid out full height (twila-layout:
     *  a sheet is 55% of the screen; a full one starts 12 dp from the top). */
    private fun lift(n: Node): Float {
        if (n.props["expands"] != true) return 0f
        val h = (nodes[rootId]?.slot?.height ?: 0).toFloat()
        return maxOf(0f, h * 0.45f - dp(12f))
    }

    private fun rest(n: Node): Float = if (n.expanded) 0f else lift(n)

    /** The keyboard came: a sheet showing its lower part goes up, or the
     *  keyboard would cover it. */
    fun keyboardUp() {
        val n = stack.lastOrNull()?.let { nodes[it] } ?: return
        if (n.expanded || lift(n) <= 0f) return
        n.expanded = true
        n.view.animate().translationY(0f).setDuration(250)
            .setInterpolator(android.view.animation.DecelerateInterpolator()).start()
    }

    /** The screen asks before the person leaves it (`Screen(confirmLeave:)`). */
    private fun guarded(n: Node): Boolean =
        (n.kind == "Screen" && n.props["confirmLeave"] is String) ||
            n.children.any { c -> nodes[c]?.let { guarded(it) } == true }

    /** Dragging a modal or sheet by its top: down to close, up to expand. */
    private fun dragCard(n: Node, dy: Float, vy: Float, done: Boolean) {
        if (stack.lastOrNull() != n.id) return
        val h = maxOf(n.view.height.toFloat(), 1f)
        val lift = lift(n)
        val y = maxOf(0f, (if (n.expanded) 0f else lift) + dy)
        // Past the half stop, it's on its way out.
        val out = maxOf(0f, y - lift)
        if (!done) {
            n.view.translationY = y
            scrim?.alpha = 1f - out / maxOf(h - lift, 1f)
            return
        }
        val fast = 800 * density
        val settle = { to: Float ->
            n.view.animate().translationY(to).setDuration(250)
                .setInterpolator(android.view.animation.DecelerateInterpolator()).start()
            scrim?.animate()?.alpha(1f)?.setDuration(250)?.start()
        }
        val closing = out > (h - lift) * 0.25f || (vy > fast && !n.expanded)
        when {
            lift > 0f && out == 0f && (y < lift / 2 || vy < -fast) -> {
                n.expanded = true
                settle(0f)
            }
            closing && guarded(n) -> {
                // It asks first: back in place, then the question.
                settle(rest(n))
                send { TwilaNative.back() }
            }
            closing -> {
                n.view.animate().translationY(h + dp(40f)).setDuration(200).withEndAction {
                    send { TwilaNative.back() }
                }.start()
                scrim?.animate()?.alpha(0f)?.setDuration(200)?.start()
            }
            else -> {
                // Expanded and dragged down: back to the half stop.
                if (lift > 0f) n.expanded = y < lift / 2
                settle(rest(n))
            }
        }
    }

    /** A modal or a sheet leaves the screen below in sight, dimmed. */
    private fun overlays(n: Node): Boolean = style(n).first.let { it == "modal" || it == "sheet" }

    /** The dim layer between a modal or sheet and the screen under it;
     *  tapping it closes a sheet. */
    private var scrim: View? = null

    /** Show the top of the navigation stack. A pushed screen slides in
     *  over the one it covers (which stays as it was, hidden); a presented
     *  one rises from the bottom, fades or appears at once, as its
     *  transition says; `remove` runs it in reverse. A modal or sheet keeps
     *  the screen right under it in sight, behind a scrim. Screens deeper
     *  than the first show the up arrow, or a close mark when presented. */
    private fun settleStack() {
        val gone = leaving
        leaving = null
        val app = nodes[rootId]
        val slot = app?.slot
        if (app == null || slot == null) {
            gone?.let { exit(it, "instant") }
            return
        }
        val all = app.children.filter { nodes[it] != null && nodes[it]?.kind != "Confirm" }
        // `Tabs(stacks: true)`: only the tab showing's stack is on it; the
        // other tabs' stacks wait, out of sight (ADR-020).
        val shownTab = stackTabs()?.selected
        val ids = all.filter { id -> nodes[id]?.let { tabOf(it) }.let { it == null || it == shownTab } }
        for (id in all) if (id !in ids) nodes[id]?.view?.visibility = View.INVISIBLE
        val switched = shownTab != lastTab
        lastTab = shownTab
        val old = stack
        stack = ids
        val top = ids.lastOrNull()?.let { nodes[it] }
        if (ids == old || top == null) {
            gone?.let { exit(it, it.move) }
            return
        }
        // A modal or sheet keeps the screen under it in sight, and so on
        // down while those are modals or sheets too.
        val seen = mutableSetOf<Int>()
        var i = ids.size - 1
        while (i > 0 && nodes[ids[i]]?.let { overlays(it) } == true) {
            seen.add(ids[i - 1])
            i--
        }
        // A screen pushed inside a tab shows over the tab's content: the
        // first screen, with its tab bar, stays in sight under it.
        if ((seen + top.id).any { id -> nodes[id]?.let { tabOf(it) } != null }) seen.add(ids[0])
        // A tab switch shows that tab's stack as it was, without a push.
        val below = old.lastOrNull()?.takeIf { !switched && it != top.id && it in ids }?.let { nodes[it] }
        for (id in ids.dropLast(1)) {
            if (id != below?.id && id !in seen) nodes[id]?.view?.visibility = View.INVISIBLE
        }
        for (id in seen) nodes[id]?.view?.visibility = View.VISIBLE
        top.view.visibility = View.VISIBLE
        // TalkBack stays in a modal or sheet: what it covers is in sight,
        // not in reach. (A screen inside a tab sits in the first one's view.)
        for (id in ids) nodes[id]?.view?.let { v ->
            val covered = id != top.id && overlays(top) && generateSequence(top.view.parent) { it.parent }.none { it === v }
            v.importantForAccessibility = if (covered) View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
        }
        top.view.animate().cancel()
        top.view.translationX = 0f
        top.view.translationY = rest(top)
        top.view.alpha = 1f
        // Back: the screen leaving goes, and views it shares with this one
        // fly home; it fades rather than slides unless it said how it goes.
        gone?.let { g ->
            val home = shared(top.view, laidOut = true).keys.any { it in g.shared } && motion()
            exit(g, if (home && g.platform) "fade" else g.move)
            if (home) land(g.shared, top.view, 250)
        }
        val (present, styled) = style(top)
        // On top of another: views both share fly across, and the screen
        // fades in under them unless it says how it comes.
        val from = if (below != null && slot.width > 0 && styled != "instant" && motion()) {
            val names = shared(top.view, laidOut = false).keys
            if (names.isEmpty()) emptyMap() else catchShared(below.view).filterKeys { it in names }
        } else {
            emptyMap()
        }
        val move = if (from.isNotEmpty() && platformMove(top)) "fade" else styled
        // A modal or sheet: drag it down to close (and up, if it expands).
        (top.view as? TwilaBox)?.drag = if (overlays(top)) {
            { dy, vy, done -> dragCard(top, dy, vy, done) }
        } else {
            null
        }
        // Inside a tab, over the tab's content: its own background.
        if (tabOf(top) != null) top.view.setBackgroundColor(BG)
        // Its own background and rounded top corners when presented.
        if (present != "push") {
            top.view.setBackgroundColor(BG)
            val r = if (present == "fullScreen") 0f else dp(16f).toFloat()
            top.view.outlineProvider = object : android.view.ViewOutlineProvider() {
                // Only the top corners round: the outline runs past the bottom.
                override fun getOutline(v: View, o: android.graphics.Outline) =
                    o.setRoundRect(0, 0, v.width, v.height + r.toInt(), r)
            }
            top.view.clipToOutline = r > 0f
        }
        // The scrim sits right under a modal or sheet.
        if (overlays(top)) {
            val s = scrim ?: View(context).apply {
                setBackgroundColor(Color.argb(90, 0, 0, 0))
                setOnClickListener {
                    val t = stack.lastOrNull()?.let { nodes[it] }
                    if (t != null && style(t).first == "sheet") send { TwilaNative.back() }
                }
            }
            scrim = s
            (s.parent as? ViewGroup)?.removeView(s)
            // Placed like every child of the app: by its own frame.
            val lp = TwilaBox.Params().apply { width = slot.width; height = slot.height }
            slot.addView(s, slot.indexOfChild(top.view), lp)
            s.alpha = 1f
        } else {
            scrim?.let { s -> s.animate().alpha(0f).setDuration(200).withEndAction { (s.parent as? ViewGroup)?.removeView(s) }.start() }
            scrim = null
        }
        val w = slot.width.toFloat()
        val h = slot.height.toFloat()
        if (below != null && w > 0 && move != "instant") {
            when (move) {
                "fade" -> top.view.alpha = 0f
                "slideUp" -> top.view.translationY = h
                else -> { top.view.translationX = lead * w * 0.25f; top.view.alpha = 0f }
            }
            scrim?.alpha = 0f
            scrim?.animate()?.alpha(1f)?.setDuration(250)?.start()
            top.view.animate().translationX(0f).translationY(rest(top)).alpha(1f)
                .setDuration(if (move == "slideUp") 300 else 250)
                .setInterpolator(android.view.animation.DecelerateInterpolator())
                .withEndAction {
                    if (stack.lastOrNull() != below.id && below.id !in seen) below.view.visibility = View.INVISIBLE
                }
                .start()
            land(from, top.view, 300)
        } else if (below != null && below.id !in seen) {
            below.view.visibility = View.INVISIBLE
        }
        backButtons()
    }

    // ------------------------------------------- shared views (`shared:`)

    /** The screen showing, removed in this batch: it goes once the stack
     *  settles, with the shared views caught before its nodes were forgotten. */
    private class Leaving(
        val view: View,
        val slot: ViewGroup,
        val move: String,
        val platform: Boolean,
        val shared: Map<String, Seen>,
    )
    private var leaving: Leaving? = null

    /** A shared view as it looks now: its picture, where it is in the
     *  window, its corner radius. */
    private class Seen(val id: Int, val view: View, val picture: android.graphics.Bitmap, val at: android.graphics.RectF, val radius: Float)

    /** The screen leaving goes the way it came (`move`), then goes. */
    private fun exit(g: Leaving, move: String) {
        val v = g.view
        val a = v.animate().setDuration(if (move == "fade") 200 else 250)
            .setInterpolator(android.view.animation.AccelerateInterpolator())
            .withEndAction { g.slot.removeView(v) }
        when (move) {
            "instant" -> g.slot.removeView(v)
            "fade" -> a.alpha(0f).start()
            "slideUp" -> a.translationY(g.slot.height.toFloat()).start()
            else -> a.translationX(lead * g.slot.width.toFloat()).alpha(0f).start()
        }
    }

    /** The screen says nothing of how it moves: the platform's way, which a
     *  shared view's flight may replace with a fade. */
    private fun platformMove(n: Node): Boolean = ((n.props["transition"] as? Tok)?.name ?: "platform") == "platform"

    /** Where a view is in the window, as laid out (its own translation left out). */
    private fun inWindow(v: View): android.graphics.RectF {
        val at = IntArray(2)
        v.getLocationInWindow(at)
        val x = at[0] - v.translationX
        val y = at[1] - v.translationY
        return android.graphics.RectF(x, y, x + v.width, y + v.height)
    }

    /** The views with `shared:` inside `root`, by name: the first of each
     *  that shows (nothing between it and `root` hidden or see-through)
     *  and, when `laidOut`, has a size and is in sight. */
    private fun shared(root: View, laidOut: Boolean): Map<String, Node> {
        val out = LinkedHashMap<String, Node>()
        val sight = if (laidOut) inWindow(root) else null
        for (n in nodes.values.sortedBy { it.id }) {
            val key = n.props["shared"] as? String ?: continue
            if (key.isEmpty() || key in out) continue
            var v: View? = n.view
            while (v != null && v !== root) {
                if (v.visibility != View.VISIBLE || v.alpha < 0.01f) break
                v = v.parent as? View
            }
            if (v !== root) continue
            if (sight != null && (n.view.width == 0 || !android.graphics.RectF.intersects(sight, inWindow(n.view)))) continue
            out[key] = n
        }
        return out
    }

    /** The corners a shared view shows: its own `radius:`, or, for a
     *  component, its one child's. */
    private fun radiusOf(n: Node): Float {
        (n.props["radius"] as? Double)?.let { return it.toFloat() * density }
        val c = n.children.singleOrNull()?.let { nodes[it] } ?: return 0f
        return radiusOf(c)
    }

    /** A view as a picture, as it's drawn now. */
    private fun picture(v: View): android.graphics.Bitmap {
        val b = android.graphics.Bitmap.createBitmap(maxOf(v.width, 1), maxOf(v.height, 1), android.graphics.Bitmap.Config.ARGB_8888)
        v.draw(android.graphics.Canvas(b))
        return b
    }

    /** The shared views inside `root` that show, caught as they are now. */
    private fun catchShared(root: View): Map<String, Seen> =
        shared(root, laidOut = true).mapValues { (_, n) -> Seen(n.id, n.view, picture(n.view), inWindow(n.view), radiusOf(n)) }

    /** Each caught view flies to its namesake inside `root` once that's laid
     *  out (the next frame): it grows or shrinks there, its corners
     *  rounding to match, its picture fading into the other's. The views
     *  themselves hide until it lands. One ValueAnimator on the platform's
     *  animation clock: no Twila work per frame. */
    private fun land(from: Map<String, Seen>, root: View, ms: Long) {
        if (from.isEmpty()) return
        for (s in from.values) s.view.alpha = 0f
        host.viewTreeObserver.addOnPreDrawListener(object : android.view.ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                host.viewTreeObserver.removeOnPreDrawListener(this)
                val to = shared(root, laidOut = true)
                val origin = IntArray(2).also { host.getLocationInWindow(it) }
                for ((key, s) in from) {
                    val n = to[key]
                    if (n == null) {
                        nodes[s.id]?.let { s.view.alpha = opacity(it) } ?: run { s.view.alpha = 1f }
                        continue
                    }
                    val end = inWindow(n.view)
                    val endRadius = radiusOf(n)
                    val f = Flight(context, s.picture, picture(n.view))
                    n.view.alpha = 0f
                    host.overlay.add(f)
                    val start = s.at
                    val step = { t: Float ->
                        fun mix(a: Float, b: Float) = a + (b - a) * t
                        f.layout(
                            (mix(start.left, end.left) - origin[0]).toInt(),
                            (mix(start.top, end.top) - origin[1]).toInt(),
                            (mix(start.right, end.right) - origin[0]).toInt(),
                            (mix(start.bottom, end.bottom) - origin[1]).toInt(),
                        )
                        f.t = t
                        f.radius = mix(s.radius, endRadius)
                        f.invalidate()
                    }
                    step(0f)
                    android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
                        duration = ms
                        interpolator = android.view.animation.DecelerateInterpolator(1.6f)
                        addUpdateListener { step(it.animatedValue as Float) }
                        addListener(object : android.animation.AnimatorListenerAdapter() {
                            override fun onAnimationEnd(a: android.animation.Animator) {
                                host.overlay.remove(f)
                                // As the program last said: it may have changed mid-flight.
                                nodes[n.id]?.let { n.view.alpha = opacity(it) }
                                nodes[s.id]?.let { s.view.alpha = opacity(it) } ?: run { s.view.alpha = 1f }
                            }
                        })
                        start()
                    }
                }
                return true
            }
        })
    }

    /** The tab showing when the stack last settled (`Tabs(stacks: true)`). */
    private var lastTab: Int? = null

    /** The first screen's `Tabs(stacks: true)`, if it has one (ADR-020). */
    private fun stackTabs(): Node? {
        fun find(id: Int): Node? {
            val n = nodes[id] ?: return null
            if (n.kind == "Tabs") return n.takeIf { it.props["stacks"] == true }
            for (c in n.children) find(c)?.let { return it }
            return null
        }
        return nodes[rootId]?.children?.firstOrNull()?.let { find(it) }
    }

    /** The tab whose stack a screen was pushed on, if it was pushed inside one. */
    private fun tabOf(n: Node): Int? = (n.props["tab"] as? Double)?.toInt()

    private var barsPending = false

    /** Bar rows moved: place the titles again, once per frame. */
    private fun barsLaidOut() {
        if (barsPending) return
        barsPending = true
        host.post {
            barsPending = false
            backButtons()
        }
    }

    private fun backButtons() {
        for (n in nodes.values) {
            val up = n.back ?: continue
            var depth = 0.0
            var shown = "push"
            var p = nodes[n.parent]
            while (p != null) {
                val d = p.props["depth"] as? Double
                if (d != null) { depth = d; shown = style(p).first; break }
                p = nodes[p.parent]
            }
            val style = (n.props["bar"] as? Tok)?.name ?: "standard"
            val visible = style != "hidden"
            val show = depth >= 2 && visible
            up.visibility = if (show) View.VISIBLE else View.GONE
            // A card's bar starts lower (`twila-layout`'s CARD_BAR).
            val down = if (shown == "modal" || shown == "sheet") 12f else 0f
            up.translationY = dp(down).toFloat()
            n.bars?.translationY = dp(down).toFloat()
            val icon = if (shown == "push") "arrow.left" else "xmark"
            ((up as? ImageView)?.drawable as? IconDrawable)?.let { if (it.name != icon) it.name = icon }
            up.contentDescription = if (shown == "push") "Back" else "Close"
            n.bars?.visibility = if (visible) View.VISIBLE else View.GONE
            val bar = n.title?.parent as? View ?: continue
            bar.visibility = if (visible) View.VISIBLE else View.GONE
            // `.transparent`: nothing behind the bar, the content under it.
            bar.setBackgroundColor(if (style == "transparent") Color.TRANSPARENT else BG)
            val large = style == "large"
            n.title?.setTextSize(TypedValue.COMPLEX_UNIT_SP, if (large) 34f else 22f)
            // A segmented `Picker` in the bar takes the title's place.
            n.title?.visibility = if (!large && n.children.mapNotNull { nodes[it] }.any { it.kind == "Bar" && segmentedIn(it) }) View.INVISIBLE else View.VISIBLE
            // `leading:` buttons go after the up arrow; the title between
            // them and the `trailing:` ones (or under both, when large).
            val rows = n.bars?.let { b -> (0 until b.childCount).map { b.getChildAt(it) } } ?: emptyList()
            val w = n.view.width
            var lead = dp(if (show) 56f else 16f)
            var trail = dp(16f)
            for (r in rows) {
                val lp = r.layoutParams as? TwilaBox.Params ?: continue
                if (lp.x + lp.width / 2 < w / 2) {
                    r.translationX = if (show) dp(44f).toFloat() else 0f
                    lead = maxOf(lead, lp.x + lp.width + (if (show) dp(44f) else 0) + dp(8f))
                } else {
                    trail = maxOf(trail, w - lp.x + dp(8f))
                }
            }
            if (large) bar.setPadding(dp(16f), dp(52f + down), dp(16f), dp(8f))
            else bar.setPadding(lead, dp(10f + down), trail, dp(8f))
            // `search:` spans the screen under the title, as on iOS, not
            // indented past the up arrow and the bar's buttons.
            (bar as? ViewGroup)?.findViewWithTag<View>("search")?.let { f ->
                (bar as ViewGroup).clipToPadding = false
                val lp = f.layoutParams as LinearLayout.LayoutParams
                val start = dp(16f) - bar.paddingLeft
                val end = dp(16f) - bar.paddingRight
                if (lp.leftMargin != start || lp.rightMargin != end) {
                    lp.leftMargin = start
                    lp.rightMargin = end
                    f.layoutParams = lp
                }
            }
        }
    }

    private fun str(b: ByteBuffer): String {
        val n = b.int
        val bytes = ByteArray(n)
        b.get(bytes)
        return String(bytes, Charsets.UTF_8)
    }

    private data class Col(val hex: String)
    private data class Tok(val name: String)

    // ----------------------------------------------------------------- views

    private fun dp(v: Float) = Math.round(v * density)

    private fun rounded(fill: Int, stroke: Int? = null, radius: Float = 12f * density) = GradientDrawable().apply {
        cornerRadius = radius
        setColor(fill)
        if (stroke != null) setStroke(dp(1f), stroke)
    }

    private fun create(id: Int, kind: String) {
        // The app's native view, or a note that this host lacks it (the
        // dev host doesn't have the app's own native code).
        if (kind.startsWith("+")) {
            val c = context
            val frame = FrameLayout(c)
            frame.clipToOutline = true
            val n = Node(id, kind, frame, null)
            val made = TwilaBridge.make(kind, id, c)
            if (made != null) {
                frame.addView(made.first, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                n.native = made.second
            } else {
                frame.background = rounded(SURFACE, LINE)
                frame.addView(TextView(c).apply {
                    text = "${kind.drop(1)}: native view (not in this host)"
                    setTextColor(MUTED)
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                    gravity = android.view.Gravity.CENTER
                }, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
            }
            nodes[id] = n
            return
        }
        val c = context
        val node: Node = when (kind) {
            // A Material glyph for the SF Symbol name (Icons.kt), tinted.
            "Icon" -> Node(id, kind, ImageView(c).apply {
                setImageDrawable(IconDrawable(INK))
                scaleType = ImageView.ScaleType.FIT_CENTER
            }, null)
            "Text", "Badge", "Link" -> Node(id, kind, TextView(c).apply {
                includeFontPadding = true
                setTextColor(INK)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                // The layout pads a badge; its words sit in the middle.
                if (kind == "Badge") gravity = Gravity.CENTER
                if (kind == "Link") {
                    // Underlined, whatever the theme's colors.
                    paintFlags = paintFlags or android.graphics.Paint.UNDERLINE_TEXT_FLAG
                    setOnClickListener { v -> open(v, (v.tag as? String) ?: return@setOnClickListener) }
                }
            }, null)
            "Button" -> Node(id, kind, TextView(c).apply {
                gravity = Gravity.CENTER
                isSingleLine = true
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                setTextColor(INK)
                background = rounded(SURFACE, LINE)
                setPadding(dp(16f), dp(10f), dp(16f), dp(10f))
                isClickable = true
                setOnClickListener { send { TwilaNative.tap(id) } }
            }, null)
            "TextField", "TextArea" -> {
                val box = if (kind == "TextField") TwilaField(c) else null
                val e = (box?.edit ?: EditText(c)).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                    background = rounded(FIELD, LINE)
                    setPadding(dp(12f), dp(10f), dp(12f), dp(10f))
                    minHeight = 0
                    minimumHeight = 0
                    isSingleLine = kind == "TextField"
                    setTextColor(INK)
                    setHintTextColor(MUTED)
                }
                val n = Node(id, kind, box ?: e, null)
                box?.message?.apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, FIELD_ERROR_FONT)
                    setTextColor(DANGER)
                }
                // Return: on to the next field, or done (its `submit:`).
                if (box != null) {
                    e.imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
                    e.setOnFocusChangeListener { _, has ->
                        if (has) {
                            val more = box.next() != null
                            val want = if (more) android.view.inputmethod.EditorInfo.IME_ACTION_NEXT
                                else android.view.inputmethod.EditorInfo.IME_ACTION_DONE
                            if (e.imeOptions != want) {
                                e.imeOptions = want
                                val imm = c.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                                imm?.restartInput(e)
                            }
                        }
                    }
                    e.setOnEditorActionListener { _, _, ev ->
                        // A key's down moves on; its up would reach the next
                        // field and run that one's return too.
                        if (ev != null && ev.action != android.view.KeyEvent.ACTION_DOWN) return@setOnEditorActionListener true
                        val next = box.next()
                        if (next != null) {
                            next.edit.requestFocus()
                        } else {
                            e.clearFocus()
                            c.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                                ?.hideSoftInputFromWindow(e.windowToken, 0)
                            if (n.props["submits"] == true) send { TwilaNative.nativeEvent(id, "submit", "") }
                        }
                        true
                    }
                }
                e.addTextChangedListener(object : TextWatcher {
                    override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun afterTextChanged(s: Editable?) {
                        if (!n.updating) send { TwilaNative.changeText(id, s.toString()) }
                    }
                })
                n
            }
            "Checkbox", "Toggle" -> {
                val b: CompoundButton = if (kind == "Toggle") Switch(c) else CheckBox(c)
                b.minHeight = 0
                b.minimumHeight = 0
                b.setPadding(0, 0, 0, 0)
                b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                b.setTextColor(INK)
                // The app's colour when on, as on iOS.
                fun states(on: Int, off: Int) = android.content.res.ColorStateList(
                    arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(on, off),
                )
                if (b is Switch) {
                    b.thumbTintList = states(PRIMARY, 0xFFECECEC.toInt())
                    // The platform draws the track at a third of its tint.
                    b.trackTintList = states(PRIMARY, MUTED)
                } else {
                    b.buttonTintList = states(PRIMARY, MUTED)
                }
                val n = Node(id, kind, b, null)
                b.setOnCheckedChangeListener { _, on ->
                    if (!n.updating) send { TwilaNative.changeBool(id, on) }
                }
                n
            }
            "Skeleton" -> Node(id, kind, SkeletonView(c, LINE), null)
            "Video" -> Node(id, kind, TwilaVideo(c), null)
            "Lottie" -> Node(id, kind, TwilaLottie(c), null)
            "Map" -> Node(id, kind, TwilaMap(c).apply {
                moved = { lat, lng -> send { TwilaNative.nativeEvent(id, "move", "[$lat,$lng]") } }
                picked = { i -> send { TwilaNative.nativeEvent(id, "pick", "[$i]") } }
            }, null)
            "WebView" -> Node(id, kind, TwilaWebView(c).apply {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                // Files on the phone stay out of reach.
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                setBackgroundColor(BG)
                // Links open inside it; other schemes (tel:, mailto:) go to their apps,
                // but only when the person tapped one: a page can't open other apps
                // (or their deep links) by itself.
                webViewClient = object : android.webkit.WebViewClient() {
                    override fun shouldOverrideUrlLoading(
                        view: android.webkit.WebView, request: android.webkit.WebResourceRequest,
                    ): Boolean {
                        val scheme = request.url.scheme?.lowercase()
                        if (scheme == "http" || scheme == "https") {
                            // A page of its own site: open it with `headers:`.
                            // Only a GET: a form's POST would lose its body.
                            val w = view as TwilaWebView
                            if (!request.isForMainFrame || request.method != "GET" || !w.ownSite(request.url)) return false
                            w.loadUrl(request.url.toString(), w.headers)
                            return true
                        }
                        if (!request.hasGesture() || scheme == "intent" || scheme == "file" || scheme == "content") return true
                        try {
                            context.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, request.url))
                        } catch (_: Exception) {}
                        return true
                    }
                }
            }, null)
            // Its label, then − and + (Android has no stepper of its own).
            "Stepper" -> {
                val row = LinearLayout(c).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
                val label = TextView(c).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                    setTextColor(INK)
                }
                row.addView(label, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
                val n = Node(id, kind, row, null)
                n.message = label
                for ((sign, text) in listOf(-1 to "−", 1 to "+")) {
                    val b = TextView(c).apply {
                        this.text = text
                        gravity = Gravity.CENTER
                        setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
                        setTextColor(INK)
                        background = rounded(SURFACE, LINE)
                        contentDescription = if (sign < 0) "Decrease" else "Increase"
                        setOnClickListener {
                            val now = (n.props["value"] as? Double) ?: 0.0
                            val step = (n.props["step"] as? Double)?.coerceAtLeast(1.0) ?: 1.0
                            val lo = (n.props["min"] as? Double) ?: 0.0
                            val hi = (n.props["max"] as? Double) ?: 100.0
                            val next = (now + sign * step).coerceIn(lo, hi)
                            if (next != now) {
                                // The runtime doesn't echo a control's own
                                // change: the next tap counts from here.
                                set(n, "value", next)
                                send { TwilaNative.changeNumber(id, next) }
                            }
                        }
                    }
                    row.addView(b, LinearLayout.LayoutParams(dp(43f), dp(32f)).apply { marginStart = dp(4f) })
                }
                n
            }
            "Slider" -> {
                val s = SeekBar(c).apply { max = 1000 }
                // The app's colour, as on iOS.
                val tint = android.content.res.ColorStateList.valueOf(PRIMARY)
                s.progressTintList = tint
                s.thumbTintList = tint
                val n = Node(id, kind, s, null)
                s.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) {
                        if (fromUser && !n.updating) {
                            val lo = (n.props["min"] as? Double) ?: 0.0
                            val hi = (n.props["max"] as? Double) ?: 1.0
                            send { TwilaNative.changeNumber(id, lo + p / 1000.0 * (hi - lo)) }
                        }
                    }
                    override fun onStartTrackingTouch(sb: SeekBar?) {}
                    override fun onStopTrackingTouch(sb: SeekBar?) {}
                })
                n
            }
            "Progress" -> Node(id, kind, TwilaProgress(c), null)
            // ADR-042: the runtime worked out what they draw.
            "Chart" -> {
                val chart = TwilaChart(c)
                chart.picked = { i -> send { TwilaNative.changeNumber(id, i.toDouble()) } }
                Node(id, kind, chart, null)
            }
            "QRCode" -> Node(id, kind, TwilaQR(c), null)
            "Path" -> Node(id, kind, TwilaPath(c), null)
            "CameraView" -> Node(id, kind, TwilaCamera(c), null)
            "Spinner" -> {
                val row = LinearLayout(c).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    setPadding(dp(16f), dp(16f), dp(16f), dp(16f))
                }
                row.addView(ProgressBar(c), LinearLayout.LayoutParams(dp(20f), dp(20f)).apply { marginEnd = dp(8f) })
                val label = TextView(c).apply { setTextColor(MUTED); setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f) }
                row.addView(label)
                Node(id, kind, row, null).also { it.message = label }
            }
            "Image" -> Node(id, kind, TwilaImage(c).apply {
                clipToOutline = true
                background = rounded(SURFACE)
            }, null)
            "Picker", "DatePicker" -> {
                val t = TextView(c).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                    setTextColor(INK)
                    background = rounded(FIELD, LINE)
                    setPadding(dp(12f), dp(10f), dp(12f), dp(10f))
                    isSingleLine = true
                }
                if (kind == "Picker") {
                    // A frame: the label, or the segments for `style: .segmented`.
                    val frame = FrameLayout(c)
                    frame.addView(t, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                    val n = Node(id, kind, frame, null)
                    n.message = t
                    t.setOnClickListener { pick(n) }
                    n
                } else {
                    val n = Node(id, kind, t, null)
                    t.setOnClickListener { pickDate(n) }
                    n
                }
            }
            "Menu" -> {
                val t = TextView(c).apply {
                    gravity = Gravity.CENTER
                    isSingleLine = true
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                    setTextColor(INK)
                    background = rounded(SURFACE, LINE)
                    setPadding(dp(16f), dp(10f), dp(16f), dp(10f))
                }
                val n = Node(id, kind, t, null)
                t.setOnClickListener { menu(n) }
                n
            }
            "Tabs" -> {
                val frame = FrameLayout(c)
                val content = TwilaBox(c)
                frame.addView(content, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                val bar = LinearLayout(c).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setBackgroundColor(SURFACE)
                }
                frame.addView(bar, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, dp(56f), Gravity.BOTTOM))
                Node(id, kind, frame, content).also { it.bar = bar }
            }
            "Sheet" -> {
                val box = TwilaBox(c).apply { setBackgroundColor(BG) }
                Node(id, kind, box, box)
            }
            "Alert" -> Node(id, kind, View(c), null)
            // Shown as a dialog; its buttons only say what the dialog offers.
            "Bar" -> TwilaBox(c).let { box -> Node(id, kind, box, box) }
            "Confirm" -> TwilaBox(c).let { box -> box.visibility = View.GONE; Node(id, kind, box, box) }
            "Divider" -> Node(id, kind, View(c).apply { setBackgroundColor(LINE) }, null)
            // The game's surface goes in once its `game` prop is known.
            "Canvas" -> Node(id, kind, TwilaCanvasFrame(c).apply { setBackgroundColor(Color.BLACK) }, null)
            "Spacer" -> Node(id, kind, View(c), null)
            "Screen" -> {
                val frame = FrameLayout(c).apply { setBackgroundColor(BG); tag = SCREEN_TAG }
                val scroll = ScrollView(c).apply { isFillViewport = true }
                val content = TwilaBox(c)
                scroll.addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                frame.addView(scroll, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                val bar = LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    setBackgroundColor(BG)
                    setPadding(dp(16f), dp(10f), dp(16f), dp(8f))
                }
                val title = TextView(c).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 22f)
                    setTypeface(Typeface.DEFAULT_BOLD)
                    setTextColor(INK)
                }
                val sub = TextView(c).apply { setTextColor(MUTED); visibility = View.GONE }
                bar.addView(title)
                bar.addView(sub)
                frame.addView(bar, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT))
                // Material's up arrow, before the title (`backButtons`).
                val up = ImageView(c).apply {
                    setImageDrawable(IconDrawable(INK).apply { name = "arrow.left" })
                    setPadding(dp(12f), dp(12f), dp(12f), dp(12f))
                    contentDescription = "Back"
                    visibility = View.GONE
                    setOnClickListener { send { TwilaNative.back() } }
                }
                frame.addView(up, FrameLayout.LayoutParams(dp(48f), dp(48f)).apply { leftMargin = dp(4f); topMargin = dp(4f) })
                // `Screen(leading:, trailing:)`: their rows, over the bar.
                val bars = TwilaBox(c)
                frame.addView(bars, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                // The title's room depends on where the rows land, known only
                // after layout: after a reset (dark mode, a new language) the
                // rows are placed again with the screen still 0 wide.
                bars.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> barsLaidOut() }
                Node(id, kind, frame, content).also { it.title = title; it.subtitle = sub; it.back = up; it.bars = bars }
            }
            // `toast("Saved")`: a dark pill near the bottom that fades in;
            // TalkBack reads it out.
            "Toast" -> Node(id, kind, TextView(c).apply {
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
                setTextColor(BG)
                background = rounded((INK and 0x00FFFFFF) or (0xEB shl 24))
                elevation = 6f * density
                alpha = 0f
                animate().alpha(1f).setDuration(200).start()
            }, null)
            // `Share.image { ... }` (ADR-044): drawn off the screen, where
            // the host makes a picture of it; TalkBack skips it.
            "Snapshot" -> TwilaBox(c).let { b ->
                b.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
                b.isClickable = false
                Node(id, kind, b, b)
            }
            "Banner" -> {
                val box = TwilaBox(c).apply { background = rounded(INFO_BG) }
                val msg = TextView(c).apply { setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f) }
                box.addView(msg)
                Node(id, kind, box, box).also { it.message = msg }
            }
            "Scroll" -> {
                // Vertical until `axis: .horizontal` says otherwise.
                val frame = FrameLayout(c)
                val scroll = ScrollView(c)
                val content = TwilaBox(c)
                scroll.addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                frame.addView(scroll, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                Node(id, kind, frame, content)
            }
            "List" -> {
                val rv = androidx.recyclerview.widget.RecyclerView(c)
                rv.layoutManager = androidx.recyclerview.widget.LinearLayoutManager(c)
                rv.setHasFixedSize(true)
                rv.itemAnimator = null
                val adapter = TwilaListAdapter(id, this)
                rv.adapter = adapter
                rv.addItemDecoration(adapter.headers)
                // Pulling down runs `refresh:`; off until the list has one.
                val pull = androidx.swiperefreshlayout.widget.SwipeRefreshLayout(c)
                pull.isEnabled = false
                pull.setColorSchemeColors(PRIMARY)
                pull.setOnRefreshListener { send { TwilaNative.refresh(id) } }
                pull.addView(rv, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
                adapter.swipe = { row, index -> rowActions(id, row, index) }
                Node(id, kind, pull, null).also { it.list = rv }
            }
            "Cell" -> {
                val box = TwilaBox(c)
                box.setOnClickListener { send { TwilaNative.tap(id) } }
                Node(id, kind, box, box)
            }
            else -> {
                val box = TwilaBox(c)
                Node(id, kind, box, box)
            }
        }
        nodes[id] = node
    }

    /** A view's own background: its color, rounded by `radius`, with a
     *  `border` line. */
    private fun box(n: Node) {
        // A field's look is its box's, not the error under it.
        (n.view as? TwilaField)?.let { f ->
            val r = (n.props["radius"] as? Double)?.toFloat()
            val fill = color(n.props["background"])
            val line = color(n.props["border"])
            if (r == null && fill == null && line == null) return
            f.edit.background = GradientDrawable().apply {
                cornerRadius = (r ?: 10f) * density
                setColor(fill ?: FIELD)
                setStroke(dp(1f), line ?: LINE)
            }
            return
        }
        // An image shows its surface until its picture comes, then only
        // the picture (a logo's clear parts stay clear).
        (n.view as? TwilaImage)?.placeholder = n.props["background"] == null
        val fill = color(n.props["background"])
            ?: if (n.kind == "Image" && (n.view as? TwilaImage)?.loaded != true) SURFACE
            else if (n.view is TwilaCamera) Color.BLACK else null
        val r = (n.props["radius"] as? Double)?.toFloat()
        val line = color(n.props["border"])
        val grad = gradient(n.props["background"])
        val depth = ((n.props["shadow"] as? Double) ?: 0.0).toFloat()
        // `radius:` cuts what's inside at its corners, unless it has a shadow.
        if (n.view is TwilaBox || n.view is TwilaCamera || n.view is TwilaMap) n.view.clipToOutline = r != null && r > 0f && depth <= 0f
        (n.view as? TwilaImage)?.depth = if (n.props["background"] == null && r == null) depth * density else 0f
        n.view.background = when {
            grad == null && r == null && line == null && depth <= 0f -> fill?.let { android.graphics.drawable.ColorDrawable(it) }
            else -> BoxDrawable(density, depth, grad != null || fill != null).apply {
                cornerRadius = (r ?: 0f) * density
                if (grad != null) {
                    orientation = grad.first
                    colors = grad.second
                } else setColor(fill ?: Color.TRANSPARENT)
                if (line != null) {
                    if (n.props["dashed"] == true) setStroke(dp(1f), line, 5f * density, 4f * density)
                    else setStroke(dp(1f), line)
                }
            }
        }
    }

    /** `gradient(...)`'s direction and colors: "gradient toward from to". */
    private fun gradient(v: Any?): Pair<GradientDrawable.Orientation, IntArray>? {
        val hex = (v as? Col)?.hex ?: return null
        if (!hex.startsWith("gradient ")) return null
        val w = hex.split(' ')
        if (w.size < 4) return null
        val cols = w.drop(2).mapNotNull { s ->
            if (s.startsWith(".")) color(Tok(s.drop(1))) else color(Col(s))
        }
        val o = when (w[1]) {
            "top" -> GradientDrawable.Orientation.BOTTOM_TOP
            "leading" -> GradientDrawable.Orientation.RIGHT_LEFT
            "trailing" -> GradientDrawable.Orientation.LEFT_RIGHT
            "topLeading" -> GradientDrawable.Orientation.BR_TL
            "topTrailing" -> GradientDrawable.Orientation.BL_TR
            "bottomLeading" -> GradientDrawable.Orientation.TR_BL
            "bottomTrailing" -> GradientDrawable.Orientation.TL_BR
            else -> GradientDrawable.Orientation.TOP_BOTTOM
        }
        return o to cols.toIntArray()
    }

    /** The app is in a right-to-left language (its `App` says `rtl`): the
     *  layout mirrors the frames; views inherit the direction for text,
     *  icons and the system's own bars. */
    var rtl = false
        private set

    /** The trailing side: screens come in from it and go back to it. */
    private val lead get() = if (rtl) -1f else 1f

    private fun direction(on: Boolean) {
        rtl = on
        val d = if (on) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR
        host.layoutDirection = d
        (context as? android.app.Activity)?.window?.decorView?.layoutDirection = d
    }

    private fun set(n: Node, name: String, value: Any?) {
        if (value == null) n.props.remove(name) else n.props[name] = value
        val v = n.view
        if (n.kind == "App" && name == "rtl") { direction(value == true); return }
        if (name in A11Y) accessibility(n)
        if (name == "says" || name == "hint" || name == "role") return
        n.native?.let { if (name !in LAYOUT) { it.set(name, value); return } }
        when (name) {
            "says", "hint", "role" -> return
            "background", "radius", "border", "shadow", "dashed" -> { box(n); return }
            "padding" -> {
                if (n.kind == "List") { padList(n); return }
                // Containers place children inside their padding already;
                // a leaf draws its content inset by it.
                if (n.slot == null && n.kind != "Button" && n.kind != "TextField" && n.kind != "TextArea") {
                    val p = dp(((value as? Double) ?: 0.0).toFloat())
                    v.setPadding(p, p, p, p)
                }
                return
            }
            // A list spaces its own rows (below).
            "gap" -> if (n.kind != "List") return
            "grow", "width", "height", "align", "justify", "transition", "shared",
            "minWidth", "maxWidth", "minHeight", "maxHeight", "aspectRatio", "place", "wrap" -> return // layout
            // Animatable: inside `animate { }` they move there.
            "opacity" -> {
                if (v is TwilaImage) v.solid = opacity(n)
                v.alpha = opacity(n)
                return
            }
            "scale", "rotation", "offset" -> { moved(n); return }
            "gestures" -> {
                listen(n, (value as? String ?: "").split(" ").filter { it.isNotEmpty() }.toSet())
                return
            }
        }
        when (n.kind) {
            "Text", "Badge", "Link" -> {
                val t = v as TextView
                when (name) {
                    "value" -> t.text = value as? String ?: ""
                    "to" -> t.tag = value as? String
                    // `lines:`: at most that many, the last cut short.
                    "lines" -> {
                        val k = (value as? Double)?.toInt() ?: 0
                        t.maxLines = if (k > 0) k else Int.MAX_VALUE
                        t.ellipsize = if (k > 0) android.text.TextUtils.TruncateAt.END else null
                    }
                    "style", "color", "fontSize", "fontWeight", "italic", "fontFamily", "tracking" -> textStyle(n)
                    "strike" -> t.paintFlags = if (value == true)
                        t.paintFlags or android.graphics.Paint.STRIKE_THRU_TEXT_FLAG
                    else t.paintFlags and android.graphics.Paint.STRIKE_THRU_TEXT_FLAG.inv()
                }
                if ((name == "value" || name == "markdown") && n.props["markdown"] == true) rich(n)
                else if (name == "markdown") t.text = n.props["value"] as? String ?: ""
                // A `RichText` paragraph's styled and linked words (ADR-040).
                if ((name == "value" || name == "runs") && n.props["runs"] is String) runs(n)
                else if (name == "runs") t.text = n.props["value"] as? String ?: ""
            }
            "Icon" -> {
                val d = (v as ImageView).drawable as IconDrawable
                when (name) {
                    "name" -> d.name = value as? String
                    "color" -> d.color = color(value) ?: INK
                }
                v.invalidate()
            }
            "Button" -> {
                val t = v as TextView
                when (name) {
                    "label" -> t.text = value as? String ?: ""
                    "enabled" -> { t.isEnabled = value != false; t.alpha = if (value == false) 0.45f else 1f }
                    "style" -> when ((value as? Tok)?.name) {
                        // Layout gives a plain button no side padding (its
                        // label alone), so the view adds none either.
                        "plain" -> t.setPadding(0, dp(10f), 0, dp(10f))
                        else -> t.setPadding(dp(16f), dp(10f), dp(16f), dp(10f))
                    }.let { when ((value as? Tok)?.name) {
                        "primary" -> { t.background = rounded(PRIMARY); t.setTextColor(ON_PRIMARY) }
                        "destructive" -> { t.background = rounded(DANGER); t.setTextColor(ON_PRIMARY) }
                        "plain" -> { t.background = null; t.setTextColor(PRIMARY) }
                        else -> { t.background = rounded(SURFACE, LINE); t.setTextColor(INK) }
                    } }.also {
                        // `color:` wins over the style's text color.
                        color(n.props["color"])?.let { c -> t.setTextColor(c) }
                    }
                    "color" -> color(value)?.let { t.setTextColor(it) }
                }
            }
            "TextField", "TextArea" -> {
                val e = (v as? TwilaField)?.edit ?: v as EditText
                when (name) {
                    "error" -> (v as? TwilaField)?.let { box ->
                        val msg = value as? String ?: ""
                        val was = box.message.text.toString()
                        box.message.text = msg
                        box.message.visibility = if (msg.isEmpty()) View.GONE else View.VISIBLE
                        e.background = rounded(FIELD, if (msg.isEmpty()) LINE else DANGER)
                        // Read with the field; said once when it appears.
                        e.error = null
                        androidx.core.view.ViewCompat.setStateDescription(e, msg.ifEmpty { null })
                        if (msg.isNotEmpty() && msg != was && e.hasFocus()) e.announceForAccessibility(msg)
                        box.requestLayout()
                    }
                    "autofill" -> if (android.os.Build.VERSION.SDK_INT >= 26) {
                        val hint = autofillHint((value as? Tok)?.name)
                        if (hint == null) {
                            e.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_AUTO
                            e.setAutofillHints(*arrayOf<String>())
                        } else {
                            e.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_YES
                            e.setAutofillHints(hint)
                        }
                    }
                    "placeholder" -> e.hint = value as? String ?: ""
                    "text" -> {
                        val s = value as? String ?: ""
                        if (e.text.toString() != s) {
                            n.updating = true
                            e.setText(s)
                            e.setSelection(s.length)
                            n.updating = false
                        }
                    }
                    // Changing the input type re-sets the field's text, which
                    // fires its watcher: with the text not set yet, that
                    // would send "" over the app's value.
                    "keyboard", "secure" -> {
                        n.updating = true
                        inputType(n, e)
                        n.updating = false
                    }
                }
            }
            "Checkbox", "Toggle" -> {
                val b = v as CompoundButton
                when (name) {
                    "checked", "on" -> {
                        n.updating = true
                        b.isChecked = value == true
                        n.updating = false
                    }
                    "label" -> b.text = value as? String ?: ""
                }
            }
            "Slider" -> if (name == "color") {
                val tint = android.content.res.ColorStateList.valueOf(color(value) ?: PRIMARY)
                (v as SeekBar).progressTintList = tint
                v.thumbTintList = tint
            } else if (name == "value" || name == "min" || name == "max") {
                val lo = (n.props["min"] as? Double) ?: 0.0
                val hi = (n.props["max"] as? Double) ?: 1.0
                val x = (n.props["value"] as? Double) ?: lo
                n.updating = true
                (v as SeekBar).progress = if (hi > lo) (((x - lo) / (hi - lo)) * 1000).toInt() else 0
                n.updating = false
            }
            "Video" -> (v as TwilaVideo).let { video ->
                when (name) {
                    "source" -> video.source = value as? String
                    "autoplay" -> video.autoplay = value == true
                    "loops" -> video.loops = value == true
                }
            }
            "Lottie" -> (v as TwilaLottie).let { l ->
                when (name) {
                    "source" -> l.source = value as? String
                    "loops" -> l.loops = value == true
                    "playing" -> l.playing = value != false
                }
            }
            "Map" -> (v as TwilaMap).let { m ->
                when (name) {
                    "latitude" -> m.latitude = (value as? Double) ?: 0.0
                    "longitude" -> m.longitude = (value as? Double) ?: 0.0
                    "zoom" -> m.zoom = (value as? Double) ?: 14.0
                    "pins" -> m.pins = value as? String ?: ""
                    "route" -> m.route = value as? String ?: ""
                    "picks" -> m.picks = value == true
                }
            }
            "WebView" -> {
                val w = v as TwilaWebView
                // `headers:` go with every page it opens on the url's own
                // site (a YouTube embed needs a `Referer`). They come before `url`.
                if (name == "headers") w.headers = TwilaWebView.headers(value as? String)
                if (name == "url") {
                    val s = value as? String ?: ""
                    val uri = android.net.Uri.parse(s)
                    val scheme = uri.scheme?.lowercase()
                    if ((scheme == "http" || scheme == "https") && w.url != s) {
                        w.site = TwilaWebView.origin(uri)
                        w.loadUrl(s, w.headers)
                    }
                }
            }
            "Skeleton" -> if (name == "lines") (v as SkeletonView).lines = ((value as? Double) ?: 1.0).toInt().coerceAtLeast(1)
            "Stepper" -> {
                if (name == "label") n.message?.text = value as? String ?: ""
                // At an end, its button dims.
                val row = v as LinearLayout
                val x = (n.props["value"] as? Double) ?: 0.0
                row.getChildAt(1)?.alpha = if (x <= ((n.props["min"] as? Double) ?: 0.0)) 0.35f else 1f
                row.getChildAt(2)?.alpha = if (x >= ((n.props["max"] as? Double) ?: 100.0)) 0.35f else 1f
            }
            "Canvas" -> if (name == "game" && (v as FrameLayout).childCount == 0) {
                val g = (value as? Double)?.toInt() ?: return
                v.addView(
                    TwilaCanvasView(context, g) { call -> frameCall(call) },
                    FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT),
                )
            }
            "Scroll" -> if (name == "axis" || name == "paging") sideways(n)
            "Progress" -> (v as TwilaProgress).let { p ->
                when (name) {
                    "value" -> p.value = (value as? Double) ?: 0.0
                    "style" -> p.ring = (value as? Tok)?.name == "ring"
                    "label" -> p.label = value as? String
                    "color" -> p.tint = color(value) ?: PRIMARY
                }
            }
            "Chart" -> (v as TwilaChart).let { ch ->
                val lines = (value as? String)?.takeIf { it.isNotEmpty() }?.split('\n') ?: emptyList()
                when (name) {
                    "values" -> ch.values = lines.map { it.toDoubleOrNull() ?: 0.0 }
                    "heights" -> ch.heights = lines.map { it.toDoubleOrNull() ?: 0.0 }
                    "labels" -> ch.labels = lines
                    "style" -> ch.style = (value as? Tok)?.name ?: "bar"
                    "selection" -> ch.selection = ((value as? Double) ?: -1.0).toInt()
                    "selects" -> ch.selects = value == true
                    "color" -> ch.tint = color(value) ?: PRIMARY
                }
            }
            "QRCode" -> (v as TwilaQR).let { q ->
                when (name) {
                    "modules" -> q.modules = value as? String ?: ""
                    "color" -> q.tint = color(value) ?: android.graphics.Color.BLACK
                }
            }
            "CameraView" -> if (name == "front") (v as TwilaCamera).front = value == true
            "Path" -> (v as TwilaPath).let { p ->
                when (name) {
                    "d" -> p.commands = value as? String ?: ""
                    "thickness" -> p.thickness = ((value as? Double) ?: 2.0).toFloat()
                    "color" -> p.tint = color(value) ?: INK
                    "fill" -> p.fill = color(value)
                }
            }
            "List" -> when (name) {
                "at" -> {
                    val rows = n.list!!.adapter as TwilaListAdapter
                    if (rows.at == null) n.list!!.addOnScrollListener(rows.follow)
                    rows.at = (value as? Double)?.toInt()
                    if (rows.at == null) n.list!!.removeOnScrollListener(rows.follow)
                    changedLists.add(n)
                }
                "count", "head", "sections" -> changedLists.add(n)
                "columns", "gap" -> {
                    val rv = n.list!!
                    val columns = ((n.props["columns"] as? Double) ?: 1.0).toInt().coerceAtLeast(1)
                    val adapter = rv.adapter as TwilaListAdapter
                    adapter.headers.columns = columns
                    adapter.headers.gap = (((n.props["gap"] as? Double) ?: 0.0) * density).toInt()
                    val lm = rv.layoutManager
                    if (columns > 1 && lm !is androidx.recyclerview.widget.GridLayoutManager) {
                        rv.layoutManager = androidx.recyclerview.widget.GridLayoutManager(context, columns).apply {
                            // A section starts a new row: its last item takes the rest of its row.
                            spanSizeLookup = object : androidx.recyclerview.widget.GridLayoutManager.SpanSizeLookup() {
                                override fun getSpanSize(position: Int) =
                                    // `more:`'s spinner row spans the list.
                                    if (position >= adapter.count) this@apply.spanCount
                                    else adapter.headers.span(position, adapter.count)
                            }
                        }
                    } else if (lm is androidx.recyclerview.widget.GridLayoutManager) {
                        if (columns > 1) lm.spanCount = columns
                        else rv.layoutManager = androidx.recyclerview.widget.LinearLayoutManager(context)
                    }
                    rv.invalidateItemDecorations()
                }
                "refreshable" -> (v as androidx.swiperefreshlayout.widget.SwipeRefreshLayout).isEnabled = value == true
                "refreshing" -> if (value == false) (v as androidx.swiperefreshlayout.widget.SwipeRefreshLayout).isRefreshing = false
                "swipeable" -> (n.list?.adapter as? TwilaListAdapter)?.swipeable(n.list!!, value == true)
                "loadsMore" -> (n.list?.adapter as? TwilaListAdapter)?.loadsMore = value == true
                "loadingMore" -> (n.list?.adapter as? TwilaListAdapter)?.loading(value == true)
                "anchor" -> {
                    val rv = n.list!!
                    val bottom = (value as? Tok)?.name == "bottom"
                    (rv.layoutManager as androidx.recyclerview.widget.LinearLayoutManager).stackFromEnd = bottom
                    (rv.adapter as TwilaListAdapter).bottom = bottom
                }
            }
            "Spinner" -> if (name == "label") n.message?.text = value as? String ?: ""
            "Picker" -> {
                val options = (n.props["options"] as? String)?.split('\n') ?: emptyList()
                val i = ((n.props["selected"] as? Double) ?: -1.0).toInt()
                if ((n.props["style"] as? Tok)?.name == "segmented") {
                    segmented(n, options, i)
                    return
                }
                n.segments?.let { (v as FrameLayout).removeView(it); n.segments = null }
                n.message?.visibility = View.VISIBLE
                n.message!!.text = "${n.props["label"] ?: ""}: ${options.getOrNull(i) ?: "Choose"} ▾"
            }
            "DatePicker" -> {
                val secs = (n.props["date"] as? Double) ?: 0.0
                val f = when ((n.props["shows"] as? Tok)?.name) {
                    "time" -> android.text.format.DateFormat.getTimeFormat(context)
                    "dateAndTime" -> java.text.DateFormat.getDateTimeInstance(
                        java.text.DateFormat.MEDIUM, java.text.DateFormat.SHORT)
                    else -> java.text.DateFormat.getDateInstance(java.text.DateFormat.MEDIUM)
                }
                val text = f.format(java.util.Date((secs * 1000).toLong()))
                (v as TextView).text = "${n.props["label"] ?: ""}: $text"
            }
            "Menu" -> if (name == "label") (v as TextView).text = "${value ?: ""} ▾"
            "Image" -> when (name) {
                "source" -> if (v.width > 0) loadImage(n, value as? String ?: "", v.width / density)
                "fit" -> (v as TwilaImage).fit = (value as? Tok)?.name ?: "cover"
                "description" -> {
                    // No description: decoration, which TalkBack skips.
                    v.contentDescription = value as? String
                    v.importantForAccessibility = if (value is String) View.IMPORTANT_FOR_ACCESSIBILITY_YES
                    else View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }
            }
            "Tabs" -> {}
            "Tab" -> if (name == "title" || name == "icon" || name == "badge") tabsAbove(n.id)?.let { tabBar(it) }
            "Tabs" -> if (name == "selection") (value as? Double)?.let { n.selected = it.toInt(); tabBar(n) }
            "Sheet" -> if (name == "isPresented") showSheet(n, value == true)
            "Alert" -> if (name == "isPresented") showAlert(n, value == true)
            "Screen" -> when (name) {
                "title" -> {
                    n.title?.text = value as? String ?: ""
                    tabsAbove(n.id)?.let { tabBar(it) }
                }
                "subtitle" -> n.subtitle?.apply {
                    text = value as? String ?: ""
                    visibility = if (value == null) View.GONE else View.VISIBLE
                }
                "search" -> searchField(n, value as? String)
                "bar" -> backButtons()
            }
            "Toast" -> if (name == "message") {
                val t = v as TextView
                t.text = value as? String ?: ""
                t.announceForAccessibility(t.text)
            }
            "Banner" -> when (name) {
                "message" -> n.message?.text = value as? String ?: ""
                "kind" -> {
                    val (bg, fg) = when ((value as? Tok)?.name) {
                        "error" -> ERROR_BG to DANGER
                        "success" -> SUCCESS_BG to SUCCESS
                        "warning" -> WARN_BG to WARN
                        else -> INFO_BG to INK
                    }
                    v.background = rounded(bg)
                    n.message?.setTextColor(fg)
                    // TalkBack reads an error or warning out as it shows or
                    // changes: it may be why the person's tap did nothing.
                    n.message?.accessibilityLiveRegion = when ((value as? Tok)?.name) {
                        "error", "warning" -> View.ACCESSIBILITY_LIVE_REGION_ASSERTIVE
                        else -> View.ACCESSIBILITY_LIVE_REGION_POLITE
                    }
                }
            }
        }
    }

    /** A text's look from all its props: its style, then a theme's size,
     *  weight and italic, then its own color, whatever order they came in. */
    /**
     * `Text(markdown: true)`: **bold**, *italic*, ~~struck~~, `code` and
     * [links](url). A tap opens the first link.
     */
    private fun rich(n: Node) {
        val t = n.view as TextView
        val out = android.text.SpannableStringBuilder()
        var bold = false; var italic = false; var strike = false; var code = false
        var first: String? = null
        fun add(text: String, link: String? = null) {
            if (text.isEmpty()) return
            val at = out.length
            out.append(text)
            val end = out.length
            fun span(o: Any) = out.setSpan(o, at, end, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            if (bold && italic) span(android.text.style.StyleSpan(android.graphics.Typeface.BOLD_ITALIC))
            else if (bold) span(android.text.style.StyleSpan(android.graphics.Typeface.BOLD))
            else if (italic) span(android.text.style.StyleSpan(android.graphics.Typeface.ITALIC))
            if (strike) span(android.text.style.StrikethroughSpan())
            if (code) span(android.text.style.TypefaceSpan("monospace"))
            if (link != null) {
                span(android.text.style.ForegroundColorSpan(PRIMARY))
                span(android.text.style.UnderlineSpan())
            }
        }
        var rest = n.props["value"] as? String ?: ""
        val word = StringBuilder()
        fun flush() { add(word.toString()); word.clear() }
        while (rest.isNotEmpty()) {
            val c = rest[0]
            val close = rest.indexOf("](")
            val end = if (close > 0) rest.indexOf(')', close) else -1
            when {
                c == '[' && close > 0 && end > 0 -> {
                    flush()
                    val url = rest.substring(close + 2, end)
                    if (first == null) first = url
                    add(rest.substring(1, close), url)
                    rest = rest.substring(end + 1)
                }
                rest.startsWith("**") -> { flush(); bold = !bold; rest = rest.substring(2) }
                rest.startsWith("~~") -> { flush(); strike = !strike; rest = rest.substring(2) }
                c == '*' -> { flush(); italic = !italic; rest = rest.substring(1) }
                c == '`' -> { flush(); code = !code; rest = rest.substring(1) }
                else -> { word.append(c); rest = rest.substring(1) }
            }
        }
        flush()
        t.text = out
        val url = first
        if (url != null) t.setOnClickListener { open(t, url) }
    }

    /**
     * A `RichText` paragraph (ADR-040): its `runs`, each bold, italic,
     * underlined, struck, code or a link. A tap on a link tells Rust, which
     * runs the app's `open:` or opens it on the phone.
     */
    private fun runs(n: Node) {
        val t = n.view as TextView
        val list = try {
            org.json.JSONArray(n.props["runs"] as? String ?: return)
        } catch (_: org.json.JSONException) {
            return
        }
        val out = android.text.SpannableStringBuilder()
        var links = false
        val id = n.id
        for (k in 0 until list.length()) {
            val r = list.optJSONObject(k) ?: continue
            val text = r.optString("t")
            if (text.isEmpty()) continue
            val at = out.length
            out.append(text)
            val end = out.length
            fun span(o: Any) = out.setSpan(o, at, end, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            val bold = r.optBoolean("b")
            val italic = r.optBoolean("i")
            if (bold && italic) span(android.text.style.StyleSpan(android.graphics.Typeface.BOLD_ITALIC))
            else if (bold) span(android.text.style.StyleSpan(android.graphics.Typeface.BOLD))
            else if (italic) span(android.text.style.StyleSpan(android.graphics.Typeface.ITALIC))
            if (r.optBoolean("u")) span(android.text.style.UnderlineSpan())
            if (r.optBoolean("s")) span(android.text.style.StrikethroughSpan())
            if (r.optBoolean("c")) span(android.text.style.TypefaceSpan("monospace"))
            val href = if (r.has("a")) r.optString("a") else null
            if (href != null) {
                links = true
                span(object : android.text.style.ClickableSpan() {
                    override fun onClick(widget: View) {
                        val args = org.json.JSONArray().put(href).toString()
                        send { TwilaNative.nativeEvent(id, "open", args) }
                    }
                    override fun updateDrawState(ds: android.text.TextPaint) {
                        ds.color = PRIMARY
                        ds.isUnderlineText = true
                    }
                })
            }
        }
        t.text = out
        if (links) {
            t.movementMethod = android.text.method.LinkMovementMethod.getInstance()
            t.highlightColor = android.graphics.Color.TRANSPARENT
        }
    }

    /** A web address, `mailto:` or `tel:` in the app that opens it. */
    private fun open(v: View, url: String) {
        try {
            v.context.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(url)))
        } catch (_: android.content.ActivityNotFoundException) {}
    }

    private fun textStyle(n: Node) {
        val t = n.view as TextView
        val style = (n.props["style"] as? Tok)?.name
        val (builtSize, builtBold, builtColor) = builtin(style)
        val size = (n.props["fontSize"] as? Double)?.toFloat() ?: builtSize
        val weight = n.props["fontWeight"] as? String
        val bold = if (weight != null) weight == "bold" || weight == "semibold" else size >= 18f && builtBold
        val italic = n.props["italic"] == true
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
        val family = n.props["fontFamily"] as? String ?: ""
        if (family.isNotEmpty()) t.typeface = TextMeasurer.face(family, false, false)
        else t.typeface = if (weight == null && !italic) {
            if (bold) TextMeasurer.typeface(size) else Typeface.DEFAULT
        } else TextMeasurer.typeface(bold, italic)
        // A font file has one face: bold and italic are made up, as measured.
        t.paint.isFakeBoldText = family.isNotEmpty() && bold
        t.paint.textSkewX = if (family.isNotEmpty() && italic) -0.25f else 0f
        // `tracking:` is in points; Android counts in the text's own size.
        val room = ((n.props["tracking"] as? Double) ?: 0.0).toFloat()
        t.letterSpacing = if (room == 0f) 0f else room * density / t.textSize
        t.setTextColor(color(n.props["color"]) ?: color(n.props["style"]) ?: builtColor)
    }

    private fun builtin(style: String?): Triple<Float, Boolean, Int> = when (style) {
        "display" -> Triple(40f, true, INK)
        "title" -> Triple(28f, true, INK)
        "score" -> Triple(24f, true, INK)
        "headline" -> Triple(18f, true, INK)
        "caption" -> Triple(12f, false, MUTED)
        "muted" -> Triple(16f, false, MUTED)
        else -> Triple(16f, false, INK)
    }

    private fun color(v: Any?): Int? = when (v) {
        is Col -> try { Color.parseColor(v.hex) } catch (_: IllegalArgumentException) { null }
        is Tok -> when (v.name) {
            "primary" -> PRIMARY
            "success" -> SUCCESS
            "danger", "error" -> DANGER
            "warning" -> WARN
            "muted", "secondary" -> MUTED
            "surface" -> SURFACE
            // No blur of what's behind a view: a see-through surface.
            "material" -> (SURFACE and 0x00FFFFFF) or (0xD9 shl 24)
            "background" -> BG
            "line", "border" -> LINE
            "text", "ink" -> INK
            "onPrimary" -> ON_PRIMARY
            else -> NAMED[v.name]
        }
        else -> null
    }

    // ----------------------------------------------------------- structure

    private fun loadImage(n: Node, source: String, widthDp: Float) {
        val v = n.view as TwilaImage
        if (source.isEmpty() || v.tag == source) return
        ImageLoader.load(context, source, v, dp(widthDp))
    }

    /** `autofill:` as the platform's autofill hint. */
    private fun autofillHint(name: String?): String? = when (name) {
        "name" -> View.AUTOFILL_HINT_NAME
        "email" -> View.AUTOFILL_HINT_EMAIL_ADDRESS
        "phone" -> View.AUTOFILL_HINT_PHONE
        "username" -> View.AUTOFILL_HINT_USERNAME
        "password" -> View.AUTOFILL_HINT_PASSWORD
        "newPassword" -> "newPassword"
        "oneTimeCode" -> "smsOTPCode"
        "address" -> View.AUTOFILL_HINT_POSTAL_ADDRESS
        "postalCode" -> View.AUTOFILL_HINT_POSTAL_CODE
        else -> null
    }

    /** `TextField(keyboard:, secure:)`: the keyboard it brings up. */
    private fun inputType(n: Node, e: EditText) {
        if (n.kind != "TextField") return
        val secure = n.props["secure"] == true
        e.inputType = when ((n.props["keyboard"] as? Tok)?.name) {
            "number" -> android.text.InputType.TYPE_CLASS_NUMBER or
                (if (secure) android.text.InputType.TYPE_NUMBER_VARIATION_PASSWORD else 0)
            "decimal" -> android.text.InputType.TYPE_CLASS_NUMBER or android.text.InputType.TYPE_NUMBER_FLAG_DECIMAL
            "phone" -> android.text.InputType.TYPE_CLASS_PHONE
            "email" -> android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
            else -> android.text.InputType.TYPE_CLASS_TEXT or
                (if (secure) android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD else 0)
        }
        e.transformationMethod = if (secure) android.text.method.PasswordTransformationMethod.getInstance() else null
        // Password input types switch to a monospace face: keep the app's.
        e.typeface = Typeface.DEFAULT
    }

    private fun segmentedIn(n: Node): Boolean =
        n.kind == "Picker" && (n.props["style"] as? Tok)?.name == "segmented" ||
            n.children.any { c -> nodes[c]?.let { segmentedIn(it) } == true }

    /** `Picker(style: .segmented)`: the choices side by side, one selected. */
    private fun segmented(n: Node, options: List<String>, selected: Int) {
        val frame = n.view as FrameLayout
        n.message?.visibility = View.GONE
        var row = n.segments
        if (row == null || row.childCount != options.size ||
            options.indices.any { (row!!.getChildAt(it) as TextView).text != options[it] }
        ) {
            row?.let { frame.removeView(it) }
            row = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                background = rounded(FIELD, LINE, dp(9f).toFloat())
                setPadding(dp(3f), dp(3f), dp(3f), dp(3f))
            }
            options.forEachIndexed { i, o ->
                row.addView(TextView(context).apply {
                    text = o
                    gravity = android.view.Gravity.CENTER
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
                    // Centred in the 32 dp control, with no room kept above for accents.
                    includeFontPadding = false
                    isSingleLine = true
                    setOnClickListener { send { TwilaNative.changeNumber(n.id, i.toDouble()) } }
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f))
            }
            frame.addView(row, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
            n.segments = row
        }
        for (k in 0 until row.childCount) {
            val b = row.getChildAt(k) as TextView
            val on = k == selected
            b.background = if (on) rounded(SURFACE, LINE, dp(7f).toFloat()) else null
            b.setTextColor(if (on) INK else MUTED)
            b.setTypeface(null, if (on) Typeface.BOLD else Typeface.NORMAL)
        }
    }

    /** `Screen(search: $q)`: a search field under the title. */
    private fun searchField(n: Node, text: String?) {
        val bar = n.title?.parent as? LinearLayout ?: return
        var field = bar.findViewWithTag<EditText>("search")
        if (text == null) {
            field?.let { bar.removeView(it) }
            return
        }
        if (field == null) {
            field = EditText(context).apply {
                tag = "search"
                hint = "Search"
                isSingleLine = true
                imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                setTextColor(INK)
                setHintTextColor(MUTED)
                background = rounded(FIELD, LINE)
                setPadding(dp(12f), dp(8f), dp(12f), dp(8f))
                val glass = IconDrawable(MUTED).apply { name = "magnifyingglass"; setBounds(0, 0, dp(20f), dp(20f)) }
                setCompoundDrawablesRelative(glass, null, null, null)
                compoundDrawablePadding = dp(8f)
            }
            field.addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (!n.updating) send { TwilaNative.changeText(n.id, s.toString()) }
                }
            })
            bar.addView(field, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(40f)).apply { topMargin = dp(8f) })
        }
        if (field.text.toString() != text) {
            n.updating = true
            field.setText(text)
            n.updating = false
        }
    }

    /** `Scroll(.horizontal, paging:)`: the content runs on sideways. */
    private fun sideways(n: Node) {
        val frame = n.view as FrameLayout
        val content = n.slot ?: return
        val horizontal = (n.props["axis"] as? Tok)?.name == "horizontal"
        val paging = n.props["paging"] == true
        val inner = frame.getChildAt(0)
        val want = when {
            !horizontal && inner is ScrollView -> return
            horizontal && inner is PagingScroll -> { inner.paging = paging; return }
            horizontal -> PagingScroll(context).also { it.paging = paging; it.isHorizontalScrollBarEnabled = false }
            else -> ScrollView(context)
        }
        (content.parent as? ViewGroup)?.removeView(content)
        frame.removeAllViews()
        want.addView(content, ViewGroup.LayoutParams(
            if (horizontal) ViewGroup.LayoutParams.WRAP_CONTENT else ViewGroup.LayoutParams.MATCH_PARENT,
            if (horizontal) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT,
        ))
        frame.addView(want, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
    }

    /** A swiped row's actions in a menu by the row; the row comes back. */
    private fun rowActions(list: Int, row: View, index: Int) {
        val actions = TwilaNative.rowActions(list, index).split('\n').filter { it.isNotEmpty() }
        if (actions.isEmpty()) return
        val menu = android.widget.PopupMenu(context, row, android.view.Gravity.END)
        actions.forEachIndexed { k, a ->
            val (label, style) = a.split('\t').let { it[0] to it.getOrElse(1) { "standard" } }
            val title = if (style == "destructive") {
                android.text.SpannableString(label).apply {
                    setSpan(android.text.style.ForegroundColorSpan(DANGER), 0, label.length, 0)
                }
            } else label
            menu.menu.add(0, k, k, title)
        }
        menu.setOnMenuItemClickListener { item ->
            send { TwilaNative.rowAction(list, index, item.itemId) }
            true
        }
        menu.show()
    }

    /** A picker's choices in a native dialog; the runtime gets the index. */
    private fun pick(n: Node) {
        val options = (n.props["options"] as? String)?.split('\n')?.toTypedArray() ?: return
        val i = ((n.props["selected"] as? Double) ?: -1.0).toInt()
        android.app.AlertDialog.Builder(context, dialogTheme())
            .setTitle(n.props["label"] as? String ?: "")
            .setSingleChoiceItems(options, i) { d, which ->
                d.dismiss()
                send { TwilaNative.changeNumber(n.id, which.toDouble()) }
            }
            .show()
    }

    /** The system's date dialog, its time dialog, or one then the other. */
    private fun pickDate(n: Node) {
        val shows = (n.props["shows"] as? Tok)?.name ?: "date"
        val cal = java.util.Calendar.getInstance()
        cal.timeInMillis = (((n.props["date"] as? Double) ?: 0.0) * 1000).toLong()
        val done = {
            val secs = cal.timeInMillis / 1000.0
            // The runtime doesn't echo a control's own change.
            set(n, "date", secs)
            send { TwilaNative.changeNumber(n.id, secs) }
        }
        val time = {
            android.app.TimePickerDialog(context, dialogTheme(), { _, h, min ->
                // Keep the date; change the time of day.
                cal.set(java.util.Calendar.HOUR_OF_DAY, h)
                cal.set(java.util.Calendar.MINUTE, min)
                cal.set(java.util.Calendar.SECOND, 0)
                cal.set(java.util.Calendar.MILLISECOND, 0)
                done()
            }, cal.get(java.util.Calendar.HOUR_OF_DAY), cal.get(java.util.Calendar.MINUTE),
                android.text.format.DateFormat.is24HourFormat(context)).show()
        }
        if (shows == "time") return time()
        android.app.DatePickerDialog(context, dialogTheme(), { _, y, m, d ->
            // Keep the time of day; change the date.
            cal.set(y, m, d)
            if (shows == "dateAndTime") time() else done()
        }, cal.get(java.util.Calendar.YEAR), cal.get(java.util.Calendar.MONTH), cal.get(java.util.Calendar.DAY_OF_MONTH)).show()
    }

    /** Listening for a long press takes every touch, so a tap or a drag
     *  would never reach the component round a view with `menu:`. Where one
     *  listens, it hears the touch, and opens the menu when it's held. */
    @android.annotation.SuppressLint("ClickableViewAccessibility")
    private fun heldByListener(v: View) {
        v.setOnTouchListener { _, e ->
            if (e.actionMasked == android.view.MotionEvent.ACTION_DOWN) {
                var up = v.parent as? View
                while (up != null && up !in listening) up = up.parent as? View
                if (up != null) {
                    v.isLongClickable = false
                    // TalkBack's own long press still works.
                    v.post { v.isLongClickable = true }
                }
            }
            false
        }
    }

    /** The innermost view with a `menu:` at a point in `n`. */
    private fun menuAt(n: Node, x: Float, y: Float): Node? {
        for (id in n.children.reversed()) {
            val c = nodes[id] ?: continue
            if (c.kind == "ContextMenu" || !c.view.isShown) continue
            val at = android.graphics.Rect()
            if (c.view.getGlobalVisibleRect(at) && at.contains(x.toInt(), y.toInt())) {
                menuAt(c, x, y)?.let { return it }
            }
        }
        return n.takeIf { it.id in menus }
    }

    /** A menu's buttons, as a native popup; picking one taps it. */
    private fun menu(n: Node) {
        val popup = android.widget.PopupMenu(themed(), n.view)
        for ((i, child) in n.children.withIndex()) {
            val label = nodes[child]?.props?.get("label") as? String ?: continue
            popup.menu.add(0, child, i, label)
        }
        popup.setOnMenuItemClickListener { item -> send { TwilaNative.tap(item.itemId) }; true }
        popup.show()
    }

    /** The tab bar: a button per tab, labelled by its screen's title. */
    /** Show tab [index] of the `Tabs` node [id], as tapping it would (`twila drive`). */
    fun selectTab(id: Int, index: Int) {
        val n = nodes[id] ?: return
        if (n.kind != "Tabs") return
        n.selected = index
        tabBar(n)
        // As a finger's pick: `Tabs(selection: $tab)` hears of it, and with
        // `stacks: true` the runtime shows that tab's stack.
        send { TwilaNative.tabShown(n.id, index) }
        if (n.props.containsKey("selection")) send { TwilaNative.changeNumber(n.id, index.toDouble()) }
        settleStack()
    }

    /** A tab's label: the title of the first `Screen` in it (the tab
     *  itself, or one inside a component like `HomeTab()`). */
    private fun tabTitle(id: Int): String? {
        val n = nodes[id] ?: return null
        // `Tab("Home")` names its tab; else the first screen in it does.
        if (n.kind == "Tab" || n.kind == "Screen") return n.props["title"] as? String
        for (c in n.children) tabTitle(c)?.let { return it }
        return null
    }

    /** The `Tabs` whose bar shows a label from node [id], if any. */
    private fun tabsAbove(id: Int): Node? {
        var at = nodes[id]?.parent ?: 0
        while (true) {
            val p = nodes[at] ?: return null
            if (p.kind == "Tabs") return p
            at = p.parent
        }
    }

    private fun firstScroll(v: View): ScrollView? {
        if (v is ScrollView && v.visibility == View.VISIBLE) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) firstScroll(v.getChildAt(i))?.let { return it }
        return null
    }

    private fun tabBar(n: Node) {
        val bar = n.bar ?: return
        bar.removeAllViews()
        n.selected = n.selected.coerceIn(0, maxOf(0, n.children.size - 1))
        for ((i, child) in n.children.withIndex()) {
            // As a Material 3 navigation bar: the icon over the label, a
            // pill behind the picked tab's icon.
            val on = i == n.selected
            val icon = nodes[child]?.props?.get("icon") as? String
            val tab = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setOnClickListener {
                    if (n.selected == i) {
                        // The tab showing, tapped again: back to its first
                        // screen (`Tabs(stacks: true)`), else to its top.
                        val stacked = n === stackTabs() && stack.any { id -> nodes[id]?.let { tabOf(it) } == i }
                        if (stacked) send { TwilaNative.tabAgain(n.id) }
                        else nodes[child]?.view?.let { firstScroll(it) }?.smoothScrollTo(0, 0)
                        return@setOnClickListener
                    }
                    n.selected = i
                    tabBar(n)
                    // With `stacks: true`, the runtime shows that tab's stack.
                    send { TwilaNative.tabShown(n.id, i) }
                    settleStack()
                    // `Tabs(selection: $tab)` hears of it.
                    if (n.props.containsKey("selection")) send { TwilaNative.changeNumber(n.id, i.toDouble()) }
                }
            }
            if (icon != null) {
                val pill = FrameLayout(context).apply {
                    background = if (on) GradientDrawable().apply {
                        cornerRadius = dp(14f).toFloat()
                        setColor(ColorUtils.setAlphaComponent(PRIMARY, 0x24))
                    } else null
                }
                pill.addView(ImageView(context).apply {
                    setImageDrawable(IconDrawable(if (on) PRIMARY else MUTED).also { it.name = icon })
                }, FrameLayout.LayoutParams(dp(22f), dp(22f), Gravity.CENTER))
                tab.addView(pill, LinearLayout.LayoutParams(dp(56f), dp(28f)))
                // `Tab(badge: "3")`: a small count on the icon's corner.
                (nodes[child]?.props?.get("badge") as? String)?.let { b ->
                    pill.addView(TextView(context).apply {
                        text = b
                        gravity = Gravity.CENTER
                        setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
                        setTypeface(Typeface.DEFAULT_BOLD)
                        setTextColor(Color.WHITE)
                        minWidth = dp(16f)
                        setPadding(dp(4f), 0, dp(4f), 0)
                        background = GradientDrawable().apply { cornerRadius = dp(8f).toFloat(); setColor(DANGER) }
                    }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(16f), Gravity.TOP or Gravity.END))
                }
            }
            tab.addView(TextView(context).apply {
                text = tabTitle(child) ?: "Tab ${i + 1}"
                gravity = Gravity.CENTER
                isSingleLine = true
                setTextSize(TypedValue.COMPLEX_UNIT_SP, if (icon != null) 12f else 14f)
                setTypeface(if (on) Typeface.DEFAULT_BOLD else Typeface.DEFAULT)
                setTextColor(if (on) PRIMARY else MUTED)
            })
            bar.addView(tab, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f))
            nodes[child]?.view?.visibility = if (i == n.selected) View.VISIBLE else View.GONE
        }
    }

    /** A sheet over the screen while `isPresented`; closing it says so. */
    private fun showSheet(n: Node, show: Boolean) {
        if (show && n.dialog == null) {
            val d = android.app.Dialog(context, dialogTheme())
            (n.view.parent as? ViewGroup)?.removeView(n.view)
            val scroll = ScrollView(context).apply { addView(n.view) }
            d.setContentView(scroll)
            d.window?.apply {
                setGravity(Gravity.BOTTOM)
                setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
                setBackgroundDrawable(rounded(BG))
            }
            d.setOnDismissListener {
                if (n.dialog === d) {
                    n.dialog = null
                    if (n.props["isPresented"] == true) send { TwilaNative.changeBool(n.id, false) }
                }
            }
            n.dialog = d
            d.show()
        } else if (!show) {
            n.dialog?.let { n.dialog = null; it.dismiss() }
        }
    }

    private fun showAlert(n: Node, show: Boolean) {
        if (show && n.dialog == null) {
            val d = android.app.AlertDialog.Builder(context, dialogTheme())
                .setTitle(n.props["title"] as? String ?: "")
                .setMessage(n.props["message"] as? String ?: "")
                .setPositiveButton("OK", null)
                .create()
            d.setOnDismissListener {
                if (n.dialog === d) {
                    n.dialog = null
                    send { TwilaNative.changeBool(n.id, false) }
                }
            }
            n.dialog = d
            d.show()
        } else if (!show) {
            n.dialog?.let { n.dialog = null; it.dismiss() }
        }
    }

    // ----------------------------------------------------------------- tree

    private fun insert(parent: Int, index: Int, child: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        if (c.kind == "ContextMenu") {
            // `menu:`: a popup of its buttons on a long press.
            p.children.add(index.coerceAtMost(p.children.size), child)
            c.parent = parent
            if (menus.add(parent)) {
                p.view.setOnLongClickListener { showMenu(p) }
                heldByListener(p.view)
            }
            return
        }
        if (c.kind == "Sheet" || p.kind == "Menu") {
            // Shown in a dialog or a popup, not in the parent.
            p.children.add(index.coerceAtMost(p.children.size), child)
            c.parent = parent
            return
        }
        if (c.kind == "Bar" && p.bars != null) {
            // Over the content: it doesn't scroll with it.
            (c.view.parent as? ViewGroup)?.removeView(c.view)
            p.bars?.addView(c.view)
            p.children.add(index.coerceAtMost(p.children.size), child)
            c.parent = parent
            backButtons()
            return
        }
        val slot = p.slot ?: return
        (c.view.parent as? ViewGroup)?.removeView(c.view)
        slot.addView(c.view, slotIndex(p, slot, index))
        p.children.add(index.coerceAtMost(p.children.size), child)
        c.parent = parent
        // `transition:`: it comes in, if what it joins is on screen.
        val t = (c.props["transition"] as? Tok)?.name
        if (t != null && t != "instant" && slot.isAttachedToWindow && motion()) {
            offstage(c.view, t)
            val k = ((c.props["scale"] as? Double) ?: 1.0).toFloat()
            val at = c.props["offset"] as? Pair<*, *>
            c.view.animate().alpha(opacity(c))
                .translationX(dp(((at?.first as? Double) ?: 0.0).toFloat()).toFloat())
                .translationY(dp(((at?.second as? Double) ?: 0.0).toFloat()).toFloat())
                .scaleX(k).scaleY(k)
                .setDuration(300).setInterpolator(android.view.animation.DecelerateInterpolator()).start()
        }
        if (p.kind == "Tabs") tabBar(p) else if (c.kind == "Screen" || c.kind == "Tab") tabsAbove(child)?.let { tabBar(it) }
    }

    private fun remove(parent: Int, child: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        val slot = p.slot
        if (parent == rootId && child == stack.lastOrNull() && slot != null && slot.width > 0) {
            // The screen showing goes the way it came, once the batch is in
            // and the screen it uncovers is known (`settleStack`). Its
            // shared views are caught now, while they're still known.
            leaving?.let { exit(it, it.move) }
            leaving = Leaving(c.view, slot, style(c).second, platformMove(c), catchShared(c.view))
            if (overlays(c)) scrim?.animate()?.alpha(0f)?.setDuration(250)?.start()
        } else if ((c.props["transition"] as? Tok)?.name.let { it != null && it != "instant" } &&
            slot != null && c.view.isAttachedToWindow && motion()
        ) {
            // `transition:`: it goes the way it came, then goes.
            val v = c.view
            v.isEnabled = false
            val (dx, dy, sc) = offsets((c.props["transition"] as Tok).name)
            v.animate().alpha(0f).translationX(dx).translationY(dy).scaleX(sc).scaleY(sc).setDuration(200)
                .setInterpolator(android.view.animation.AccelerateInterpolator())
                .withEndAction { slot.removeView(v) }.start()
        } else {
            slot?.removeView(c.view)
        }
        p.children.remove(child)
        forget(child)
        if (p.kind == "Tabs") tabBar(p)
    }

    private fun forget(id: Int) {
        val n = nodes.remove(id) ?: return
        menus.remove(id)
        n.dialog?.let { n.dialog = null; it.dismiss() }
        // Only apps with a `Map` carry MapLibre: don't touch TwilaMap otherwise.
        if (n.kind == "Map") (n.view as? TwilaMap)?.release()
        for (c in n.children) forget(c)
    }

    private fun move(parent: Int, child: Int, index: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        val slot = p.slot ?: return
        slot.removeView(c.view)
        p.children.remove(child)
        slot.addView(c.view, slotIndex(p, slot, index))
        p.children.add(index.coerceAtMost(p.children.size), child)
    }

    /** Where the child at `index` goes in the slot: before the next
     *  sibling's view, else last. The slot can hold views that aren't
     *  nodes: a banner's message, the scrim, a screen still leaving. */
    private fun slotIndex(p: Node, slot: ViewGroup, index: Int): Int {
        val next = p.children.getOrNull(index)?.let { nodes[it]?.view }?.let { slot.indexOfChild(it) } ?: -1
        return if (next >= 0) next else slot.childCount
    }

    private fun root(id: Int) {
        val n = nodes[id] ?: return
        rootId = id
        direction(n.props["rtl"] == true)
        stack = emptyList()
        (n.view.parent as? ViewGroup)?.removeView(n.view)
        host.removeAllViews()
        host.addView(n.view, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
    }

    /** Run one native call and apply what it returns. */
    var onCall: ((ByteBuffer?) -> Unit)? = null

    /**
     * Ops being applied. Applying them can make another runtime call (a
     * listener that fires as a view is set up): that call waits in
     * `waiting` until these are done, so updates reach the views in the
     * order they were made.
     */
    private var applying = false
    private val waiting = ArrayDeque<() -> Unit>()

    /** Runs `work`, a runtime call and its ops, now or after the ops being applied. */
    internal fun inTurn(work: () -> Unit) {
        waiting.addLast(work)
        if (applying) return
        applying = true
        try {
            while (waiting.isNotEmpty()) waiting.removeFirst()()
        } finally {
            applying = false
        }
    }

    internal fun send(call: () -> ByteBuffer?) = inTurn { timed(call) }

    private fun timed(call: () -> ByteBuffer?) {
        val start = System.nanoTime()
        val cpu = android.os.Debug.threadCpuTimeNanos()
        val r = call()
        val mid = System.nanoTime()
        val midCpu = android.os.Debug.threadCpuTimeNanos()
        apply(r)
        val end = System.nanoTime()
        record(end - start)
        recordCpu(android.os.Debug.threadCpuTimeNanos() - cpu)
        if (end - start > 8_000_000) {
            android.util.Log.w(
                "Twila",
                "slow event: runtime %.1f ms (cpu %.1f), views %.1f ms (%d bytes)".format(
                    (mid - start) / 1e6, (midCpu - cpu) / 1e6, (end - mid) / 1e6, r?.limit() ?: 0,
                ),
            )
        }
        onCall?.invoke(r)
    }

    /**
     * A game frame: most give no ops, and those aren't events to time (a
     * frame that draws takes a few ms by design).
     */
    private fun frameCall(call: () -> ByteBuffer?) = inTurn {
        val r = call()
        if (r != null) {
            apply(r)
            onCall?.invoke(r)
        }
    }

    /** Forget every view: the runtime is about to send a whole new tree. */
    fun reset() {
        for (n in nodes.values) n.dialog?.let { n.dialog = null; it.dismiss() }
        nodes.clear()
        host.removeAllViews()
    }

    private fun dialogTheme() =
        if (dark) android.R.style.Theme_Material_Dialog_Alert else android.R.style.Theme_Material_Light_Dialog_Alert

    private fun themed() = android.view.ContextThemeWrapper(
        context,
        if (dark) android.R.style.Theme_Material else android.R.style.Theme_Material_Light,
    )

    companion object {
        /**
         * Ops as a buffer of their own. The runtime's buffer points into
         * memory its next call replaces, and applying ops can make one.
         */
        fun owned(b: ByteBuffer?): ByteBuffer? {
            if (b == null || !b.isDirect) return b
            val src = b.duplicate()
            src.position(0)
            val copy = ByteBuffer.allocate(src.remaining())
            copy.put(src)
            copy.flip()
            return copy
        }

        /** Props the renderer places and paints itself, even for a native view. */
        private val LAYOUT = setOf("background", "radius", "border", "shadow", "dashed", "padding", "gap", "grow", "width", "height", "align", "justify")

        var dark = false
            private set
        var INK = 0; private set
        var MUTED = 0; private set
        var LINE = 0; private set
        var SURFACE = 0; private set
        /** Theme colours by name (`.mine`), for backgrounds and text. */
        var NAMED: MutableMap<String, Int> = mutableMapOf(); private set
        var BG = 0; private set
        var FIELD = 0; private set
        var PRIMARY = 0; private set
        var ON_PRIMARY = 0; private set
        var DANGER = 0; private set
        var SUCCESS = 0; private set
        var WARN = 0; private set
        var INFO_BG = 0; private set
        var ERROR_BG = 0; private set
        var SUCCESS_BG = 0; private set
        var WARN_BG = 0; private set

        init { applyPalette(false, "") }

        /**
         * The built-in colors for light or dark mode, then the app theme's
         * ("name #hex" per line): `primary`, `danger`, `success`, `warning`,
         * `muted`, `text`, `background`, `surface` and `line` replace ours.
         */
        fun applyPalette(isDark: Boolean, theme: String) {
            dark = isDark
            fun c(light: String, darkHex: String) = Color.parseColor(if (isDark) darkHex else light)
            INK = c("#1D1D1B", "#ECEAE4")
            MUTED = c("#6B6A66", "#A8A6A0")
            LINE = c("#E4E2DC", "#3A3936")
            SURFACE = c("#F7F6F3", "#232322")
            BG = c("#FFFFFF", "#121212")
            FIELD = c("#FFFFFF", "#1C1C1B")
            PRIMARY = c("#0B6E4F", "#3DDC97")
            ON_PRIMARY = c("#FFFFFF", "#00311B")
            DANGER = c("#B3261E", "#F2B8B5")
            SUCCESS = c("#1E7A46", "#7DD3A0")
            WARN = c("#8A5A00", "#F5C26B")
            INFO_BG = c("#EEF4FF", "#1E2A3D")
            ERROR_BG = c("#FDECEA", "#3B1F1D")
            SUCCESS_BG = c("#E6F4EA", "#1C3326")
            WARN_BG = c("#FFF4E0", "#3A2E14")
            NAMED = mutableMapOf()
            for (line in theme.lines()) {
                val parts = line.trim().split(' ')
                if (parts.size != 2) continue
                val col = try { Color.parseColor(parts[1]) } catch (_: IllegalArgumentException) { continue }
                NAMED[parts[0]] = col
                when (parts[0]) {
                    "primary" -> PRIMARY = col
                    "danger", "error" -> DANGER = col
                    "success" -> SUCCESS = col
                    "warning" -> WARN = col
                    "muted", "secondary" -> MUTED = col
                    "text", "ink" -> INK = col
                    "background" -> { BG = col; FIELD = col }
                    "surface" -> SURFACE = col
                    "line", "border" -> LINE = col
                    "onPrimary" -> ON_PRIMARY = col
                }
            }
        }
    }
}

/** A sideways scroll that settles on whole pages when [paging]. */
internal class PagingScroll(context: Context) : android.widget.HorizontalScrollView(context) {
    var paging = false
    private var flung = false

    override fun fling(velocityX: Int) {
        if (!paging || width == 0) return super.fling(velocityX)
        flung = true
        val page = scrollX / width + if (velocityX > 0) 1 else 0
        smoothScrollTo(page * width, 0)
    }

    override fun onTouchEvent(ev: android.view.MotionEvent): Boolean {
        if (ev.action == android.view.MotionEvent.ACTION_DOWN) flung = false
        val r = super.onTouchEvent(ev)
        val up = ev.action == android.view.MotionEvent.ACTION_UP || ev.action == android.view.MotionEvent.ACTION_CANCEL
        // A slow drag that wasn't flung: settle on the nearest page.
        if (paging && up && !flung && width > 0) smoothScrollTo(((scrollX + width / 2) / width) * width, 0)
        return r
    }
}

/** `Skeleton(lines:)`: grey bars where text will be, the last one shorter,
 *  pulsing (still when animations are off). TalkBack says "Loading". */
/** Marks a `Screen`'s own view: a field looks for the next one inside it. */
/** Props that change what TalkBack says. */
private val A11Y = setOf("says", "hint", "role", "gestures", "style")

internal const val SCREEN_TAG = "twila.screen"

/** A field's `error:`: this size, this far under the box (twila-layout's
 * `FIELD_ERROR_FONT` and `FIELD_ERROR_GAP`). */
internal const val FIELD_ERROR_FONT = 13f
internal const val FIELD_ERROR_GAP = 4f

/** `TextField`: its box, and its `error:` under it. */
internal class TwilaField(context: android.content.Context) : ViewGroup(context) {
    val edit = EditText(context)
    val message = TextView(context).apply {
        visibility = View.GONE
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    init {
        addView(edit)
        addView(message)
    }

    override fun onMeasure(w: Int, h: Int) {
        setMeasuredDimension(MeasureSpec.getSize(w), MeasureSpec.getSize(h))
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val width = r - l
        val gap = (FIELD_ERROR_GAP * resources.displayMetrics.density).toInt()
        var room = 0
        if (message.visibility == View.VISIBLE) {
            message.measure(
                MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED),
            )
            room = message.measuredHeight + gap
        }
        val box = (b - t - room).coerceAtLeast(0)
        edit.measure(
            MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(box, MeasureSpec.EXACTLY),
        )
        edit.layout(0, 0, width, box)
        if (room > 0) message.layout(0, box + gap, width, box + gap + message.measuredHeight)
    }

    /** The next field on this screen, in the order they're written. */
    fun next(): TwilaField? {
        var root: View = this
        while (root.tag != SCREEN_TAG) root = (root.parent as? View) ?: break
        val all = ArrayList<TwilaField>()
        fun walk(v: View) {
            if (v.visibility != View.VISIBLE) return
            if (v is TwilaField) { all.add(v); return }
            if (v is ViewGroup) for (i in 0 until v.childCount) walk(v.getChildAt(i))
        }
        walk(root)
        val i = all.indexOf(this)
        return if (i >= 0 && i + 1 < all.size) all[i + 1] else null
    }
}

internal class SkeletonView(context: android.content.Context, color: Int) : View(context) {
    var lines = 1
        set(v) { field = v; invalidate() }
    private val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { this.color = color }
    private val d = resources.displayMetrics.density
    private val pulse = android.animation.ObjectAnimator.ofFloat(this, "alpha", 1f, 0.45f).apply {
        duration = 800
        repeatMode = android.animation.ValueAnimator.REVERSE
        repeatCount = android.animation.ValueAnimator.INFINITE
    }

    init { contentDescription = "Loading" }

    override fun onAttachedToWindow() { super.onAttachedToWindow(); pulse.start() }
    override fun onDetachedFromWindow() { pulse.cancel(); alpha = 1f; super.onDetachedFromWindow() }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val line = 16f * d
        val gap = 8f * d
        for (i in 0 until lines) {
            val w = if (i == lines - 1 && lines > 1) width * 0.6f else width.toFloat()
            val top = i * (line + gap)
            canvas.drawRoundRect(0f, top, w, top + line, 6f * d, 6f * d, paint)
        }
    }
}

/** The glyph for an SF Symbol name; a variant the table lacks draws as its
 *  base (`doc.text` as `doc`, `star.circle.fill` as `star`). */
internal fun glyph(name: String?): String? {
    var n = name ?: return null
    while (true) {
        Icons.PATHS[n]?.let { return it }
        val dot = n.lastIndexOf('.')
        if (dot < 0) return null
        n = n.substring(0, dot)
    }
}

/** An `Icon`: the glyph for an SF Symbol name (Icons.kt, 24x24 path data)
 *  scaled to its bounds and filled with [color]. An unknown name draws
 *  nothing. */
/** `Video`: the system player with its controls, in the layout's frame.
 *  It pauses when it leaves the screen. */
internal class TwilaVideo(context: android.content.Context) : FrameLayout(context) {
    private val video = android.widget.VideoView(context)
    private val controls = android.widget.MediaController(context)
    private var player: android.media.MediaPlayer? = null
    private var pending = false

    var source: String? = null
        set(v) { if (v != field) { field = v; pending = true; post { load() } } }
    var autoplay = false
        set(v) { field = v; player?.let { apply(it) } }
    var loops = false
        set(v) { field = v; player?.isLooping = v }

    init {
        setBackgroundColor(android.graphics.Color.BLACK)
        addView(video, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT, android.view.Gravity.CENTER))
        controls.setAnchorView(this)
        video.setMediaController(controls)
        video.setOnPreparedListener { mp ->
            player = mp
            apply(mp)
            if (autoplay) video.start() else video.seekTo(1)
        }
    }

    private fun apply(mp: android.media.MediaPlayer) {
        mp.isLooping = loops
        // Playing by itself, it starts muted: sound only when asked for.
        val v = if (autoplay) 0f else 1f
        try { mp.setVolume(v, v) } catch (_: IllegalStateException) {}
    }

    private fun load() {
        if (!pending) return
        pending = false
        player = null
        val s = source ?: return
        val scheme = android.net.Uri.parse(s).scheme?.lowercase()
        if (scheme == "http" || scheme == "https") {
            video.setVideoURI(android.net.Uri.parse(s))
        } else if (s.startsWith("/")) {
            // A file the phone gave: a video filmed or picked.
            video.setVideoPath(s)
        } else {
            val dir = TwilaBridge.assetsDir ?: return
            video.setVideoPath(java.io.File(dir, s).path)
        }
    }

    override fun onDetachedFromWindow() {
        if (video.isPlaying) video.pause()
        controls.hide()
        super.onDetachedFromWindow()
    }
}

/** `Image`: a soft pulse while it loads, the picture faded in, or a
 *  picture glyph if it couldn't load. */
internal class TwilaImage(context: android.content.Context) : ImageView(context) {
    /** `Fit`: contain, cover or fill. */
    var fit = "cover"
        set(v) { field = v; if (drawable !is IconDrawable) scaleType = mode() }
    private val pulse = android.animation.ObjectAnimator.ofFloat(this, "alpha", 1f, 0.55f).apply {
        duration = 800
        repeatMode = android.animation.ValueAnimator.REVERSE
        repeatCount = android.animation.ValueAnimator.INFINITE
    }

    init {
        scaleType = mode()
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private fun mode() = when (fit) {
        "contain" -> ScaleType.FIT_CENTER
        "fill" -> ScaleType.FIT_XY
        else -> ScaleType.CENTER_CROP
    }

    private fun still() = android.provider.Settings.Global.getFloat(
        context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
    ) == 0f

    /** Its `opacity:`, which it comes back to after a pulse or a fade. */
    var solid = 1f
    /** Its picture is on the way. */
    var waiting = false
        private set

    /** Done fading in. */
    fun settle() {
        if (loaded) { animate().cancel(); alpha = solid }
    }

    fun loading() {
        loaded = false
        waiting = true
        surface(true)
        setImageDrawable(null)
        if (!still()) pulse.start()
    }

    /** No `background:` of its own: the surface shows only while there's no picture. */
    var placeholder = true
    /** A picture is showing. */
    var loaded = false
        private set

    private fun surface(on: Boolean) {
        if (!placeholder) return
        when (val bg = background) {
            is GradientDrawable -> bg.setColor(if (on) ViewRenderer.SURFACE else android.graphics.Color.TRANSPARENT)
            is android.graphics.drawable.ColorDrawable -> bg.color = if (on) ViewRenderer.SURFACE else android.graphics.Color.TRANSPARENT
            else -> {}
        }
    }

    fun show(b: android.graphics.Bitmap, fade: Boolean) {
        loaded = true
        waiting = false
        surface(false)
        pulse.cancel()
        alpha = solid
        scaleType = mode()
        setImageBitmap(b)
        if (fade && !still()) { alpha = 0f; animate().alpha(solid).setDuration(200).start() }
    }

    fun failed() {
        loaded = false
        waiting = false
        surface(true)
        pulse.cancel()
        alpha = solid
        scaleType = ScaleType.CENTER
        setImageDrawable(IconDrawable(ViewRenderer.MUTED).apply {
            name = "photo"
            size = (28 * resources.displayMetrics.density).toInt()
        })
    }

    /** `shadow:` in pixels, for a picture with no box of its own: it casts
     *  its own shape (a sticker's), as a layer's does on iOS. */
    var depth = 0f
        set(v) { if (v != field) { field = v; cast = null; invalidate() } }
    private var cast: android.graphics.Bitmap? = null
    private var castOf: Any? = null
    private val castAt = IntArray(2)
    private var castScale = 1f
    private val shade = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG or android.graphics.Paint.FILTER_BITMAP_FLAG)
        .apply { color = android.graphics.Color.argb(46, 0, 0, 0) }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val b = (drawable as? android.graphics.drawable.BitmapDrawable)?.bitmap
        if (depth > 0f && fit != "cover" && b != null && loaded) {
            val m = FloatArray(9).also { imageMatrix.getValues(it) }
            val shown = m[android.graphics.Matrix.MSCALE_X]
            if (cast == null || castOf !== b) {
                // Blurred small: nobody sees the pixels of a shadow.
                castScale = minOf(1f, 256f / maxOf(b.width, b.height))
                val small = android.graphics.Bitmap.createScaledBitmap(
                    b, maxOf(1, (b.width * castScale).toInt()), maxOf(1, (b.height * castScale).toInt()), true,
                )
                val soft = (depth * 1.5f / shown * castScale).coerceAtLeast(0.5f)
                val blur = android.graphics.Paint().apply {
                    maskFilter = android.graphics.BlurMaskFilter(soft, android.graphics.BlurMaskFilter.Blur.NORMAL)
                }
                cast = small.extractAlpha(blur, castAt)
                castOf = b
            }
            canvas.save()
            canvas.translate(paddingLeft.toFloat(), paddingTop + depth)
            canvas.concat(imageMatrix)
            canvas.scale(1 / castScale, 1 / castScale)
            cast?.let { canvas.drawBitmap(it, castAt[0].toFloat(), castAt[1].toFloat(), shade) }
            canvas.restore()
        }
        super.onDraw(canvas)
    }

    override fun onDetachedFromWindow() { pulse.cancel(); super.onDetachedFromWindow() }
}

internal class IconDrawable(color: Int) : android.graphics.drawable.Drawable() {
    private val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { this.color = color }
    private var path: android.graphics.Path? = null
    private val drawn = android.graphics.Path()
    private val m = android.graphics.Matrix()

    var name: String? = null
        set(v) {
            field = v
            path = glyph(v)?.let { androidx.core.graphics.PathParser.createPathFromPathData(it) }
            invalidateSelf()
        }
    var color: Int
        get() = paint.color
        set(v) { paint.color = v; invalidateSelf() }
    /** Its size when it has one of its own (a placeholder glyph); else it fills its bounds. */
    var size = -1
    override fun getIntrinsicWidth() = size
    override fun getIntrinsicHeight() = size

    override fun draw(canvas: android.graphics.Canvas) {
        val p = path ?: return
        val b = bounds
        val side = minOf(b.width(), b.height()).toFloat()
        m.setScale(side / 24f, side / 24f)
        m.postTranslate(b.left + (b.width() - side) / 2f, b.top + (b.height() - side) / 2f)
        p.transform(m, drawn)
        canvas.drawPath(drawn, paint)
    }
    override fun setAlpha(alpha: Int) { paint.alpha = alpha }
    override fun setColorFilter(cf: android.graphics.ColorFilter?) { paint.colorFilter = cf }
    @Deprecated("Deprecated in Java")
    override fun getOpacity() = android.graphics.PixelFormat.TRANSLUCENT
}

/** A shared view in flight (`shared:`): the picture it left as, fading into
 *  the one it lands as, inside its corners. */
internal class Flight(
    context: android.content.Context,
    private val from: android.graphics.Bitmap,
    private val to: android.graphics.Bitmap,
) : View(context) {
    var t = 0f
    var radius = 0f
    private val paint = android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)
    private val box = android.graphics.RectF()
    private val clip = android.graphics.Path()

    override fun onDraw(canvas: android.graphics.Canvas) {
        box.set(0f, 0f, width.toFloat(), height.toFloat())
        clip.reset()
        clip.addRoundRect(box, radius, radius, android.graphics.Path.Direction.CW)
        canvas.save()
        canvas.clipPath(clip)
        paint.alpha = ((1f - t) * 255).toInt()
        canvas.drawBitmap(from, null, box, paint)
        paint.alpha = (t * 255).toInt()
        canvas.drawBitmap(to, null, box, paint)
        canvas.restore()
    }
}

/** `WebView`: `headers:` go with every page it opens on the site of its
 *  `url` (same scheme, host and port), not only the first, and never to
 *  another site (ADR-050). */
class TwilaWebView(c: android.content.Context) : android.webkit.WebView(c) {
    var headers: Map<String, String> = emptyMap()
    /** The `url`'s origin: "https://www.youtube.com:443". */
    var site: String? = null

    fun ownSite(u: android.net.Uri): Boolean = headers.isNotEmpty() && site != null && origin(u) == site

    companion object {
        fun headers(text: String?): Map<String, String> {
            val out = LinkedHashMap<String, String>()
            text?.split("\n")?.forEach { line ->
                val colon = line.indexOf(':')
                if (colon > 0) out[line.substring(0, colon).trim()] = line.substring(colon + 1).trim()
            }
            return out
        }

        fun origin(u: android.net.Uri): String? {
            val scheme = u.scheme?.lowercase() ?: return null
            val host = u.host?.lowercase() ?: return null
            val port = if (u.port != -1) u.port else if (scheme == "https") 443 else 80
            return "$scheme://$host:$port"
        }
    }
}
