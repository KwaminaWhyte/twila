package dev.kente

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.content.res.Configuration
import android.view.View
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

    /** The view showing node [id] (`Share.image` draws it). */
    internal fun viewOf(id: Int): android.view.View? = if (::renderer.isInitialized) renderer.viewOf(id) else null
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

    /**
     * The folder with the app's `assets` (a game's images and sounds), or
     * null. A release build carries them in the APK under `kente-assets/`;
     * they're copied out once per install, so the runtime reads plain files.
     */
    open fun assetsDir(): String? {
        val names = try { assets.list("kente-assets") } catch (_: java.io.IOException) { null }
        if (names.isNullOrEmpty()) return null
        val dir = java.io.File(filesDir, "kente-assets")
        val stamp = java.io.File(dir, ".installed")
        val installed = packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
        if (stamp.takeIf { it.exists() }?.readText() != installed) {
            dir.mkdirs()
            for (name in names) {
                assets.open("kente-assets/$name").use { i ->
                    java.io.File(dir, name).outputStream().use { i.copyTo(it) }
                }
            }
            stamp.writeText(installed)
        }
        return dir.path
    }

    /** Launch milestones, ms since the process started. */
    private val marks = StringBuilder()
    private fun mark(name: String) {
        val ms = android.os.SystemClock.uptimeMillis() - android.os.Process.getStartUptimeMillis()
        marks.append(name).append(' ').append(ms).append(", ")
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        mark("onCreate")
        super.onCreate(savedInstanceState)
        KenteNative.setFilesDir(filesDir.path)
        // A release app may run an update downloaded earlier, with its own
        // assets (ADR-035); null in dev builds and apps that take none.
        (KenteNative.updatesLaunch() ?: assetsDir())?.let {
            KenteNative.setAssetsDir(it)
            KenteBridge.assetsDir = it
        }
        KenteBridge.activity = this
        KenteBridge.send = { c -> run(c) }
        KenteStreams.watch(this)
        // Purchases that completed while the app was away (ADR-036).
        Purchases.start(this)
        KenteNative.setUtcOffset(java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000L)
        KenteNative.setDeviceModel(android.os.Build.MODEL)
        dark = isDark(resources.configuration)
        KenteNative.setDark(dark)
        locale = localeOf(resources.configuration)
        KenteNative.setLocale(locale)
        ViewRenderer.applyPalette(dark, "")
        root = FrameLayout(this).apply { setBackgroundColor(ViewRenderer.BG) }
        renderer = ViewRenderer(this, root)
        renderer.onCall = { afterCall(it) }
        shell = FrameLayout(this)
        shell.addView(root)
        setContentView(shell)
        systemBars()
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
        openLink(intent)
    }

    /** A link (`ridge://card/9967`) opened the app while it ran. */
    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openLink(intent)
    }

    /** The app's `on open(link)`; a link that launched it waits for it to
     *  start. A push notification FCM showed brings its data instead: its
     *  `link` opens the same way (ADR-034). */
    private fun openLink(intent: android.content.Intent?) {
        val url = when {
            intent == null -> null
            intent.action == android.content.Intent.ACTION_VIEW -> intent.dataString
            intent.hasExtra("google.message_id") -> intent.getStringExtra("link")
            else -> null
        } ?: return
        // Once only, not again when the activity comes back.
        intent?.removeExtra("google.message_id")
        // Sign-in coming back from its Custom Tab (ADR-033).
        if (KenteAuth.redirect(url)) return
        KenteBridge.send { KenteNative.open(url) }
    }

    /** The runtime has started in this activity. */
    internal val running: Boolean get() = started

    /** A tick now: the app is behind, where frames don't come, and a
     *  background refresh needs time to pass (ADR-034). */
    internal fun tickNow() {
        Choreographer.getInstance().removeFrameCallback(tick)
        tick.doFrame(System.nanoTime())
    }

    // `on resume` and `on background`: back from Settings, say. onRestart
    // isn't called on the first start, only on coming back.
    override fun onRestart() {
        super.onRestart()
        // Location allowed in Settings meanwhile, or paused in onStop;
        // regions watched once "always" is allowed (ADR-037).
        Locating.retry(this)
        KenteRegions.apply(applicationContext)
        KenteVisits.apply(applicationContext)
        if (started) KenteBridge.send { KenteNative.lifecycle("resume") }
        KenteUpdates.check()
    }

    override fun onStop() {
        super.onStop()
        // The app only follows the phone while it shows, unless kente.toml
        // says `[background] location` (ADR-037).
        Locating.pause(this)
        if (started) KenteBridge.send { KenteNative.lifecycle("background") }
    }

    override fun onResume() {
        super.onResume()
        KenteAuth.resumed()
    }

    override fun onPause() {
        super.onPause()
        KenteAuth.paused()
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
            mark("sized")
            val start = System.nanoTime()
            val src = source()
            // Before start, so the first requests go to the dev server too.
            rewrites().takeIf { it.isNotBlank() }?.let { KenteNative.setRewrites(it) }
            val ops = if (src == null) KenteNative.startEmbedded(w, h) else KenteNative.start(src, mocks(), w, h)
            if (ops == null) {
                showError()
                return
            }
            // The theme is known now: colors first, then the views.
            mark("native")
            usePalette()
            systemBars()
            call(ops)
            mark("applied")
            contentDrawn()
            onStarted((System.nanoTime() - start) / 1_000_000.0)
            KenteUpdates.check()
        } else {
            root.post { call(KenteNative.resize(w, h)) }
        }
    }

    /** Tell Android when the first frame with content is drawn (lists'
     *  rows included): launch time as `am start -W` and Play report it. */
    private fun contentDrawn() {
        val vto = root.viewTreeObserver
        val listener = object : android.view.ViewTreeObserver.OnDrawListener {
            var seen = false
            override fun onDraw() {
                // Draws can come again before the posted removal runs.
                if (seen) return
                seen = true
                root.post {
                    root.viewTreeObserver.removeOnDrawListener(this)
                    reportFullyDrawn()
                    mark("drawn")
                    android.util.Log.i("Kente", "launch (ms since process start): $marks")
                }
            }
        }
        vto.addOnDrawListener(listener)
    }

    /** First frame applied; [ms] spent in the runtime and renderer. */
    protected open fun onStarted(ms: Double) {}

    /** Swap in new code, keeping state. */
    fun reload(source: String) {
        if (!started) return
        val ops = KenteNative.reload(source)
        val error = KenteNative.error()
        if (error != null) {
            showError(error)
        } else {
            hideError()
            call(ops)
            // An edited theme: rebuild every view in its colors.
            if (usePalette()) {
                renderer.reset()
                call(KenteNative.remount())
            }
        }
    }

    private var dark = false
    private var locale = ""
    private var fontScale = android.content.res.Resources.getSystem().configuration.fontScale
    private var palette = ""
    private lateinit var shell: FrameLayout

    private fun isDark(c: Configuration) =
        (c.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

    /** Take the theme's colors for this mode; true if they changed. */
    private fun usePalette(): Boolean {
        val p = KenteNative.palette()
        val changed = p != palette
        palette = p
        ViewRenderer.applyPalette(dark, p)
        root.setBackgroundColor(ViewRenderer.BG)
        if (::shell.isInitialized) shell.setBackgroundColor(ViewRenderer.BG)
        return changed
    }

    /** Status and navigation bar icons that show on the background. */
    private fun systemBars() {
        // Behind the bars is the shell (its padding is their insets).
        if (::shell.isInitialized) shell.setBackgroundColor(ViewRenderer.BG)
        window.decorView.setBackgroundColor(ViewRenderer.BG)
        if (Build.VERSION.SDK_INT >= 30) {
            val light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (dark) 0 else light, light)
        } else {
            @Suppress("DEPRECATION")
            window.statusBarColor = ViewRenderer.BG
            @Suppress("DEPRECATION")
            window.navigationBarColor = ViewRenderer.BG
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = if (dark) 0 else
                View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or (if (Build.VERSION.SDK_INT >= 26) View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR else 0)
        }
    }

    /** The language the person reads, as "fr-FR". */
    private fun localeOf(c: Configuration): String =
        c.locales[0].toLanguageTag()

    /** Rotation, resizing and dark mode don't restart the activity (the
     *  manifest says so); size changes come through layout, dark mode here. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // Bigger or smaller text: measured and drawn again at the new size.
        if (newConfig.fontScale != fontScale) {
            fontScale = newConfig.fontScale
            if (started) {
                val ops = KenteNative.remeasure()
                renderer.reset()
                call(ops)
            }
        }
        // Another language: the app shows itself in it.
        val l = localeOf(newConfig)
        if (l != locale) {
            locale = l
            val ops = KenteNative.setLocale(l)
            if (started) {
                renderer.reset()
                call(ops)
            }
        }
        val d = isDark(newConfig)
        if (d == dark) return
        dark = d
        val ops = KenteNative.setDark(d)
        usePalette()
        systemBars()
        if (started) {
            renderer.reset()
            call(ops)
        }
    }

    @Deprecated("Activity results")
    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        BuiltIns.result(requestCode, resultCode == RESULT_OK)
        Pickers.result(this, requestCode, resultCode == RESULT_OK, data)
        Media.result(requestCode, resultCode == RESULT_OK, data)
        KentePay.result(requestCode, resultCode, data)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        BuiltIns.permission(requestCode, grantResults.firstOrNull() == android.content.pm.PackageManager.PERMISSION_GRANTED)
        DeviceServices.permission(requestCode, grantResults)
    }

    override fun onDestroy() {
        if (KenteBridge.activity === this) KenteBridge.activity = null
        super.onDestroy()
    }

    /** Ops to apply, after any being applied now. */
    protected fun call(ops: ByteBuffer?) {
        val o = ViewRenderer.owned(ops)
        run { o }
    }

    /** A runtime call and its ops, after any being applied now. */
    private fun run(c: () -> ByteBuffer?) = renderer.inTurn {
        val ops = c()
        renderer.apply(ops)
        afterCall(ops)
    }

    private fun afterCall(@Suppress("UNUSED_PARAMETER") ops: ByteBuffer?) {
        KenteNative.logs()?.lines()?.forEach { android.util.Log.i("Kente", it) }
        logCrashes()
        KenteNative.error()?.let { showError(it) }
        if (KenteNative.busy()) ticking()
    }

    /** `kente crashes` reads these from logcat. */
    private fun logCrashes() {
        KenteNative.crashReports()?.let { android.util.Log.e("KenteCrash", it) }
    }

    private var ticking = false
    private val tick = object : Choreographer.FrameCallback {
        override fun doFrame(now: Long) {
            val dt = (now - lastTick).coerceAtLeast(0) / 1e9
            lastTick = now
            renderer.inTurn {
                renderer.apply(KenteNative.tick(dt))
                logCrashes()
                wake(0.0)
            }
        }
    }

    private fun ticking() {
        if (!ticking) {
            ticking = true
            lastTick = System.nanoTime()
        }
        // What just ran may be due sooner than the wake already set (a
        // request while a long sleep waits): wake for that instead. The
        // runtime's clock stopped at the last tick; time since counts.
        wake((System.nanoTime() - lastTick).coerceAtLeast(0) / 1e9)
    }

    /** A sleep needs nothing until it ends; a request or background work is polled each frame. */
    private fun wake(since: Double) {
        val c = Choreographer.getInstance()
        c.removeFrameCallback(tick)
        val wait = KenteNative.wakeIn().let { if (it < 0) it else (it - since).coerceAtLeast(0.0) }
        when {
            wait < 0 -> ticking = false
            wait < 0.008 -> c.postFrameCallback(tick)
            else -> c.postFrameCallbackDelayed(tick, (wait * 1000).toLong())
        }
    }

    /**
     * One `kente drive` command (dev builds), on the main thread: the
     * answer, `ok\n<text>` or `err\n<text>`. Typing goes into the real
     * field, as a person's would.
     */
    protected fun drive(command: String): String = drive(command, false)

    /** The `RecyclerView` a `List` node's view is or holds. */
    private fun listIn(v: View): androidx.recyclerview.widget.RecyclerView? {
        if (v is androidx.recyclerview.widget.RecyclerView) return v
        if (v is android.view.ViewGroup) {
            for (k in 0 until v.childCount) listIn(v.getChildAt(k))?.let { return it }
        }
        return null
    }

    private fun drive(command: String, scrolled: Boolean): String {
        if (!started) return "err\nthe app hasn't started yet"
        call(KenteNative.drive(command))
        val reply = KenteNative.driveReply()
        if (reply.startsWith("scroll\n") && !scrolled) {
            // A row not drawn yet: scroll the real list to it, as a finger
            // would, lay it out now, then do the same again.
            val parts = reply.split('\n')
            val id = parts.getOrNull(1)?.toIntOrNull()
            val i = parts.getOrNull(2)?.toIntOrNull()
            val rv = id?.let { renderer.viewOf(it) }?.let { listIn(it) }
            if (rv != null && i != null) {
                rv.scrollToPosition(i)
                rv.measure(
                    View.MeasureSpec.makeMeasureSpec(rv.width, View.MeasureSpec.EXACTLY),
                    View.MeasureSpec.makeMeasureSpec(rv.height, View.MeasureSpec.EXACTLY),
                )
                rv.layout(rv.left, rv.top, rv.right, rv.bottom)
                return drive(command, true)
            }
        }
        if (reply == "relaunch") {
            // `kente test`'s `launch(...)`: the app starts over in new views.
            renderer.reset()
            call(KenteNative.relaunch())
            return "ok\nlaunched\n"
        }
        if (reply.startsWith("tab\n")) {
            // Switch the real tab bar, as a finger would.
            val parts = reply.split('\n')
            val id = parts.getOrNull(1)?.toIntOrNull()
            val i = parts.getOrNull(2)?.toIntOrNull()
            if (id != null && i != null) {
                renderer.selectTab(id, i)
                call(KenteNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
                return "ok\nshowed tab ${i + 1} of " + KenteNative.driveReply().removePrefix("ok\n") + "\n"
            }
        }
        if (reply.startsWith("toggle\n")) {
            // Flip the real control, as a finger would.
            val id = reply.removePrefix("toggle\n").trim().toInt()
            val v = renderer.viewOf(id)
            if (v is android.widget.CompoundButton) v.toggle() else call(KenteNative.changeBool(id, true))
            call(KenteNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
            return "ok\ntapped " + KenteNative.driveReply().removePrefix("ok\n") + "\n"
        }
        if (!reply.startsWith("type\n")) return reply
        val rest = reply.removePrefix("type\n")
        val id = rest.substringBefore('\n').toInt()
        val text = rest.substringAfter('\n')
        val v = (renderer.viewOf(id) as? KenteField)?.edit ?: renderer.viewOf(id)
        if (v is android.widget.EditText) {
            v.setText(text)
            v.setSelection(text.length)
        } else {
            call(KenteNative.changeText(id, text))
        }
        call(KenteNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
        return "ok\ntyped into " + KenteNative.driveReply().removePrefix("ok\n") + "\n"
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
