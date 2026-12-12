package dev.twila

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Bundle
import android.view.MotionEvent
import android.widget.FrameLayout
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper
import org.maplibre.android.MapLibre
import org.maplibre.android.annotations.Icon
import org.maplibre.android.annotations.IconFactory
import org.maplibre.android.annotations.Marker
import org.maplibre.android.annotations.MarkerOptions
import org.maplibre.android.annotations.Polyline
import org.maplibre.android.annotations.PolylineOptions
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView

/** What a `Map` draws with: twila.toml's `[maps] style` (ADR-021). */
object TwilaMaps {
    /** OpenFreeMap's style: free, and needs no key. */
    const val DEFAULT_STYLE = "https://tiles.openfreemap.org/styles/liberty"

    /** Its sister for dark mode; a style of the app's own is used as it is. */
    private const val DARK_STYLE = "https://tiles.openfreemap.org/styles/dark"

    /** Set by the dev host from the dev server; else the app's manifest says. */
    @JvmStatic var style: String? = null

    internal fun style(context: Context): String {
        val s = chosen(context)
        return if (s == DEFAULT_STYLE && ViewRenderer.dark) DARK_STYLE else s
    }

    private fun chosen(context: Context): String {
        style?.let { return it }
        return try {
            val info = context.packageManager.getApplicationInfo(
                context.packageName, android.content.pm.PackageManager.GET_META_DATA,
            )
            info.metaData?.getString("dev.twila.maps.style") ?: DEFAULT_STYLE
        } catch (_: Exception) {
            DEFAULT_STYLE
        }
    }
}

/**
 * `Map`: MapLibre around the app's center, with its pins. The center and
 * zoom come one at a time, so they're applied together after the ops. It
 * reports where the person panned to ([moved]) and which pin they tapped
 * ([picked]); never a move the app made. TalkBack reads each pin.
 */
internal class TwilaMap(context: Context) : FrameLayout(context) {
    private val view: MapView
    private var map: MapLibreMap? = null
    var moved: ((Double, Double) -> Unit)? = null
    var picked: ((Int) -> Unit)? = null
    var picks = false

    var latitude = 0.0
        set(v) { if (v != field) { field = v; stale() } }
    var longitude = 0.0
        set(v) { if (v != field) { field = v; stale() } }
    var zoom = 14.0
        set(v) { if (v != field) { field = v; stale() } }
    var pins = ""
        set(v) { if (v != field) { field = v; placePins() } }

    /** Places in order, with a line through them, under the pins. */
    var route = ""
        set(v) { if (v != field) { field = v; drawRoute() } }
    private var line: Polyline? = null

    private class Pin(val lat: Double, val lng: Double, val title: String, val subtitle: String, val color: Int)
    private var list = emptyList<Pin>()
    private val markers = HashMap<Long, Int>()
    private var pending = false
    private var shown = false
    /** The person is dragging or pinching the map. */
    private var touched = false
    private var released = false
    private val reader = PinReader()

