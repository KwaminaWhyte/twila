package dev.twila

import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView

/**
 * A Twila `List` as a RecyclerView (docs/03 §3). Binding a row calls Rust
 * synchronously, so the cell is filled before the frame is drawn: rows
 * never show up blank. A recycled cell is patched, not rebuilt.
 */
internal class TwilaListAdapter(
    private val list: Int,
    private val renderer: ViewRenderer,
) : RecyclerView.Adapter<TwilaListAdapter.Holder>() {
    companion object {
        private const val SPINNER = 1
        /** How near the end a row binds before the next page is asked for. */
        private const val AHEAD = 3
    }

    class Holder(val frame: FrameLayout) : RecyclerView.ViewHolder(frame) {
        /** The Twila cell this holder shows, or -1. */
        var cell = -1
    }

    var count = 0
        private set

    /** Shows a swiped row's actions: (row view, index). */
    var swipe: ((android.view.View, Int) -> Unit)? = null
    private var helper: androidx.recyclerview.widget.ItemTouchHelper? = null

    /** `swipeToDelete` or `swipeActions`: swiping a row left shows its
     *  actions in a menu; the row comes back. */
    fun swipeable(rv: RecyclerView, on: Boolean) {
        if (on == (helper != null)) return
        if (!on) {
            helper?.attachToRecyclerView(null)
            helper = null
            return
        }
        val h = androidx.recyclerview.widget.ItemTouchHelper(object :
            androidx.recyclerview.widget.ItemTouchHelper.SimpleCallback(0, androidx.recyclerview.widget.ItemTouchHelper.LEFT) {
            override fun onMove(rv: RecyclerView, a: RecyclerView.ViewHolder, b: RecyclerView.ViewHolder) = false
            override fun onSwiped(vh: RecyclerView.ViewHolder, dir: Int) {
                val i = vh.bindingAdapterPosition
                // The row comes back: the helper keeps drawing a swiped row
                // as gone until it's detached, which clears its state.
                helper?.attachToRecyclerView(null)
                helper?.attachToRecyclerView(rv)
                notifyItemChanged(i)
                if (i >= 0) swipe?.invoke(vh.itemView, i)
            }
            override fun getSwipeThreshold(vh: RecyclerView.ViewHolder) = 0.3f
        })
        h.attachToRecyclerView(rv)
        helper = h
    }

    /** The first item's key, to tell items added at the end from older
     *  ones loaded above. */
    private var head: String? = null

    /** `anchor: .bottom`: opens at the last item and follows new ones while
     *  the user is at the end. */
    var bottom = false

    /** `sections:` titles, drawn above each section's first row. */
    val headers = SectionHeaders()

    fun update(rv: RecyclerView, n: Int, newHead: String?, sections: String = "") {
        val old = count
        val oldHead = head
        val resectioned = headers.set(sections)
        if (n == old && newHead == oldHead && !resectioned) return
        if (n == old && newHead == oldHead) {
            notifyDataSetChanged()
            return
        }
        val lm = rv.layoutManager as LinearLayoutManager
        // At the end: the last item is at least partly on screen (a fling
        // that stops a little short, or an arrival mid-fling, still counts).
        val atEnd = old == 0 || !rv.canScrollVertically(1) ||
            lm.findLastVisibleItemPosition() >= old - 1
        // At the top, as after pulling to refresh.
        val atTop = !rv.canScrollVertically(-1)
        count = n
        head = newHead
        val added = n - old
        when {
            // Added at the end: the rows on screen stay as they are.
            added > 0 && old > 0 && newHead == oldHead && !headers.any -> {
                notifyItemRangeInserted(old, added)
                if (bottom && atEnd) rv.scrollToPosition(n - 1)
            }
            // Items loaded above while the person reads further down (or
            // older messages above a chat): what's on screen stays put. At
            // the top, the new ones show.
            added > 0 && old > 0 && oldHead != null && (bottom || !atTop) -> {
                val first = lm.findFirstVisibleItemPosition()
                val top = lm.findViewByPosition(first)?.top ?: 0
                notifyDataSetChanged()
                if (first >= 0) lm.scrollToPositionWithOffset(first + added, top - rv.paddingTop)
            }
            else -> {
                notifyDataSetChanged()
                if (bottom && atEnd && n > 0) rv.scrollToPosition(n - 1)
            }
        }
    }

    /** `more:` (ADR-041): binding one of the last rows asks Rust for the
     *  next page; Rust runs it once at a time. */
    var loadsMore = false

    /** `more:` is running: a spinner row under the last row. */
    private var loadingMore = false

    fun loading(on: Boolean) {
        if (on == loadingMore) return
        loadingMore = on
        if (on) notifyItemInserted(count) else notifyItemRemoved(count)
    }

    override fun getItemCount() = count + if (loadingMore) 1 else 0

    override fun getItemViewType(position: Int) = if (position >= count) SPINNER else 0

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
        val f = FrameLayout(parent.context)
        if (viewType == SPINNER) {
            val density = parent.resources.displayMetrics.density
            f.layoutParams = RecyclerView.LayoutParams(
                RecyclerView.LayoutParams.MATCH_PARENT,
                (56 * density).toInt(),
            )
            f.addView(
                android.widget.ProgressBar(parent.context).apply { contentDescription = "Loading more" },
                FrameLayout.LayoutParams(
                    (28 * density).toInt(), (28 * density).toInt(), android.view.Gravity.CENTER,
                ),
            )
            return Holder(f)
        }
        f.layoutParams = RecyclerView.LayoutParams(
            RecyclerView.LayoutParams.MATCH_PARENT,
            RecyclerView.LayoutParams.WRAP_CONTENT,
        )
        return Holder(f)
    }

    override fun onBindViewHolder(holder: Holder, position: Int) {
        if (position >= count) return
        if (loadsMore && position >= count - AHEAD) {
            // Not while the RecyclerView binds: the rows may change.
            holder.frame.post { renderer.send { TwilaNative.more(list) } }
        }
        val start = System.nanoTime()
        val buffer = TwilaNative.bindRow(list, position, holder.cell) ?: return
        buffer.order(java.nio.ByteOrder.LITTLE_ENDIAN)
        val cell = buffer.getInt(0)
        renderer.apply(buffer, 4)
        holder.cell = cell
        val v = renderer.viewOf(cell) ?: return
        if (v.parent !== holder.frame) {
            (v.parent as? ViewGroup)?.removeView(v)
            holder.frame.removeAllViews()
            holder.frame.addView(v)
        }
        renderer.bindNanos += System.nanoTime() - start
        val took = System.nanoTime() - start
        renderer.record(took)
        if (took > 8_000_000) android.util.Log.w("Twila", "slow row bind: %.1f ms (row %d)".format(took / 1e6, position))
        renderer.binds++
    }
}

