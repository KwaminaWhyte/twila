package dev.kente

import android.app.Activity
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.util.TypedValue
import android.view.Choreographer
import android.view.Gravity
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.ScrollView
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import java.nio.ByteBuffer

/**
 * Boots the Kente runtime and owns the root view (docs/03 §3). A release
 * app runs the program built into its library; the dev host gives
 * [source], which it gets from `kente dev`.
 */
abstract class KenteActivity : Activity() {
    protected lateinit var root: FrameLayout
    protected lateinit var renderer: ViewRenderer
    private var started = false
    private var lastTick = 0L
    private val errorView by lazy {
        TextView(this).apply {
            setTextColor(Color.parseColor("#FFD7D2"))
            setBackgroundColor(Color.parseColor("#1D1D1B"))
            typeface = android.graphics.Typeface.MONOSPACE
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            val p = (16 * resources.displayMetrics.density).toInt()
            setPadding(p, p, p, p)
        }
    }

    /** The program, as Kente source (dev builds); null runs the built-in one. */
    open fun source(): String? = null

    /** Canned HTTP responses as JSON (dev builds). */
    open fun mocks(): String = "[]"

    /** API origins sent elsewhere, "from to" per line (dev builds). */
    open fun rewrites(): String = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        KenteNative.setFilesDir(filesDir.path)
        KenteNative.setUtcOffset(java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000L)
        root = FrameLayout(this).apply { setBackgroundColor(Color.WHITE) }
        renderer = ViewRenderer(this, root)
        renderer.onCall = { afterCall(it) }
        val shell = FrameLayout(this)
        shell.addView(root)
        setContentView(shell)
        shell.setOnApplyWindowInsetsListener { v, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val i = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                v.setPadding(i.left, i.top, i.right, i.bottom)
            } else {
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            }
            insets
        }
        root.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
            if (r - l != or - ol || b - t != ob - ot) sized(r - l, b - t)
        }
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                OnBackInvokedCallback { back() },
            )
        }
    }

    override fun onPause() {
        super.onPause()
        android.util.Log.i("Kente", "main thread per event or row: " + renderer.timingReport())
        android.util.Log.i("Kente", "main thread CPU per event: " + renderer.cpuReport())
    }

    @Deprecated("Android 12 and older")
    override fun onBackPressed() = back()

    private fun back() {
        val b = KenteNative.back()
        if (b == null) finish() else call(b)
    }

    private fun sized(widthPx: Int, heightPx: Int) {
        val d = resources.displayMetrics.density
        val w = widthPx / d
        val h = heightPx / d
        if (!started) {
            started = true
            val start = System.nanoTime()
            val src = source()
            val ops = if (src == null) KenteNative.startEmbedded(w, h) else KenteNative.start(src, mocks(), w, h)
            if (ops == null) {
                showError()
                return
            }
            rewrites().takeIf { it.isNotBlank() }?.let { KenteNative.setRewrites(it) }
            call(ops)
            onStarted((System.nanoTime() - start) / 1_000_000.0)
        } else {
            root.post { call(KenteNative.resize(w, h)) }
        }
    }

    /** First frame applied; [ms] spent in the runtime and renderer. */
    protected open fun onStarted(ms: Double) {}

    /** Swap in new code, keeping state. */
    fun reload(source: String) {
        if (!started) return
        val ops = KenteNative.reload(source)
        val error = KenteNative.error()
        if (error != null) showError(error) else { hideError(); call(ops) }
    }

    protected fun call(ops: ByteBuffer?) {
        renderer.apply(ops)
        afterCall(ops)
    }

    private fun afterCall(@Suppress("UNUSED_PARAMETER") ops: ByteBuffer?) {
        KenteNative.logs()?.lines()?.forEach { android.util.Log.i("Kente", it) }
        KenteNative.error()?.let { showError(it) }
        if (KenteNative.busy()) ticking()
    }

    private var ticking = false
    private fun ticking() {
        if (ticking) return
        ticking = true
        lastTick = System.nanoTime()
        Choreographer.getInstance().postFrameCallback(object : Choreographer.FrameCallback {
            override fun doFrame(now: Long) {
                val dt = (now - lastTick).coerceAtLeast(0) / 1e9
                lastTick = now
                renderer.apply(KenteNative.tick(dt))
                if (KenteNative.busy()) {
                    Choreographer.getInstance().postFrameCallback(this)
                } else {
                    ticking = false
                }
            }
        })
    }

    private fun showError(msg: String? = KenteNative.error()) {
        errorView.text = msg ?: "the app didn't start"
        if (errorView.parent == null) {
            val scroll = ScrollView(this)
            scroll.addView(errorView)
            (root.parent as FrameLayout).addView(
                scroll,
                FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM),
            )
        }
    }

    private fun hideError() {
        (errorView.parent as? ScrollView)?.let { (it.parent as? FrameLayout)?.removeView(it) }
    }
}
