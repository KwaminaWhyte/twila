package dev.kente

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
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
        var title: TextView? = null
        var subtitle: TextView? = null
        var message: TextView? = null
    }

    private val nodes = HashMap<Int, Node>()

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

    fun apply(buffer: ByteBuffer?, start: Int = 0) {
        val b = buffer ?: return
        b.order(ByteOrder.LITTLE_ENDIAN)
        b.position(start)
        if (b.remaining() < 2 || b.get() != 'K'.code.toByte()) return
        val version = b.get().toInt()
        check(version == 2) { "op buffer version $version, but this host reads 2" }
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
                        if (n.parent != 0) {
                            place(n.view, x, y, w, h, density)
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

    private fun rounded(fill: Int, stroke: Int? = null) = GradientDrawable().apply {
        cornerRadius = 12f * density
        setColor(fill)
        if (stroke != null) setStroke(dp(1f), stroke)
    }

    private fun create(id: Int, kind: String) {
        val c = context
        val node: Node = when (kind) {
            "Text", "Icon", "Crash" -> Node(id, kind, TextView(c).apply {
                includeFontPadding = true
                setTextColor(INK)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            }, null)
            "Button" -> Node(id, kind, TextView(c).apply {
                gravity = Gravity.CENTER
                isSingleLine = true
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                setTextColor(INK)
                background = rounded(SURFACE, LINE)
                setPadding(dp(16f), dp(10f), dp(16f), dp(10f))
                isClickable = true
                setOnClickListener { send { KenteNative.tap(id) } }
            }, null)
            "TextField", "TextArea" -> {
                val e = EditText(c).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
                    background = rounded(Color.WHITE, LINE)
                    setPadding(dp(12f), dp(10f), dp(12f), dp(10f))
                    minHeight = 0
                    minimumHeight = 0
                    isSingleLine = kind == "TextField"
                }
                val n = Node(id, kind, e, null)
                e.addTextChangedListener(object : TextWatcher {
                    override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun afterTextChanged(s: Editable?) {
                        if (!n.updating) send { KenteNative.changeText(id, s.toString()) }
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
                val n = Node(id, kind, b, null)
                b.setOnCheckedChangeListener { _, on ->
                    if (!n.updating) send { KenteNative.changeBool(id, on) }
                }
                n
            }
            "Slider" -> {
                val s = SeekBar(c).apply { max = 1000 }
                val n = Node(id, kind, s, null)
                s.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) {
                        if (fromUser && !n.updating) send { KenteNative.changeNumber(id, p / 1000.0) }
                    }
                    override fun onStartTrackingTouch(sb: SeekBar?) {}
                    override fun onStopTrackingTouch(sb: SeekBar?) {}
                })
                n
            }
            "Progress" -> Node(id, kind, ProgressBar(c, null, android.R.attr.progressBarStyleHorizontal).apply { max = 1000 }, null)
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
            "Image" -> Node(id, kind, ImageView(c), null)
            "Divider" -> Node(id, kind, View(c).apply { setBackgroundColor(LINE) }, null)
            "Spacer" -> Node(id, kind, View(c), null)
            "Screen" -> {
                val frame = FrameLayout(c).apply { setBackgroundColor(Color.WHITE) }
                val scroll = ScrollView(c).apply { isFillViewport = true }
                val content = KenteBox(c)
                scroll.addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                frame.addView(scroll, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                val bar = LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    setBackgroundColor(Color.WHITE)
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
                Node(id, kind, frame, content).also { it.title = title; it.subtitle = sub }
            }
            "Banner" -> {
                val box = KenteBox(c).apply { background = rounded(INFO_BG) }
                val msg = TextView(c).apply { setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f) }
                box.addView(msg)
                Node(id, kind, box, box).also { it.message = msg }
            }
            "Scroll" -> {
                val scroll = ScrollView(c)
                val content = KenteBox(c)
                scroll.addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                Node(id, kind, scroll, content)
            }
            "List" -> {
                val rv = androidx.recyclerview.widget.RecyclerView(c)
                rv.layoutManager = androidx.recyclerview.widget.LinearLayoutManager(c)
                rv.setHasFixedSize(true)
                rv.itemAnimator = null
                rv.adapter = KenteListAdapter(id, this)
                Node(id, kind, rv, null)
            }
            "Cell" -> {
                val box = KenteBox(c)
                box.setOnClickListener { send { KenteNative.tap(id) } }
                Node(id, kind, box, box)
            }
            else -> {
                val box = KenteBox(c)
                Node(id, kind, box, box)
            }
        }
        nodes[id] = node
    }

    private fun set(n: Node, name: String, value: Any?) {
        val v = n.view
        when (name) {
            "background" -> { color(value)?.let { v.setBackgroundColor(it) }; return }
            "padding" -> {
                // Containers place children inside their padding already;
                // a leaf draws its content inset by it.
                if (n.slot == null && n.kind != "Button" && n.kind != "TextField" && n.kind != "TextArea") {
                    val p = dp(((value as? Double) ?: 0.0).toFloat())
                    v.setPadding(p, p, p, p)
                }
                return
            }
            "gap", "grow", "width", "height", "align", "justify" -> return // layout
        }
        when (n.kind) {
            "Text", "Crash" -> {
                val t = v as TextView
                when (name) {
                    "value" -> t.text = value as? String ?: ""
                    "message" -> { t.text = "Crash: ${value ?: ""}"; t.setTextColor(DANGER) }
                    "style" -> textStyle(t, (value as? Tok)?.name)
                    "color" -> t.setTextColor(color(value) ?: INK)
                    "strike" -> t.paintFlags = if (value == true)
                        t.paintFlags or android.graphics.Paint.STRIKE_THRU_TEXT_FLAG
                    else t.paintFlags and android.graphics.Paint.STRIKE_THRU_TEXT_FLAG.inv()
                }
            }
            "Icon" -> {
                val t = v as TextView
                when (name) {
                    "name" -> t.text = ICONS[value as? String] ?: "◆"
                    "size" -> t.setTextSize(TypedValue.COMPLEX_UNIT_DIP, ((value as? Double) ?: 24.0).toFloat() * 0.8f)
                    "color" -> t.setTextColor(color(value) ?: INK)
                }
            }
            "Button" -> {
                val t = v as TextView
                when (name) {
                    "label" -> t.text = value as? String ?: ""
                    "enabled" -> { t.isEnabled = value != false; t.alpha = if (value == false) 0.45f else 1f }
                    "style" -> when ((value as? Tok)?.name) {
                        "primary" -> { t.background = rounded(PRIMARY); t.setTextColor(Color.WHITE) }
                        "destructive" -> { t.background = rounded(DANGER); t.setTextColor(Color.WHITE) }
                        "plain" -> { t.background = null; t.setTextColor(PRIMARY) }
                        else -> { t.background = rounded(SURFACE, LINE); t.setTextColor(INK) }
                    }
                }
            }
            "TextField", "TextArea" -> {
                val e = v as EditText
                when (name) {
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
            "Slider" -> if (name == "value") {
                n.updating = true
                (v as SeekBar).progress = (((value as? Double) ?: 0.0) * 1000).toInt()
                n.updating = false
            }
            "Progress" -> if (name == "value") (v as ProgressBar).progress = (((value as? Double) ?: 0.0) * 1000).toInt()
            "List" -> if (name == "count") {
                val rv = v as androidx.recyclerview.widget.RecyclerView
                (rv.adapter as KenteListAdapter).setCount(((value as? Double) ?: 0.0).toInt())
            }
            "Spinner" -> if (name == "label") n.message?.text = value as? String ?: ""
            "Screen" -> when (name) {
                "title" -> n.title?.text = value as? String ?: ""
                "subtitle" -> n.subtitle?.apply {
                    text = value as? String ?: ""
                    visibility = if (value == null) View.GONE else View.VISIBLE
                }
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
                }
            }
        }
    }

    private fun textStyle(t: TextView, style: String?) {
        val (size, bold, col) = when (style) {
            "display" -> Triple(40f, true, INK)
            "title" -> Triple(28f, true, INK)
            "score" -> Triple(24f, true, INK)
            "headline" -> Triple(18f, true, INK)
            "caption" -> Triple(12f, false, MUTED)
            "muted" -> Triple(16f, false, MUTED)
            else -> Triple(16f, false, INK)
        }
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
        t.typeface = if (bold) TextMeasurer.typeface(size) else Typeface.DEFAULT
        t.setTextColor(col)
    }

    private fun color(v: Any?): Int? = when (v) {
        is Col -> try { Color.parseColor(v.hex) } catch (_: IllegalArgumentException) { null }
        is Tok -> when (v.name) {
            "primary" -> PRIMARY
            "success" -> SUCCESS
            "danger", "error" -> DANGER
            "warning" -> WARN
            "muted", "secondary" -> MUTED
            else -> null
        }
        else -> null
    }

    // ----------------------------------------------------------------- tree

    private fun insert(parent: Int, index: Int, child: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        val slot = p.slot ?: return
        (c.view.parent as? ViewGroup)?.removeView(c.view)
        val offset = if (p.kind == "Banner") 1 else 0
        slot.addView(c.view, (index + offset).coerceAtMost(slot.childCount))
        p.children.add(index.coerceAtMost(p.children.size), child)
        c.parent = parent
    }

    private fun remove(parent: Int, child: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        p.slot?.removeView(c.view)
        p.children.remove(child)
        forget(child)
    }

    private fun forget(id: Int) {
        val n = nodes.remove(id) ?: return
        for (c in n.children) forget(c)
    }

    private fun move(parent: Int, child: Int, index: Int) {
        val p = nodes[parent] ?: return
        val c = nodes[child] ?: return
        val slot = p.slot ?: return
        slot.removeView(c.view)
        val offset = if (p.kind == "Banner") 1 else 0
        slot.addView(c.view, (index + offset).coerceAtMost(slot.childCount))
        p.children.remove(child)
        p.children.add(index.coerceAtMost(p.children.size), child)
    }

    private fun root(id: Int) {
        val n = nodes[id] ?: return
        (n.view.parent as? ViewGroup)?.removeView(n.view)
        host.removeAllViews()
        host.addView(n.view, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
    }

    /** Run one native call and apply what it returns. */
    var onCall: ((ByteBuffer?) -> Unit)? = null

    private fun send(call: () -> ByteBuffer?) {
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
                "Kente",
                "slow event: runtime %.1f ms (cpu %.1f), views %.1f ms (%d bytes)".format(
                    (mid - start) / 1e6, (midCpu - cpu) / 1e6, (end - mid) / 1e6, r?.limit() ?: 0,
                ),
            )
        }
        onCall?.invoke(r)
    }

    companion object {
        val INK = Color.parseColor("#1D1D1B")
        val MUTED = Color.parseColor("#6B6A66")
        val LINE = Color.parseColor("#E4E2DC")
        val SURFACE = Color.parseColor("#F7F6F3")
        val PRIMARY = Color.parseColor("#0B6E4F")
        val DANGER = Color.parseColor("#B3261E")
        val SUCCESS = Color.parseColor("#1E7A46")
        val WARN = Color.parseColor("#8A5A00")
        val INFO_BG = Color.parseColor("#EEF4FF")
        val ERROR_BG = Color.parseColor("#FDECEA")
        val SUCCESS_BG = Color.parseColor("#E6F4EA")
        val WARN_BG = Color.parseColor("#FFF4E0")
        val ICONS = mapOf(
            "checkmark.circle" to "✅", "xmark.circle" to "❌", "star" to "★", "heart" to "♥",
            "plus" to "+", "trash" to "🗑", "gear" to "⚙", "person" to "👤", "cart" to "🛒",
        )
    }
}
