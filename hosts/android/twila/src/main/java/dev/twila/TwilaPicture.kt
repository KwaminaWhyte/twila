package dev.twila

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import java.io.File
import java.util.UUID
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * `Picture` (core.twl, ADR-058): a view drawn as a PNG, a piece cut from a
 * picture, and a subject cut out of its background. Each new picture is a
 * file of its own in the app's `pictures` folder.
 */
internal object Pictures {
    private val main = Handler(Looper.getMainLooper())

    fun register() {
        // `Picture.of { ... }`: the runtime has laid the view out off the
        // screen as node `node` (as for `Share.image`).
        TwilaBridge.register("picture", "view") { args, reply ->
            val node = args.optInt("node")
            whenDrawn(node) { v ->
                if (v == null || v.width <= 0 || v.height <= 0) return@whenDrawn reply(null)
                val bitmap = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
                val drawn = try {
                    v.draw(Canvas(bitmap))
                    true
                } catch (e: Exception) {
                    android.util.Log.w("Twila", "Picture.of: couldn't draw it: ${e.message}")
                    false
                }
                if (!drawn) return@whenDrawn reply(null)
                away(reply) { save(bitmap) }
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("picture", "crop") { args, reply ->
            away(reply) {
                load(args.optString("path"))?.let {
                    crop(
                        it, args.optDouble("x", 0.0), args.optDouble("y", 0.0),
                        args.optDouble("width", 1.0), args.optDouble("height", 1.0), args.optDouble("radius", 0.0),
                    )
                }?.let(::save)
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("picture", "cutout") { args, reply ->
            val border = args.optDouble("border", 0.0)
            away(reply) {
                load(args.optString("path"))?.let(::cutout)
                    ?.let { if (border > 0) edged(it, border) else it }?.let(::save)
            }
            TwilaBridge.Answer.Later
        }
    }

    /** The view showing [node], once this batch of ops is in and the
     *  pictures inside it have loaded (or five seconds have gone). */
    fun whenDrawn(node: Int, tries: Int = 100, then: (android.view.View?) -> Unit) {
        main.postDelayed({
            val v = TwilaBridge.activity?.viewOf(node)
            if (v != null && tries > 0 && (v.width <= 0 || waits(v))) whenDrawn(node, tries - 1, then)
            else then(v)
        }, 50)
    }

    /** A picture in [v] is on its way; one fading in shows at once. */
    private fun waits(v: android.view.View): Boolean {
        if (v is TwilaImage) {
            v.settle()
            return v.waiting
        }
        val g = v as? android.view.ViewGroup ?: return false
        var any = false
        for (i in 0 until g.childCount) any = waits(g.getChildAt(i)) || any
        return any
    }

    /** [work] off the main thread, its answer back on it. */
    fun away(reply: (Any?) -> Unit, work: () -> Any?) {
        Thread {
            val out = try {
                work()
            } catch (e: Exception) {
                android.util.Log.w("Twila", "Picture: ${e.message}")
                null
            } catch (_: OutOfMemoryError) {
                null
            }
            main.post { reply(out) }
        }.start()
    }

    /** Upright, and no bigger than a screen needs. */
    private fun load(path: String): Bitmap? {
        val a = TwilaBridge.activity ?: return null
        if (!path.startsWith("/")) {
            return a.assets.open("twila-assets/$path").use { BitmapFactory.decodeStream(it) }
        }
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, size)
        val o = BitmapFactory.Options()
        while (max(size.outWidth, size.outHeight) / (o.inSampleSize.coerceAtLeast(1) * 2) >= 1600) {
            o.inSampleSize = o.inSampleSize.coerceAtLeast(1) * 2
        }
        val b = BitmapFactory.decodeFile(path, o) ?: return null
        val turn = when (android.media.ExifInterface(path).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) {
            android.media.ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            android.media.ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            android.media.ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> 0f
        }
        val k = min(1f, 1600f / max(b.width, b.height))
        if (turn == 0f && k == 1f) return b
        return Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postScale(k, k); postRotate(turn) }, true)
    }

    fun save(b: Bitmap): String? {
        val a = TwilaBridge.activity ?: return null
        val dir = File(a.filesDir, "pictures").apply { mkdirs() }
        val file = File(dir, UUID.randomUUID().toString() + ".png")
        file.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return file.path
    }

    /** `x`, `y`, `width` and `height` are shares of the picture, 0 to 1;
     *  `radius` is a share of the piece's shorter side. */
    private fun crop(b: Bitmap, x: Double, y: Double, width: Double, height: Double, radius: Double): Bitmap? {
        val l = (x * b.width).roundToInt().coerceIn(0, b.width)
        val t = (y * b.height).roundToInt().coerceIn(0, b.height)
        val w = min((width * b.width).roundToInt(), b.width - l)
        val h = min((height * b.height).roundToInt(), b.height - t)
        if (w < 1 || h < 1) return null
        val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(out)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        if (radius > 0) {
            val r = (min(radius, 0.5) * min(w, h)).toFloat()
            c.drawRoundRect(RectF(0f, 0f, w.toFloat(), h.toFloat()), r, r, paint)
            paint.xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC_IN)
        }
        c.drawBitmap(b, -l.toFloat(), -t.toFloat(), paint)
        return out
    }