    init {
        MapLibre.getInstance(context)
        // A texture, not a surface: `radius:` can cut its corners, and it
        // scrolls and fades with what's round it.
        view = MapView(context, MapLibreMapOptions.createFromAttributes(context).textureMode(true))
        view.onCreate(null)
        addView(view, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        ViewCompat.setAccessibilityDelegate(this, reader)
        contentDescription = "Map"
        view.getMapAsync { m ->
            map = m
            m.setStyle(TwilaMaps.style(context))
            m.uiSettings.isRotateGesturesEnabled = false
            m.addOnCameraMoveStartedListener { reason ->
                if (reason == MapLibreMap.OnCameraMoveStartedListener.REASON_API_GESTURE) touched = true
            }
            m.addOnCameraIdleListener {
                reader.invalidateRoot()
                if (!touched) return@addOnCameraIdleListener
                touched = false
                val c = m.cameraPosition.target ?: return@addOnCameraIdleListener
                // Where the app thinks it is now, so the answer doesn't move it again.
                latitude = c.latitude
                longitude = c.longitude
                pending = false
                moved?.invoke(c.latitude, c.longitude)
            }
            m.setOnMarkerClickListener { marker: Marker ->
                markers[marker.id]?.let { if (picks) picked?.invoke(it) }
                false // and show its title
            }
            drawRoute()
            placePins()
            pending = true
            camera()
        }
    }

    private fun stale() {
        if (pending) return
        pending = true
        post { camera() }
    }

    private fun camera() {
        val m = map ?: return
        if (!pending) return
        pending = false
        // Twila's zoom counts 256-point tiles, as Apple's and Google's maps
        // do; MapLibre's are 512.
        val at = CameraPosition.Builder().target(LatLng(latitude, longitude)).zoom(zoom - 1).build()
        if (shown) m.animateCamera(CameraUpdateFactory.newCameraPosition(at), 300)
        else m.cameraPosition = at
        shown = true
    }

    private fun placePins() {
        list = pins.split('\n').mapNotNull { line ->
            val f = line.split('\t')
            val lat = f.getOrNull(0)?.toDoubleOrNull() ?: return@mapNotNull null
            val lng = f.getOrNull(1)?.toDoubleOrNull() ?: return@mapNotNull null
            Pin(lat, lng, f.getOrNull(2) ?: "", f.getOrNull(3) ?: "", pinColor(f.getOrNull(4)))
        }
        reader.invalidateRoot()
        val m = map ?: return
        m.markers.forEach { m.removeMarker(it) }
        markers.clear()
        list.forEachIndexed { i, p ->
            val options = MarkerOptions().position(LatLng(p.lat, p.lng)).title(p.title).icon(pinIcon(p.color))
            if (p.subtitle.isNotEmpty()) options.snippet(p.subtitle)
            markers[m.addMarker(options).id] = i
        }
    }

    private fun drawRoute() {
        val m = map ?: return
        line?.let { m.removePolyline(it) }
        line = null
        val points = route.split('\n').mapNotNull { l ->
            val f = l.split('\t')
            LatLng(f.getOrNull(0)?.toDoubleOrNull() ?: return@mapNotNull null, f.getOrNull(1)?.toDoubleOrNull() ?: return@mapNotNull null)
        }
        if (points.size < 2) return
        line = m.addPolyline(PolylineOptions().addAll(points).color(ViewRenderer.PRIMARY).width(4f))
    }

    /** `Pin(color:)`: `#RRGGBB`, or a color's name; the theme's primary without one. */
    private fun pinColor(word: String?): Int = when {
        word.isNullOrEmpty() -> ViewRenderer.PRIMARY
        word.startsWith("#") -> try { android.graphics.Color.parseColor(word) } catch (_: IllegalArgumentException) { ViewRenderer.PRIMARY }
        else -> when (word) {
            "success" -> ViewRenderer.SUCCESS
            "danger", "error" -> ViewRenderer.DANGER
            "warning" -> ViewRenderer.WARN
            "muted", "secondary" -> ViewRenderer.MUTED
            "text", "ink" -> ViewRenderer.INK
            else -> ViewRenderer.NAMED[word] ?: ViewRenderer.PRIMARY
        }
    }

    /** MapLibre's marker in each color asked for, as on iOS and the web. */
    private val tinted = HashMap<Int, Icon>()

    private fun pinIcon(c: Int): Icon {
        tinted[c]?.let { return it }
        val base = IconFactory.getInstance(context).defaultMarker().bitmap
        val out = base.copy(Bitmap.Config.ARGB_8888, true)
        val px = IntArray(out.width * out.height)
        out.getPixels(px, 0, out.width, 0, 0, out.width, out.height)
        // The marker is a red drop with a white dot and a soft shadow:
        // recolor the red, keeping its shading, and leave the rest.
        for (i in px.indices) {
            val p = px[i]
            val r = (p shr 16) and 0xFF
            val g = (p shr 8) and 0xFF
            if (r - g < 60) continue
            val shade = r / 255f
            px[i] = (p and -0x1000000) or
                (((((c shr 16) and 0xFF) * shade).toInt()) shl 16) or
                (((((c shr 8) and 0xFF) * shade).toInt()) shl 8) or
                ((c and 0xFF) * shade).toInt()
        }
        out.setPixels(px, 0, out.width, 0, 0, out.width, out.height)
        val icon = IconFactory.getInstance(context).fromBitmap(out)
        tinted[c] = icon
        return icon
    }

    /** Gone from the screen for good: the map lets go of what it holds. */
    fun release() {
        released = true
        if (!isAttachedToWindow) view.onDestroy()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        view.onStart()
        view.onResume()
    }

    override fun onDetachedFromWindow() {
        view.onPause()
        view.onStop()
        if (released) view.onDestroy()
        super.onDetachedFromWindow()
    }

    override fun dispatchHoverEvent(event: MotionEvent): Boolean =
        reader.dispatchHoverEvent(event) || super.dispatchHoverEvent(event)

    /** TalkBack: each pin on screen is a stop, a button when it can be tapped. */
    private inner class PinReader : ExploreByTouchHelper(this@TwilaMap) {
        private fun spot(i: Int): Rect? {
            val m = map ?: return null
            val p = list.getOrNull(i) ?: return null
            val pt = m.projection.toScreenLocation(LatLng(p.lat, p.lng))
            val r = (24 * resources.displayMetrics.density).toInt()
            val box = Rect(pt.x.toInt() - r, pt.y.toInt() - 2 * r, pt.x.toInt() + r, pt.y.toInt())
            return if (box.intersect(0, 0, width, height)) box else null
        }

        override fun getVirtualViewAt(x: Float, y: Float): Int =
            list.indices.firstOrNull { spot(it)?.contains(x.toInt(), y.toInt()) == true } ?: INVALID_ID

        override fun getVisibleVirtualViews(ids: MutableList<Int>) {
            list.indices.filter { spot(it) != null }.forEach { ids.add(it) }
        }

        override fun onPopulateNodeForVirtualView(id: Int, node: AccessibilityNodeInfoCompat) {
            val p = list.getOrNull(id)
            node.contentDescription = when {
                p == null -> ""
                p.subtitle.isEmpty() -> p.title
                else -> "${p.title}, ${p.subtitle}"
            }
            @Suppress("DEPRECATION")
            node.setBoundsInParent(spot(id) ?: Rect(0, 0, 1, 1))
            if (picks) {
                node.className = "android.widget.Button"
                node.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
            }
        }

        override fun onPerformActionForVirtualView(id: Int, action: Int, args: Bundle?): Boolean {
            if (action != AccessibilityNodeInfoCompat.ACTION_CLICK || !picks || id !in list.indices) return false
            picked?.invoke(id)
            return true
        }
    }
}
