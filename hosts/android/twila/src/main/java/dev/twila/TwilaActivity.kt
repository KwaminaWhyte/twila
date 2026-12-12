package dev.twila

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
 * Boots the Twila runtime and owns the root view (docs/03 §3). A release
 * app runs the program built into its library; the dev host gives
 * [source], which it gets from `twila dev`.
 */
abstract class TwilaActivity : Activity() {
    protected lateinit var root: FrameLayout
    protected lateinit var renderer: ViewRenderer

    /** The view showing node [id] (`Share.image` draws it). */
    internal fun viewOf(id: Int): android.view.View? = if (::renderer.isInitialized) renderer.viewOf(id) else null
    private var started = false
    private var lastTick = 0L
    /** The app showing: it started. An error before then leaves nothing
     *  to go back to, so its box can't be dismissed. */
    private var showing = false
    private val errorBox by lazy { ErrorBox(this) }

    /** The program, as Twila source (dev builds); null runs the built-in one. */
    open fun source(): String? = null

    /** Canned HTTP responses as JSON (dev builds). */
    open fun mocks(): String = "[]"

    /** API origins sent elsewhere, "from to" per line (dev builds). */
    open fun rewrites(): String = ""

    /**
     * The folder with the app's `assets` (a game's images and sounds), or
     * null. A release build carries them in the APK under `twila-assets/`;
     * they're copied out once per install, so the runtime reads plain files.
     */
    open fun assetsDir(): String? {
        val names = try { assets.list("twila-assets") } catch (_: java.io.IOException) { null }
        if (names.isNullOrEmpty()) return null
        val dir = java.io.File(filesDir, "twila-assets")
        val stamp = java.io.File(dir, ".installed")
        val installed = packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
        if (stamp.takeIf { it.exists() }?.readText() != installed) {
            dir.mkdirs()
            for (name in names) {
                assets.open("twila-assets/$name").use { i ->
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
        TwilaNative.setFilesDir(filesDir.path)
        // A release app may run an update downloaded earlier, with its own
        // assets (ADR-035); null in dev builds and apps that take none.
        (TwilaNative.updatesLaunch() ?: assetsDir())?.let {
            TwilaNative.setAssetsDir(it)
            TwilaBridge.assetsDir = it
        }
        TwilaBridge.activity = this
        TwilaBridge.send = { c -> run(c) }
        TwilaStreams.watch(this)
        // Purchases that completed while the app was away (ADR-036).
        Purchases.start(this)
        TwilaNative.setUtcOffset(java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000L)
        TwilaNative.setDeviceModel(android.os.Build.MODEL)
        phoneDark = isDark(resources.configuration)
        dark = phoneDark
        TwilaNative.setDark(phoneDark)
        locale = localeOf(resources.configuration)
        TwilaNative.setLocale(locale)
        ViewRenderer.applyPalette(dark, "")
        root = FrameLayout(this).apply { setBackgroundColor(ViewRenderer.BG) }
        renderer = ViewRenderer(this, root)
        renderer.onCall = { afterCall(it) }
        renderer.onDarkTop = { darkTop = it; systemBars() }
        shell = FrameLayout(this)
        shell.addView(root)
        setContentView(shell)
        systemBars()
        shell.setOnApplyWindowInsetsListener { v, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val i = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                v.setPadding(i.left, i.top, i.right, i.bottom)
                renderer.edges(i.top, i.bottom)
                if (insets.isVisible(WindowInsets.Type.ime())) renderer.keyboardUp()
            } else {
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                @Suppress("DEPRECATION")
                renderer.edges(insets.systemWindowInsetTop, insets.systemWindowInsetBottom)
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
        if (TwilaAuth.redirect(url)) return
        TwilaBridge.send { TwilaNative.open(url) }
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
        TwilaRegions.apply(applicationContext)
        TwilaVisits.apply(applicationContext)
        TwilaStops.apply(applicationContext)
        if (started) TwilaBridge.send { TwilaNative.lifecycle("resume") }
        TwilaUpdates.check()
    }

    override fun onStop() {
        super.onStop()
        // The app only follows the phone while it shows, unless twila.toml
        // says `[background] location` (ADR-037).
        Locating.pause(this)
        if (started) TwilaBridge.send { TwilaNative.lifecycle("background") }
    }

    override fun onResume() {
        super.onResume()
        TwilaAuth.resumed()
    }

    override fun onPause() {
        super.onPause()
        TwilaAuth.paused()
        android.util.Log.i("Twila", "main thread per event or row: " + renderer.timingReport())
        android.util.Log.i("Twila", "main thread CPU per event: " + renderer.cpuReport())
    }

    @Deprecated("Android 12 and older")
    override fun onBackPressed() = back()

    private fun back() {
        val b = TwilaNative.back()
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
            rewrites().takeIf { it.isNotBlank() }?.let { TwilaNative.setRewrites(it) }
            val ops = if (src == null) TwilaNative.startEmbedded(w, h) else TwilaNative.start(src, mocks(), w, h)
            if (ops == null) {
                showError()
                return
            }
            showing = true
            // The theme is known now: colors first, then the views.
            mark("native")
            TwilaLook.dark?.let { dark = it }
            usePalette()
            systemBars()
            call(ops)
            mark("applied")
            contentDrawn()
            onStarted((System.nanoTime() - start) / 1_000_000.0)
            TwilaUpdates.check()
        } else {
            root.post { call(TwilaNative.resize(w, h)) }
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
                    android.util.Log.i("Twila", "launch (ms since process start): $marks")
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
        val ops = TwilaNative.reload(source)
        val error = TwilaNative.error()
        if (error != null) {
            showError(error)
        } else {
            hideError()
            call(ops)
            // An edited theme: rebuild every view in its colors.
            if (usePalette()) {
                renderer.reset()
                call(TwilaNative.remount())
            }
        }
    }

    /** What the app shows, and what the phone is. */
    private var dark = false
    private var phoneDark = false
    private var locale = ""
    private var fontScale = android.content.res.Resources.getSystem().configuration.fontScale
    private var palette = ""
    private lateinit var shell: FrameLayout

    private fun isDark(c: Configuration) =
        (c.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

    /** Take the theme's colors for this mode; true if they changed. */
    private fun usePalette(): Boolean {
        val p = TwilaNative.palette()
        val changed = p != palette
        palette = p
        ViewRenderer.applyPalette(dark, p)
        root.setBackgroundColor(ViewRenderer.BG)
        if (::shell.isInitialized) shell.setBackgroundColor(ViewRenderer.BG)
        return changed
    }

    /** The person picked other colors (`Appearance`): the ops that come
     *  next are the whole app in them, so the views start over. */
    internal fun lookChanged() {
        if (!showing) return
        renderer.beforeNext = {
            TwilaLook.dark?.let { dark = it }
            usePalette()
            systemBars()
            renderer.reset()
        }
    }

    /** A dark view runs under the status bar (`bleed:`). */
    private var darkTop = false

    /** Status and navigation bar icons that show on the background. */
    private fun systemBars() {
        // Behind the bars is the shell (its padding is their insets).
        if (::shell.isInitialized) shell.setBackgroundColor(ViewRenderer.BG)
        window.decorView.setBackgroundColor(ViewRenderer.BG)
        // The app draws behind clear bars, as Android 15 has it for all
        // (`bleed:` runs there). Before 8, the navigation bar's buttons are
        // white: the bars keep their colour.
        if (Build.VERSION.SDK_INT >= 26) {
            @Suppress("DEPRECATION")
            window.statusBarColor = android.graphics.Color.TRANSPARENT
            @Suppress("DEPRECATION")
            window.navigationBarColor = android.graphics.Color.TRANSPARENT
        }
        if (Build.VERSION.SDK_INT >= 29) {
            window.isStatusBarContrastEnforced = false
            window.isNavigationBarContrastEnforced = false
        }
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            val light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (dark || darkTop) 0 else light, light)
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = if (Build.VERSION.SDK_INT >= 26) {
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                    (if (dark || darkTop) 0 else View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR)
            } else {
                window.statusBarColor = ViewRenderer.BG
                window.navigationBarColor = ViewRenderer.BG
                if (dark) 0 else View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
            }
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
                val ops = TwilaNative.remeasure()
                renderer.reset()
                call(ops)
            }
        }
        // Another language: the app shows itself in it.
        val l = localeOf(newConfig)
        if (l != locale) {
            locale = l
            val ops = TwilaNative.setLocale(l)
            if (started) {
                renderer.reset()
                call(ops)
            }
        }
        val d = isDark(newConfig)
        if (d == phoneDark) return
        phoneDark = d
        val ops = TwilaNative.setDark(d)
        // The person picked one for this app: it stays (ADR-060).
        if (TwilaLook.mode != "system" || d == dark) return
        dark = d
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
        TwilaPay.result(requestCode, resultCode, data)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        BuiltIns.permission(requestCode, grantResults.firstOrNull() == android.content.pm.PackageManager.PERMISSION_GRANTED)
        DeviceServices.permission(requestCode, grantResults)
    }

    override fun onDestroy() {
        if (TwilaBridge.activity === this) TwilaBridge.activity = null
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
        TwilaNative.logs()?.lines()?.forEach { android.util.Log.i("Twila", it) }
        logCrashes()
        TwilaNative.error()?.let { showError(it) }
        // Nothing left to wait for: the next sleep counts from when it's asked.
        if (TwilaNative.busy()) ticking() else if (ticking) wake(0.0)
    }

    /** `twila crashes` reads these from logcat. */
    private fun logCrashes() {
        TwilaNative.crashReports()?.let { android.util.Log.e("TwilaCrash", it) }
    }

    private var ticking = false
    private val tick = object : Choreographer.FrameCallback {
        override fun doFrame(now: Long) {
            val dt = (now - lastTick).coerceAtLeast(0) / 1e9
            lastTick = now
            android.os.Trace.beginSection("Twila tick")
            try {
                renderer.inTurn {
                    renderer.apply(TwilaNative.tick(dt))
                    logCrashes()
                    wake(0.0)
                }
            } finally {
                android.os.Trace.endSection()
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
        val wait = TwilaNative.wakeIn().let { if (it < 0) it else (it - since).coerceAtLeast(0.0) }
        when {
            wait < 0 -> ticking = false
            wait < 0.008 -> c.postFrameCallback(tick)
            else -> c.postFrameCallbackDelayed(tick, (wait * 1000).toLong())
        }
    }

    /**
     * One `twila drive` command (dev builds), on the main thread: the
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
        call(TwilaNative.drive(command))
        val reply = TwilaNative.driveReply()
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
            // `twila test`'s `launch(...)`: the app starts over in new views.
            renderer.reset()
            call(TwilaNative.relaunch())
            return "ok\nlaunched\n"
        }
        if (reply.startsWith("tab\n")) {
            // Switch the real tab bar, as a finger would.
            val parts = reply.split('\n')
            val id = parts.getOrNull(1)?.toIntOrNull()
            val i = parts.getOrNull(2)?.toIntOrNull()
            if (id != null && i != null) {
                renderer.selectTab(id, i)
                call(TwilaNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
                return "ok\nshowed tab ${i + 1} of " + TwilaNative.driveReply().removePrefix("ok\n") + "\n"
            }
        }
        if (reply.startsWith("toggle\n")) {
            // Flip the real control, as a finger would.
            val id = reply.removePrefix("toggle\n").trim().toInt()
            val v = renderer.viewOf(id)
            if (v is android.widget.CompoundButton) v.toggle() else call(TwilaNative.changeBool(id, true))
            call(TwilaNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
            return "ok\ntapped " + TwilaNative.driveReply().removePrefix("ok\n") + "\n"
        }
        if (!reply.startsWith("type\n")) return reply
        val rest = reply.removePrefix("type\n")
        val id = rest.substringBefore('\n').toInt()
        val text = rest.substringAfter('\n')
        val v = (renderer.viewOf(id) as? TwilaField)?.edit ?: renderer.viewOf(id)
        if (v is android.widget.EditText) {
            v.setText(text)
            v.setSelection(text.length)
        } else {
            call(TwilaNative.changeText(id, text))
        }
        call(TwilaNative.drive(org.json.JSONArray(listOf("describe", id.toString())).toString()))
        return "ok\ntyped into " + TwilaNative.driveReply().removePrefix("ok\n") + "\n"
    }

    private fun showError(msg: String? = TwilaNative.error()) {
        val box = errorBox
        if (box.parent == null) {
            (root.parent as FrameLayout).addView(
                box,
                FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM),
            )
        }
        box.show(msg ?: "the app didn't start", fatal = !showing)
    }

    private fun hideError() {
        if (errorBox.parent != null) errorBox.clear()
    }
}

/**
 * A dev build's error, at the bottom of the screen: one line by default,
 * the whole message when expanded, and dismissed until a different error
 * comes. An error that stopped the app starting can't be dismissed: there's
 * nothing behind it.
 */
internal class ErrorBox(context: android.content.Context) : android.widget.LinearLayout(context) {
    private val dp = context.resources.displayMetrics.density
    private val summary = TextView(context)
    private val toggle = TextView(context)
    private val dismiss = TextView(context)
    private val full = TextView(context)
    private val scroll = ScrollView(context)
    private var message: String? = null
    private var dismissed: String? = null
    private var expanded = false

    init {
        orientation = VERTICAL
        setBackgroundColor(Color.parseColor("#1D1D1B"))
        val pad = (12 * dp).toInt()
        val bar = android.widget.LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(pad, pad / 2, pad / 2, pad / 2)
        }
        summary.apply {
            setTextColor(Color.parseColor("#FFD7D2"))
            typeface = android.graphics.Typeface.MONOSPACE
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            isSingleLine = true
            ellipsize = android.text.TextUtils.TruncateAt.END
            setOnClickListener { setExpanded(!expanded) }
        }
        bar.addView(summary, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        for ((v, words) in listOf(toggle to "Show", dismiss to "Dismiss")) {
            v.text = words
            v.setTextColor(Color.WHITE)
            v.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            v.typeface = android.graphics.Typeface.DEFAULT_BOLD
            v.gravity = Gravity.CENTER
            v.minHeight = (44 * dp).toInt()
            v.setPadding(pad, 0, pad, 0)
            bar.addView(v, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT))
        }
        toggle.setOnClickListener { setExpanded(!expanded) }
        dismiss.setOnClickListener {
            dismissed = message
            visibility = GONE
        }
        dismiss.contentDescription = "Dismiss the error"
        full.apply {
            setTextColor(Color.parseColor("#FFD7D2"))
            typeface = android.graphics.Typeface.MONOSPACE
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setPadding(pad + pad / 3, 0, pad + pad / 3, pad)
            setTextIsSelectable(true)
        }
        scroll.addView(full)
        addView(bar)
        addView(scroll, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        // Clear of the gesture bar.
        setOnApplyWindowInsetsListener { v, insets ->
            @Suppress("DEPRECATION")
            v.setPadding(0, 0, 0, insets.systemWindowInsetBottom)
            insets
        }
        setExpanded(false)
    }

    /** Shows [msg]; one dismissed stays hidden while it's the same error. */
    fun show(msg: String, fatal: Boolean) {
        if (!fatal && msg == dismissed) return
        if (msg != message) {
            message = msg
            summary.text = msg.lineSequence().firstOrNull { it.isNotBlank() }?.trim() ?: msg
            full.text = msg
        }
        dismiss.visibility = if (fatal) GONE else VISIBLE
        visibility = VISIBLE
        requestApplyInsets()
    }

    /** The error is fixed: gone, and the next one shows again. */
    fun clear() {
        message = null
        dismissed = null
        visibility = GONE
        setExpanded(false)
    }

    private fun setExpanded(on: Boolean) {
        expanded = on
        scroll.visibility = if (on) VISIBLE else GONE
        toggle.text = if (on) "Hide" else "Show"
        toggle.contentDescription = if (on) "Show less of the error" else "Show the whole error"
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        // Expanded, at most half the screen (and 320 dp): the app stays in sight.
        val most = minOf(resources.displayMetrics.heightPixels / 2, (320 * dp).toInt())
        super.onMeasure(widthMeasureSpec, MeasureSpec.makeMeasureSpec(most, MeasureSpec.AT_MOST))
    }
}