    /** What stands out from the background. Android has no "lift subject"
     *  of its own, so this finds subjects on a plain background only. */
    private fun cutout(b: Bitmap): Bitmap? {
        val k = 256f / max(b.width, b.height)
        val w = max(1, (b.width * k).toInt())
        val h = max(1, (b.height * k).toInt())
        val px = IntArray(w * h)
        Bitmap.createScaledBitmap(b, w, h, true).copy(Bitmap.Config.ARGB_8888, false).getPixels(px, 0, w, 0, 0, w, h)
        val (mask, box) = plainMask(px, w, h) ?: return null
        val shape = Bitmap.createBitmap(IntArray(w * h) { Color.argb(mask[it], 255, 255, 255) }, w, h, Bitmap.Config.ARGB_8888)
        val out = Bitmap.createBitmap(b.width, b.height, Bitmap.Config.ARGB_8888)
        val c = Canvas(out)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        val full = RectF(0f, 0f, b.width.toFloat(), b.height.toFloat())
        c.drawBitmap(shape, null, full, paint)
        paint.xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC_IN)
        c.drawBitmap(b, null, full, paint)
        return crop(
            out, box[0].toDouble() / w, box[1].toDouble() / h,
            (box[2] - box[0] + 1).toDouble() / w, (box[3] - box[1] + 1).toDouble() / h, 0.0,
        )
    }

    /** Which pixels aren't the background the edges show: a mask with soft
     *  edges and the box around it, or null when nothing stands out. iOS's
     *  `twilaPlainMask` is the same. */
    private fun plainMask(px: IntArray, w: Int, h: Int): Pair<IntArray, IntArray>? {
        fun ch(p: Int, c: Int) = (px[p] shr (16 - 8 * c)) and 0xFF
        val back = BooleanArray(w * h)
        val queue = IntArray(w * h)
        var tail = 0
        val sum = IntArray(3)
        fun edge(p: Int) {
            if (back[p]) return
            back[p] = true
            queue[tail++] = p
            for (c in 0..2) sum[c] += ch(p, c)
        }
        for (x in 0 until w) { edge(x); edge((h - 1) * w + x) }
        for (y in 0 until h) { edge(y * w); edge(y * w + w - 1) }
        val mean = IntArray(3) { sum[it] / max(tail, 1) }
        fun around(p: Int, go: (Int) -> Unit) {
            val x = p % w
            val y = p / w
            if (x > 0) go(p - 1)
            if (x < w - 1) go(p + 1)
            if (y > 0) go(p - w)
            if (y < h - 1) go(p + w)
        }
        var at = 0
        while (at < tail) {
            val p = queue[at++]
            around(p) { q ->
                if (!back[q] && (0..2).sumOf { abs(ch(q, it) - ch(p, it)) } < 26 &&
                    (0..2).sumOf { abs(ch(q, it) - mean[it]) } < 130
                ) {
                    back[q] = true
                    queue[tail++] = q
                }
            }
        }
        // The biggest piece left is the subject.
        val piece = IntArray(w * h)
        var best = 0
        var most = 0
        var next = 0
        for (s in 0 until w * h) {
            if (back[s] || piece[s] != 0) continue
            next++
            piece[s] = next
            queue[0] = s
            var n = 1
            var i = 0
            while (i < n) around(queue[i++]) { q ->
                if (!back[q] && piece[q] == 0) { piece[q] = next; queue[n++] = q }
            }
            if (n > most) { most = n; best = next }
        }
        if (most <= w * h / 50 || most >= w * h * 9 / 10) return null
        val out = IntArray(w * h)
        val box = intArrayOf(w, h, 0, 0)
        for (y in 0 until h) for (x in 0 until w) {
            // A 3 by 3 average: no stairs along the edge.
            var hit = 0
            var n = 0
            for (dy in -1..1) for (dx in -1..1) {
                if (x + dx !in 0 until w || y + dy !in 0 until h) continue
                n++
                if (piece[(y + dy) * w + x + dx] == best) hit++
            }
            if (hit == 0) continue
            out[y * w + x] = hit * 255 / n
            box[0] = min(box[0], x)
            box[1] = min(box[1], y)
            box[2] = max(box[2], x)
            box[3] = max(box[3], y)
        }
        return out to box
    }

    /** A white edge all round, `border` of the longer side wide: a die-cut
     *  sticker. */
    private fun edged(b: Bitmap, border: Double): Bitmap {
        val e = (min(border, 0.25) * max(b.width, b.height)).roundToInt().toFloat()
        val out = Bitmap.createBitmap(b.width + (e * 2).toInt(), b.height + (e * 2).toInt(), Bitmap.Config.ARGB_8888)
        val c = Canvas(out)
        val white = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        white.colorFilter = PorterDuffColorFilter(Color.WHITE, PorterDuff.Mode.SRC_IN)
        for (ring in floatArrayOf(e, e * 0.5f)) for (n in 0 until 48) {
            val a = n / 48.0 * 2 * Math.PI
            c.drawBitmap(b, e + (cos(a) * ring).toFloat(), e + (sin(a) * ring).toFloat(), white)
        }
        c.drawBitmap(b, e, e, null)
        return out
    }
}
