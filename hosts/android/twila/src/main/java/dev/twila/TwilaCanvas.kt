package dev.twila

import android.annotation.SuppressLint
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Handler
import android.os.Looper
import android.os.Trace
import android.view.Choreographer
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.widget.FrameLayout
import java.nio.ByteBuffer
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * A `Canvas` node: the game's view, while it's in sight. Covered by a
 * screen pushed over this one, the canvas lets its surface go (hidden
 * itself, not only under a hidden screen: a `SurfaceView` keeps its
 * buffers until then, four the size of the view) and the game's GPU
 * resources with it, then makes them again when the screen shows. The
 * game itself lives in the runtime and goes on where it was.
 */
class TwilaCanvasFrame(context: Context) : FrameLayout(context) {
    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        val v = if (isVisible) View.VISIBLE else View.INVISIBLE
        for (i in 0 until childCount) getChildAt(i).visibility = v
    }
}

/**
 * A game's canvas (docs/02 §13): a surface the runtime draws into with
 * wgpu. While the surface exists it asks for a frame on every display
 * refresh, and it passes touches and the phone's tilt to the game.
 */
@SuppressLint("ViewConstructor")
class TwilaCanvasView(
    context: Context,
    val game: Int,
    /** Runs a native call and applies its ops, if it gave any. */
    private val send: (() -> ByteBuffer?) -> Unit,
) : SurfaceView(context), SurfaceHolder.Callback, Choreographer.FrameCallback {
    private val density = context.resources.displayMetrics.density
    /**
     * At most 2 pixels a dp: a game's art is drawn for game units, and a
     * denser buffer takes more memory for no sharper picture.
     */
    private val scale = min(density, 2f)
    private var attached = false
    private var running = false
    private var last = 0L
    /** On screen: not on a screen another covers. */
    private var shown = true

    init {
        holder.addCallback(this)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w > 0 && h > 0 && scale < density) {
            holder.setFixedSize((w / density * scale).roundToInt(), (h / density * scale).roundToInt())
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // The buffer is `scale` pixels a dp (see `onSizeChanged`), or the
        // view's own pixels before the fixed size applies.
        val s = if (this.width > 0) width.toFloat() * density / this.width else density
        if (attached) {
            TwilaNative.canvasResize(game, width.toFloat(), height.toFloat(), s)
        } else {
            Trace.beginSection("Twila canvas attach")
            try {
                attached = TwilaNative.canvasAttach(game, holder.surface, width.toFloat(), height.toFloat(), s)
            } finally {
                Trace.endSection()
            }
            if (attached) GpuIdle.cancel()
        }
        play()
    }

    /**
     * Out of sight, the game holds still: a screen pushed over the one
     * this canvas is on hides that screen (INVISIBLE), but its surface
     * lives on, so without this a covered game kept ticking and drawing
     * every frame under the screen on top.
     */
    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        shown = isVisible
        if (isVisible) play() else pause()
    }

    private fun play() {
        if (attached && shown && !running) {
            running = true
            last = 0L
            Tilt.start(context)
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    private fun pause() {
        if (running) {
            running = false
            Choreographer.getInstance().removeFrameCallback(this)
            Tilt.stop()
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        pause()
        if (attached) {
            attached = false
            TwilaNative.canvasDetach(game)
            GpuIdle.later()
        }
    }

    override fun doFrame(frameTimeNanos: Long) {
        if (!running) return
        val dt = if (last == 0L) 0.0 else ((frameTimeNanos - last) / 1e9).coerceIn(0.0, 0.25)
        last = frameTimeNanos
        Tilt.gravity?.let { (x, y) -> TwilaNative.setTilt(x, y) }
        send { TwilaNative.canvasFrame(game, dt) }
        if (running) Choreographer.getInstance().postFrameCallback(this)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        fun one(i: Int, phase: Int) =
            TwilaNative.canvasTouch(game, phase, e.getPointerId(i).toLong(), e.getX(i) / density, e.getY(i) / density)
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> one(e.actionIndex, 0)
            MotionEvent.ACTION_MOVE -> for (i in 0 until e.pointerCount) one(i, 1)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> one(e.actionIndex, 2)
            MotionEvent.ACTION_CANCEL -> for (i in 0 until e.pointerCount) one(i, 2)
        }
        return true
    }
}

/**
 * The GPU device goes a while after the last canvas does, as Android's own
 * UI lets its GPU context go 10 s after its last frame: a screen with no
 * game in sight doesn't hold the device (about 20 MB on an Adreno phone),
 * and a game back within 10 s (the menu's, after its store) doesn't wait
 * for a new one.
 */
private object GpuIdle {
    private val handler = Handler(Looper.getMainLooper())
    private val release = Runnable { TwilaNative.canvasIdle() }

    fun later() {
        handler.removeCallbacks(release)
        handler.postDelayed(release, 10_000)
    }

    fun cancel() = handler.removeCallbacks(release)
}

/**
 * Gravity while a game shows, as iOS gives it: x leans right, y leans
 * towards the person, each -1 to 1. Needs no permission.
 */
object Tilt : SensorEventListener {
    private var users = 0
    private var manager: SensorManager? = null
    var gravity: Pair<Double, Double>? = null
        private set

    fun start(context: Context) {
        users += 1
        if (users > 1) return
        val m = context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager ?: return
        val s = m.getDefaultSensor(Sensor.TYPE_GRAVITY) ?: m.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) ?: return
        manager = m
        m.registerListener(this, s, SensorManager.SENSOR_DELAY_GAME)
    }

    fun stop() {
        users = maxOf(0, users - 1)
        if (users == 0) {
            manager?.unregisterListener(this)
            manager = null
            gravity = null
        }
    }

    override fun onSensorChanged(e: SensorEvent) {
        // Android reports the push against gravity (upright: y = +9.8);
        // iOS reports gravity itself. Turn it round and scale it to 1.
        val g = SensorManager.GRAVITY_EARTH
        gravity = Pair((-e.values[0] / g).toDouble().coerceIn(-1.0, 1.0), (e.values[1] / g).toDouble().coerceIn(-1.0, 1.0))
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}
