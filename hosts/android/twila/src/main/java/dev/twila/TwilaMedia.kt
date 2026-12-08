package dev.twila

import android.Manifest
import android.app.Activity
import android.app.Dialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.MediaRecorder
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.util.Log
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageButton
import org.json.JSONArray
import java.io.File
import java.util.UUID

/**
 * `Camera.recordVideo`, `Photos.pick`, `files.pick`, `Scanner.scan` and
 * `Audio` (core.twl, ADR-032). What the person picks or records is copied
 * into the app's folder and given as a full path, for `Image`, `Video`,
 * `files.read` and `http.upload`.
 */
internal object Media {
    const val VIDEO = 0x4B20
    const val PHOTOS = 0x4B21
    const val FILES = 0x4B22
    private var video: Pair<File, (Any?) -> Unit>? = null
    private var picking: Pair<Int, (Any?) -> Unit>? = null

    fun register() {
        TwilaBridge.register("camera", "recordVideo") { _, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            // Filming records sound too.
            withCamera(a, listOf("camera", "microphone"), { reply(null) }) { record(a, reply) }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("photos", "pick") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(JSONArray())
            val limit = maxOf(1, args.optInt("limit", 1))
            val type = when (args.optString("kind")) {
                "videos" -> "video/*"
                "any" -> null
                else -> "image/*"
            }
            // The system's photo picker (Android 13+) shows only what the
            // person picks, so it needs no permission; before that, the
            // phone's own chooser.
            val pick = if (Build.VERSION.SDK_INT >= 33) {
                Intent(MediaStore.ACTION_PICK_IMAGES).apply {
                    if (type != null) setType(type)
                    if (limit > 1) putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, minOf(limit, MediaStore.getPickImagesMaxLimit()))
                }
            } else {
                Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).apply {
                    setType(type ?: "*/*")
                    if (type == null) putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("image/*", "video/*"))
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, limit > 1)
                }
            }
            start(a, pick, PHOTOS, limit, reply)
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("files", "pick") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(JSONArray())
            val limit = maxOf(1, args.optInt("limit", 1))
            val kinds = args.optJSONArray("types")?.let { t -> List(t.length()) { t.optString(it) } } ?: listOf("any")
            val types = kinds.flatMap {
                when (it) {
                    "pdf" -> listOf("application/pdf")
                    "image" -> listOf("image/*")
                    "video" -> listOf("video/*")
                    "audio" -> listOf("audio/*")
                    "text" -> listOf("text/plain", "text/csv", "text/comma-separated-values", "application/json")
                    else -> listOf("*/*")
                }
            }.distinct()
            val pick = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).apply {
                setType(types.singleOrNull() ?: "*/*")
                if (types.size > 1) putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
                putExtra(Intent.EXTRA_ALLOW_MULTIPLE, limit > 1)
            }
            start(a, pick, FILES, limit, reply)
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("scanner", "scan") { args, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            val kinds = args.optJSONArray("kinds")?.let { k -> List(k.length()) { k.optString(it) } } ?: listOf("qr")
            DeviceServices.ask(a, "camera") { ok ->
                if (!ok) reply(null) else Scanner.show(a, kinds, reply)
            }
            TwilaBridge.Answer.Later
        }
        Player.register()
    }

    /**
     * The camera app needs the CAMERA permission when the app's manifest
     * names it (Android refuses otherwise): ask for [kinds] first.
     */
    fun withCamera(a: Activity, kinds: List<String>, no: () -> Unit, go: () -> Unit) {
        val needs = kinds.filter { k ->
            val name = if (k == "camera") Manifest.permission.CAMERA else Manifest.permission.RECORD_AUDIO
            DeviceServices.declared(a, name) && a.checkSelfPermission(name) != PackageManager.PERMISSION_GRANTED
        }
        if (needs.isEmpty()) return go()
        DeviceServices.ask(a, needs.first()) { ok ->
            if (ok) withCamera(a, needs.drop(1), no, go) else no()
        }
    }

    private fun record(a: Activity, reply: (Any?) -> Unit) {
        val dir = File(a.filesDir, "videos").apply { mkdirs() }
        val file = File(dir, UUID.randomUUID().toString() + ".mp4")
        val uri = androidx.core.content.FileProvider.getUriForFile(a, a.packageName + ".twila.files", file)
        val take = Intent(MediaStore.ACTION_VIDEO_CAPTURE)
            .putExtra(MediaStore.EXTRA_OUTPUT, uri)
            .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        try {
            video = file to reply
            @Suppress("DEPRECATION")
            a.startActivityForResult(take, VIDEO)
        } catch (_: ActivityNotFoundException) {
            video = null
            reply(null)
        }
    }

    private fun start(a: Activity, intent: Intent, request: Int, limit: Int, reply: (Any?) -> Unit) {
        // One picker at a time: an earlier one still out gets nothing.
        picking?.second?.invoke(JSONArray())
        picking = limit to reply
        try {
            @Suppress("DEPRECATION")
            a.startActivityForResult(intent, request)
        } catch (_: ActivityNotFoundException) {
            picking = null
            reply(JSONArray())
        }
    }

    /** The activity's result for a request made here. */
    fun result(request: Int, ok: Boolean, data: Intent?) {
        when (request) {
            VIDEO -> {
                val (file, reply) = video ?: return
                video = null
                reply(if (ok && file.length() > 0) file.path else null.also { file.delete() })
            }
            PHOTOS, FILES -> {
                val (limit, reply) = picking ?: return
                picking = null
                val a = TwilaBridge.activity
                if (!ok || data == null || a == null) return reply(JSONArray())
                val uris = ArrayList<Uri>()
                data.clipData?.let { c -> for (i in 0 until c.itemCount) uris.add(c.getItemAt(i).uri) }
                if (uris.isEmpty()) data.data?.let { uris.add(it) }
                val folder = if (request == PHOTOS) "photos" else "picked"
                // Copied off the main thread: a video can be large.
                Thread {
                    val paths = uris.take(limit).mapNotNull { keep(a, it, folder) }
                    reply(JSONArray(paths))
                }.start()
            }
        }
    }

    /** A copy of [uri] in the app's folder (`<folder>/<id>/<its name>`): its path. */
    private fun keep(a: Activity, uri: Uri, folder: String): String? = try {
        var name = a.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
        if (name.isNullOrBlank() || name.contains('/')) name = "file"
        val dir = File(File(a.filesDir, folder), UUID.randomUUID().toString()).apply { mkdirs() }
        val to = File(dir, name)
        a.contentResolver.openInputStream(uri)?.use { input -> to.outputStream().use { input.copyTo(it) } }
        to.takeIf { it.length() > 0 }?.path
    } catch (e: Exception) {
        Log.w("Twila", "couldn't keep a picked file: ${e.message}")
        null
    }
}