/**
 * A sectioned list's titles: room above each section's first row, and the
 * current section's title held at the top while its rows scroll under it,
 * pushed up by the next one. Rows keep their places in the list.
 */
internal class SectionHeaders : RecyclerView.ItemDecoration() {
    private var starts = IntArray(0)
    private var titles = emptyList<String>()
    private var text = ""
    val any get() = starts.isNotEmpty()
    /** `List(columns:, gap:)`: rows side by side, `gap` pixels apart. */
    var columns = 1
    var gap = 0

    /** Where item `i`'s section starts (0 with no sections). */
    private fun startOf(i: Int): Int = sectionOf(i).let { if (it < 0) 0 else starts[it] }

    /** How many columns item `i` takes: one, or the rest of its row when
     *  it ends its section, so the next section starts a new row. */
    fun span(i: Int, count: Int): Int {
        if (columns <= 1) return 1
        val s = sectionOf(i)
        val end = if (s >= 0 && s + 1 < starts.size) starts[s + 1] else count
        val col = (i - startOf(i)) % columns
        return if (i == end - 1) columns - col else 1
    }

    /** `index<TAB>title` a line. Whether anything changed. */
    fun set(sections: String): Boolean {
        if (sections == text) return false
        text = sections
        val parts = sections.split("\n").filter { it.isNotEmpty() }.map { it.split("\t", limit = 2) }
        starts = parts.mapNotNull { it[0].toIntOrNull() }.toIntArray()
        titles = parts.map { it.getOrElse(1) { "" } }
        return true
    }

    /** The section item `i` is in, or -1. */
    private fun sectionOf(i: Int): Int {
        var s = -1
        for (k in starts.indices) if (starts[k] <= i) s = k else break
        return s
    }

    private val paint = android.text.TextPaint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    private val fill = android.graphics.Paint()

    private fun height(v: android.view.View): Int {
        val d = v.resources.displayMetrics
        return (13f * d.scaledDensity + 12f * d.density).toInt()
    }

    override fun getItemOffsets(out: android.graphics.Rect, v: android.view.View, rv: RecyclerView, state: RecyclerView.State) {
        val i = rv.getChildAdapterPosition(v)
        if (i < 0) return
        val inSection = i - startOf(i)
        val firstRow = inSection < columns.coerceAtLeast(1)
        if (firstRow && starts.isNotEmpty() && sectionOf(i) >= 0) out.top = height(v)
        else if (!firstRow && columns > 1) out.top = gap
        if (columns > 1) {
            // Equal columns, `gap` apart.
            val col = inSection % columns
            out.left = col * gap / columns
            out.right = gap - (col + 1) * gap / columns
        }
    }

    override fun onDrawOver(c: android.graphics.Canvas, rv: RecyclerView, state: RecyclerView.State) {
        if (starts.isEmpty() || rv.childCount == 0) return
        val h = height(rv)
        val d = rv.resources.displayMetrics
        paint.textSize = 13f * d.scaledDensity
        paint.typeface = android.graphics.Typeface.create(android.graphics.Typeface.DEFAULT, android.graphics.Typeface.BOLD)
        paint.color = ViewRenderer.MUTED
        fill.color = ViewRenderer.BG
        val pad = 16f * d.density
        fun draw(title: String, top: Float) {
            c.drawRect(0f, top, rv.width.toFloat(), top + h, fill)
            val base = top + h / 2f - (paint.descent() + paint.ascent()) / 2f
            c.drawText(title, pad, base, paint)
        }
        // Titles above rows on screen.
        for (k in 0 until rv.childCount) {
            val v = rv.getChildAt(k)
            val i = rv.getChildAdapterPosition(v)
            if (i >= 0 && starts.contains(i)) draw(titles[starts.indexOf(i)], v.top - h.toFloat())
        }
        // The current section's title, held at the top.
        val first = rv.getChildAt(0)
        val s = sectionOf(rv.getChildAdapterPosition(first))
        if (s < 0) return
        var top = 0f
        if (s + 1 < starts.size) {
            for (k in 0 until rv.childCount) {
                val v = rv.getChildAt(k)
                if (rv.getChildAdapterPosition(v) == starts[s + 1]) {
                    top = minOf(0f, v.top - h * 2f)
                    break
                }
            }
        }
        draw(titles[s], top)
    }
}
