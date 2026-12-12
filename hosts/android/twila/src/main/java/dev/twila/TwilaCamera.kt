package dev.twila

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Matrix
import android.graphics.RectF
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.os.Handler
import android.os.HandlerThread
import android.util.Size
import android.view.Surface
import android.view.TextureView
import android.widget.FrameLayout
import java.io.File
import java.lang.ref.WeakReference
import java.util.UUID
import kotlin.math.max

/**
 * `CameraView()`: what the phone's camera sees, filling its box, and
 * `Camera.capture()`, the picture it shows (ADR-058), with the platform's
 * Camera2. The camera runs only while a view of it is on the screen.
 */
internal class TwilaCamera(context: Context) : FrameLayout(context), TextureView.SurfaceTextureListener {
    private val screen = TextureView(context)

    companion object {
        private var showing = WeakReference<TwilaCamera>(null)

        fun register() {
            TwilaBridge.register("camera", "available") { _, _ ->
                val c = TwilaBridge.activity?.getSystemService(CameraManager::class.java)
                TwilaBridge.Answer.Now(try { c?.cameraIdList?.isNotEmpty() == true } catch (_: Exception) { false })
            }
            TwilaBridge.register("camera", "capture") { _, reply ->
                val v = showing.get()
                val b = if (v?.session != null) v.shown() else null
                val a = TwilaBridge.activity
                if (b == null || a == null) return@register TwilaBridge.Answer.Now(null)
                Pictures.away(reply) {
                    val dir = File(a.filesDir, "photos").apply { mkdirs() }
                    val file = File(dir, UUID.randomUUID().toString() + ".jpg")
                    file.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 88, it) }
                    file.path
                }
                TwilaBridge.Answer.Later
            }
        }
    }

    var front = false
        set(v) { if (v != field) { field = v; stop(); open() } }

    private var thread: HandlerThread? = null
    private var device: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var size = Size(1280, 720)

    init {
        setBackgroundColor(android.graphics.Color.BLACK)
        screen.surfaceTextureListener = this
        addView(screen, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        contentDescription = "Camera"
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        showing = WeakReference(this)
    }

    override fun onDetachedFromWindow() {
        stop()
        if (showing.get() === this) showing = WeakReference(null)
        super.onDetachedFromWindow()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == VISIBLE) open() else stop()
    }

    override fun onSurfaceTextureAvailable(s: SurfaceTexture, w: Int, h: Int) = open()
    override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, w: Int, h: Int) = fit()
    override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean { stop(); return true }
    override fun onSurfaceTextureUpdated(s: SurfaceTexture) {}

    private fun open() {
        val a = context as? Activity ?: return
        if (!screen.isAvailable || thread != null) return
        DeviceServices.ask(a, "camera") { ok ->
            if (ok && isAttachedToWindow && screen.isAvailable && thread == null) start(a)
        }
    }

    @SuppressLint("MissingPermission")
    private fun start(a: Activity) {
        if (a.checkSelfPermission(android.Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return
        val cameras = a.getSystemService(CameraManager::class.java) ?: return
        try {
            val facing = if (front) CameraCharacteristics.LENS_FACING_FRONT else CameraCharacteristics.LENS_FACING_BACK
            val id = cameras.cameraIdList.firstOrNull {
                cameras.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) == facing
            } ?: cameras.cameraIdList.firstOrNull() ?: return
            val sizes = cameras.getCameraCharacteristics(id)
                .get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
                ?.getOutputSizes(SurfaceTexture::class.java)
            // The sharpest up to full HD: previews are sure to run at it.
            sizes?.filter { it.width <= 1920 && it.height <= 1080 }?.maxByOrNull { it.width * it.height }?.let { size = it }
            val t = HandlerThread("twila-camera").apply { start() }
            thread = t
            val h = Handler(t.looper)
            fit()
            cameras.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(d: CameraDevice) {
                    val texture = screen.surfaceTexture
                    if (thread !== t || texture == null) return d.close()
                    device = d
                    texture.setDefaultBufferSize(size.width, size.height)
                    val surface = Surface(texture)
                    val request = d.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW).apply {
                        addTarget(surface)
                        set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
                    }.build()
                    @Suppress("DEPRECATION")
                    d.createCaptureSession(listOf(surface), object : CameraCaptureSession.StateCallback() {
                        override fun onConfigured(s: CameraCaptureSession) {
                            try {
                                s.setRepeatingRequest(request, null, h)
                                session = s
                            } catch (e: Exception) {
                                android.util.Log.w("Twila", "CameraView: ${e.message}")
                            }
                        }
                        override fun onConfigureFailed(s: CameraCaptureSession) {}
                    }, h)
                }
                override fun onDisconnected(d: CameraDevice) = d.close()
                override fun onError(d: CameraDevice, error: Int) {
                    android.util.Log.w("Twila", "CameraView: the camera failed ($error)")
                    d.close()
                }
            }, h)
        } catch (e: Exception) {
            android.util.Log.w("Twila", "CameraView: ${e.message}")
            stop()
        }
    }

    /** What the box shows: the texture's bitmap has the camera's whole
     *  picture, so it's drawn as it's shown. */
    private var overTop = 0
    private var overBottom = 0

    /** How much of it runs under the phone's bars (`bleed:`). */
    fun hide(top: Int, bottom: Int) {
        overTop = top
        overBottom = bottom
    }

    private fun shown(): Bitmap? {
        val raw = screen.getBitmap() ?: return null
        val out = Bitmap.createBitmap(width, maxOf(1, height - overTop - overBottom), Bitmap.Config.ARGB_8888)
        android.graphics.Canvas(out).apply { translate(0f, -overTop.toFloat()) }.drawBitmap(raw, screen.getTransform(null), android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG))
        return out
    }

    private fun stop() {
        session = null
        device?.close()
        device = null
        thread?.quitSafely()
        thread = null
    }

    /** The picture fills the box, its middle showing. TextureView stretches
     *  what the camera gives (upright in portrait) to the view first. */
    private fun fit() {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0 || h <= 0) return
        val turn = when (display?.rotation) {
            Surface.ROTATION_90 -> 270f
            Surface.ROTATION_270 -> 90f
            Surface.ROTATION_180 -> 180f
            else -> 0f
        }
        val sideways = turn == 90f || turn == 270f
        val (pw, ph) = if (sideways) size.width.toFloat() to size.height.toFloat() else size.height.toFloat() to size.width.toFloat()
        val m = Matrix()
        val view = RectF(0f, 0f, w, h)
        if (sideways) {
            m.setRectToRect(view, RectF((w - h) / 2, (h - w) / 2, (w + h) / 2, (h + w) / 2), Matrix.ScaleToFit.FILL)
            m.postRotate(turn, w / 2, h / 2)
            val k = max(w / pw, h / ph)
            m.postScale(pw * k / w, ph * k / h, w / 2, h / 2)
        } else {
            val k = max(w / pw, h / ph)
            m.setScale(pw * k / w, ph * k / h, w / 2, h / 2)
            if (turn == 180f) m.postRotate(180f, w / 2, h / 2)
        }
        screen.setTransform(m)
    }
}
