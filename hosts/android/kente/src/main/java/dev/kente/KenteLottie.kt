package dev.kente

import android.content.Context
import android.widget.FrameLayout
import android.widget.ImageView
import com.airbnb.lottie.LottieAnimationView
import com.airbnb.lottie.LottieCompositionFactory
import com.airbnb.lottie.LottieDrawable

/** `Lottie(source, loops:, playing:)` (ADR-026): an animation from the app's
 *  assets or the web, played by Airbnb's lottie-android, fitted inside the
 *  frame. Its own animator draws each frame: no Kente work per frame. It
 *  plays once when it shows (or again and again with `loops`); with
 *  animations off it shows its last frame, still.
 *
 *  Only apps that show a `Lottie` carry the library (`kente build` adds it;
 *  the dev host always has it), so nothing outside this class names it. */
internal class KenteLottie(context: Context) : FrameLayout(context) {
    private val player = LottieAnimationView(context).apply {
        scaleType = ImageView.ScaleType.FIT_CENTER
        // A file that can't load or parse shows nothing, never a crash.
        setFailureListener { }
    }
    private var loaded = false

    var source: String? = null
        set(v) { if (v != field) { field = v; load() } }
    var loops = false
        set(v) { if (v != field) { field = v; update() } }
    var playing = true
        set(v) { if (v != field) { field = v; update() } }

    init {
        isClickable = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        addView(player, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    private fun load() {
        loaded = false
        player.cancelAnimation()
        val s = source ?: return
        if (s.isEmpty()) return
        val scheme = android.net.Uri.parse(s).scheme?.lowercase()
        val task = if (scheme == "http" || scheme == "https") {
            LottieCompositionFactory.fromUrl(context, s)
        } else {
            val file = java.io.File(KenteBridge.assetsDir ?: return, s)
            LottieCompositionFactory.fromJsonInputStream(file.inputStream(), file.path)
        }
        task.addListener { c ->
            if (source != s) return@addListener
            player.setComposition(c)
            player.progress = 0f
            loaded = true
            update()
        }
        task.addFailureListener { }
    }

    private fun motion(): Boolean = android.provider.Settings.Global.getFloat(
        context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
    ) > 0f

    /** Play, hold or loop as the arguments say. */
    private fun update() {
        if (!loaded) return
        player.repeatCount = if (loops) LottieDrawable.INFINITE else 0
        when {
            !motion() -> { player.cancelAnimation(); player.progress = 1f }
            !playing || !isAttachedToWindow -> player.pauseAnimation()
            player.isAnimating -> {}
            // Played once already: shown again, it starts over.
            !loops && player.progress >= 1f -> player.playAnimation()
            player.progress > 0f -> player.resumeAnimation()
            else -> player.playAnimation()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        update()
    }

    override fun onDetachedFromWindow() {
        player.pauseAnimation()
        super.onDetachedFromWindow()
    }
}