/**
 * `Scanner.scan`: the camera full screen until it reads a code, with ZXing
 * (zxing-android-embedded: no Play services, every Android phone). Only
 * apps that scan carry it: `twila build` adds it to theirs (ADR-032).
 */
private object Scanner {
    fun show(a: Activity, kinds: List<String>, reply: (Any?) -> Unit) {
        try {
            open(a, kinds, reply)
        } catch (_: NoClassDefFoundError) {
            Log.w("Twila", "no scanner: this build has no ZXing library")
            reply(null)
        }
    }

    private fun open(a: Activity, kinds: List<String>, reply: (Any?) -> Unit) {
        val formats = kinds.mapNotNull {
            when (it) {
                "qr" -> com.google.zxing.BarcodeFormat.QR_CODE
                "ean13" -> com.google.zxing.BarcodeFormat.EAN_13
                "ean8" -> com.google.zxing.BarcodeFormat.EAN_8
                "upcE" -> com.google.zxing.BarcodeFormat.UPC_E
                "code128" -> com.google.zxing.BarcodeFormat.CODE_128
                "code39" -> com.google.zxing.BarcodeFormat.CODE_39
                "pdf417" -> com.google.zxing.BarcodeFormat.PDF_417
                "aztec" -> com.google.zxing.BarcodeFormat.AZTEC
                "dataMatrix" -> com.google.zxing.BarcodeFormat.DATA_MATRIX
                else -> null
            }
        }
        val view = com.journeyapps.barcodescanner.DecoratedBarcodeView(a)
        view.barcodeView.decoderFactory = com.journeyapps.barcodescanner.DefaultDecoderFactory(formats)
        view.setStatusText("")
        val dialog = Dialog(a, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        val root = FrameLayout(a)
        root.addView(view, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        val d = a.resources.displayMetrics.density
        val close = ImageButton(a).apply {
            setImageResource(android.R.drawable.ic_menu_close_clear_cancel)
            setBackgroundColor(Color.TRANSPARENT)
            setColorFilter(Color.WHITE)
            contentDescription = "Close"
            setOnClickListener { dialog.dismiss() }
        }
        root.addView(close, FrameLayout.LayoutParams((48 * d).toInt(), (48 * d).toInt(), Gravity.TOP or Gravity.START).apply {
            setMargins((12 * d).toInt(), (32 * d).toInt(), 0, 0)
        })
        dialog.setContentView(root)
        var code: String? = null
        dialog.setOnDismissListener {
            view.pause()
            reply(code)
        }
        view.decodeSingle(object : com.journeyapps.barcodescanner.BarcodeCallback {
            override fun barcodeResult(result: com.journeyapps.barcodescanner.BarcodeResult) {
                code = result.text
                root.performHapticFeedback(
                    if (Build.VERSION.SDK_INT >= 30) android.view.HapticFeedbackConstants.CONFIRM
                    else android.view.HapticFeedbackConstants.VIRTUAL_KEY,
                )
                dialog.dismiss()
            }

            override fun possibleResultPoints(points: MutableList<com.google.zxing.ResultPoint>) {}
        })
        dialog.show()
        view.resume()
    }
}

/**
 * `Audio`: one player for longer sound (MediaPlayer: files, assets and the
 * web), and the microphone's recorder (AAC in an .m4a).
 */
private object Player {
    private var player: MediaPlayer? = null
    private var ready = false
    private var recorder: MediaRecorder? = null
    private var recording: File? = null

    fun register() {
        TwilaBridge.register("audio", "play") { args, _ ->
            TwilaBridge.activity?.let { play(it, args.optString("source")) }
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("audio", "pause") { _, _ ->
            player?.takeIf { ready && it.isPlaying }?.pause()
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("audio", "resume") { _, _ ->
            player?.takeIf { ready && !it.isPlaying }?.start()
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("audio", "stop") { _, _ ->
            stop()
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("audio", "seek") { args, _ ->
            player?.takeIf { ready }?.seekTo((maxOf(0.0, args.optDouble("to", 0.0)) * 1000).toInt())
            TwilaBridge.Answer.Now(null)
        }
        TwilaBridge.register("audio", "position") { _, _ ->
            TwilaBridge.Answer.Now(player?.takeIf { ready }?.currentPosition?.div(1000.0) ?: 0.0)
        }
        TwilaBridge.register("audio", "duration") { _, _ ->
            TwilaBridge.Answer.Now(player?.takeIf { ready }?.duration?.takeIf { it > 0 }?.div(1000.0) ?: 0.0)
        }
        TwilaBridge.register("audio", "record") { _, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            DeviceServices.ask(a, "microphone") { ok -> reply(ok && record(a)) }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("audio", "stopRecording") { _, _ ->
            val r = recorder ?: return@register TwilaBridge.Answer.Now(null)
            val file = recording
            recorder = null
            recording = null
            val ok = try { r.stop(); true } catch (_: RuntimeException) { false }
            r.release()
            TwilaBridge.Answer.Now(if (ok) file?.path else null.also { file?.delete() })
        }
    }

    private fun stop() {
        player?.release()
        player = null
        ready = false
    }

    private fun play(a: Activity, source: String) {
        stop()
        val mp = MediaPlayer()
        mp.setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build(),
        )
        try {
            val scheme = Uri.parse(source).scheme?.lowercase()
            when {
                scheme == "http" || scheme == "https" -> mp.setDataSource(source)
                // A file the phone gave: a recording, a picked file.
                source.startsWith("/") -> mp.setDataSource(source)
                else -> mp.setDataSource(File(TwilaBridge.assetsDir ?: a.filesDir.path, source).path)
            }
        } catch (e: Exception) {
            Log.w("Twila", "can't play $source: ${e.message}")
            mp.release()
            return
        }
        mp.setOnPreparedListener {
            if (player === it) {
                ready = true
                it.start()
            }
        }
        mp.setOnErrorListener { p, what, _ ->
            Log.w("Twila", "can't play $source ($what)")
            if (player === p) stop()
            true
        }
        player = mp
        mp.prepareAsync()
    }

    private fun record(a: Activity): Boolean {
        if (recorder != null) return true
        val dir = File(a.filesDir, "recordings").apply { mkdirs() }
        val file = File(dir, UUID.randomUUID().toString() + ".m4a")
        @Suppress("DEPRECATION")
        val r = if (Build.VERSION.SDK_INT >= 31) MediaRecorder(a) else MediaRecorder()
        return try {
            r.setAudioSource(MediaRecorder.AudioSource.MIC)
            r.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            r.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            r.setAudioChannels(1)
            r.setAudioSamplingRate(44100)
            r.setAudioEncodingBitRate(96_000)
            r.setOutputFile(file.path)
            r.prepare()
            r.start()
            recorder = r
            recording = file
            true
        } catch (e: Exception) {
            Log.w("Twila", "couldn't record: ${e.message}")
            r.release()
            false
        }
    }
}
