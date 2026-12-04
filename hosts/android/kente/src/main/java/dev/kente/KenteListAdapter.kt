package dev.kente

import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.recyclerview.widget.RecyclerView

/**
 * A Kente `List` as a RecyclerView (docs/03 §3). Binding a row calls Rust
 * synchronously, so the cell is filled before the frame is drawn: rows
 * never show up blank. A recycled cell is patched, not rebuilt.
 */
internal class KenteListAdapter(
    private val list: Int,
    private val renderer: ViewRenderer,
) : RecyclerView.Adapter<KenteListAdapter.Holder>() {
    class Holder(val frame: FrameLayout) : RecyclerView.ViewHolder(frame) {
        /** The Kente cell this holder shows, or -1. */
        var cell = -1
    }

    var count = 0
        private set

    fun setCount(n: Int) {
        if (n != count) {
            count = n
            notifyDataSetChanged()
        }
    }

    override fun getItemCount() = count

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
        val f = FrameLayout(parent.context)
        f.layoutParams = RecyclerView.LayoutParams(
            RecyclerView.LayoutParams.MATCH_PARENT,
            RecyclerView.LayoutParams.WRAP_CONTENT,
        )
        return Holder(f)
    }

    override fun onBindViewHolder(holder: Holder, position: Int) {
        val start = System.nanoTime()
        val buffer = KenteNative.bindRow(list, position, holder.cell) ?: return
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
        if (took > 8_000_000) android.util.Log.w("Kente", "slow row bind: %.1f ms (row %d)".format(took / 1e6, position))
        renderer.binds++
    }
}
