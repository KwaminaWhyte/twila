package dev.twila

import java.nio.ByteBuffer

/**
 * The Rust runtime (`hosts/android/jni`). Each call runs one event or frame
 * and returns the mount ops to apply, or null when nothing changed. The
 * buffer is only valid until the next call: `ViewRenderer.apply` copies it
 * (`ViewRenderer.owned`) before reading, since applying ops can make a call.
 */
object TwilaNative {
    init {
        // A release build's library holds the app; the dev host's compiles it.
        try {
            System.loadLibrary("twila_app")
        } catch (e: UnsatisfiedLinkError) {
            System.loadLibrary("twila_android")
        }
    }

    /** Build `source` (dev mode) and launch it on a [width] x [height] dp screen. */
    external fun start(source: String, mocks: String, width: Float, height: Float): ByteBuffer?
    /** The app's files folder, for stored state; before [start]. */
    external fun setFilesDir(path: String)
    external fun setUtcOffset(seconds: Long)
    external fun setDeviceModel(model: String)
    /** Over-the-air updates (ADR-035): after [setFilesDir], before start, pick
     *  the program. The update's assets folder, or null. */
    external fun updatesLaunch(): String?
    /** `<url>/<channel>/manifest.json`, or null when the app takes no updates. */
    external fun updatesUrl(): String?
    /** Given the manifest: the bundle's address to download, or null. Any thread. */
    external fun updatesWants(manifest: String): String?
    /** Check the downloaded bundle and keep it for the next launch. Any thread. */
    external fun updatesStage(manifest: String, bundle: ByteArray): Boolean
    /** Crash reports since the last call (also kept in files/twila/crashes.log). */
    external fun crashReports(): String?
    /** Before `start`: the mode to start in. After: switch, and get the whole tree again. */
    external fun setDark(dark: Boolean): ByteBuffer?
    /** The phone's language ("fr-FR"). Before `start`: the one to start in.
     *  After: the app shows itself in it, and sends its whole tree again. */
    external fun setLocale(code: String): ByteBuffer?
    /** The theme's colors for the current mode, "name #hex" per line. */
    external fun palette(): String
    /** The whole tree again, for a host that dropped its views. */
    external fun remount(): ByteBuffer?
    external fun remeasure(): ByteBuffer?
    /** How far request [id] has got, 0 to 1 (any thread; [TwilaHttp]). */
    external fun httpProgress(id: Long, fraction: Double)
    /** Request [id] isn't wanted any more: stop it (any thread; [TwilaHttp]). */
    external fun httpCancelled(id: Long): Boolean
    /** "from to" per line: requests to `from` go to `to` (dev builds). */
    external fun setRewrites(lines: String)
    /** Launch the program built into a release library. */
    external fun startEmbedded(width: Float, height: Float): ByteBuffer?
    /** New code, same state. */
    external fun reload(source: String): ByteBuffer?
    external fun tap(node: Int): ByteBuffer?

    /** A gesture on a component: kind 1 double tap, 2 long press, 3 swipe (dx, dy),
     *  4 drag and 5 drag end (location, translation, velocity), 6 pinch (scale, velocity). */
    external fun gesture(node: Int, kind: Int, a: Float, b: Float, c: Float, d: Float, e: Float, f: Float): ByteBuffer?
    external fun changeText(node: Int, text: String): ByteBuffer?
    external fun changeBool(node: Int, on: Boolean): ByteBuffer?
    external fun changeNumber(node: Int, value: Double): ByteBuffer?
    /**
     * Row [index] of the list node [list], into the cell [recycled] (or new
     * nodes when -1). The buffer starts with the cell's id (4 bytes LE).
     */
    external fun bindRow(list: Int, index: Int, recycled: Int): ByteBuffer?
    /** Null when there's no screen to go back to. */
    external fun back(): ByteBuffer?
    /** A link opened the app: its `on open(link)`. Waits if the app hasn't started. */
    external fun open(url: String): ByteBuffer?
    /** "resume" or "background": the app's `on resume` / `on background`. */
    external fun lifecycle(event: String): ByteBuffer?
    /** Something the phone tells the app by itself, with its JSON: `location`
     *  (ADR-032); `pushToken`, `push` or `backgroundRefresh` (ADR-034);
     *  `region` (ADR-037); `purchase` (ADR-036). Waits if the app hasn't
     *  started. */
    external fun deviceEvent(name: String, args: String): ByteBuffer?
    /** Woken in the background: start the built-in program with no screen
     *  if nothing runs, then send the event the phone woke the app for
     *  ([deviceEvent]). False with no program. */
    external fun startBackground(): Boolean
    /** Time passed, in seconds; null when nothing is waiting. */
    external fun tick(seconds: Double): ByteBuffer?
    external fun resize(width: Float, height: Float): ByteBuffer?
    external fun busy(): Boolean

    /** What the runtime was built from; `twila dev` checks it matches. */
    external fun build(): String

    /** Seconds until a tick is needed: -1 when nothing waits, 0 for every frame. */
    external fun wakeIn(): Double
    /** Runtime log lines since the last call. */
    external fun logs(): String?
    /** A build error or crash to show. */
    external fun error(): String?

    /** One `twila drive` command, `["tap", "Add"]` (dev builds); then [driveReply]. */
    external fun drive(command: String): ByteBuffer?
    /** `ok\n<text>`, `err\n<text>`, `type\n<node>\n<text>`, `toggle\n<node>` or `relaunch`. */
    external fun driveReply(): String
    /** After a `relaunch` reply, once the views are cleared: the app starts over. */
    external fun relaunch(): ByteBuffer?
    /** Where the app's `assets` folder is (a game's images and sounds); before [start]. */
    external fun setAssetsDir(path: String)
    /** Draw game [game] into [surface]: [width] x [height] pixels, [scale] pixels a dp. */
    external fun canvasAttach(game: Int, surface: android.view.Surface, width: Float, height: Float, scale: Float): Boolean
    external fun canvasResize(game: Int, width: Float, height: Float, scale: Float)
    /** Every display frame: run the game on and draw it. Ops when the rest of the app changed. */
    external fun canvasFrame(game: Int, seconds: Double): ByteBuffer?
    /** A finger in the canvas, in dp: phase 0 down, 1 moved, 2 up. */
    external fun canvasTouch(game: Int, phase: Int, id: Long, x: Float, y: Float)
    external fun canvasDetach(game: Int)
    /** A while after the last canvas went: the GPU device goes if no canvas came back. */
    external fun canvasIdle()
    /** Where the phone leans: gravity's x and y, -1 to 1. */
    external fun setTilt(x: Double, y: Double)
    /** A list pulled down: its `refresh` runs; `refreshing` false comes when it's done. */
    external fun refresh(list: Int): ByteBuffer?
    /** A list's last rows came near the screen: its `more` runs; `loadingMore` false comes when it's done. */
    external fun more(list: Int): ByteBuffer?
    /** What swiping row [index] shows: "label\tstyle" per line. */
    external fun rowActions(list: Int, index: Int): String
    external fun rowAction(list: Int, index: Int, k: Int): ByteBuffer?
    /** Native code answers call [id] with [json] (ADR-017); after the call returned. */
    external fun nativeReply(id: Long, json: String): ByteBuffer?
    /** A native view's event: its `fn(...)` parameter [event], [args] a JSON list. */
    external fun nativeEvent(node: Int, event: String, args: String): ByteBuffer?

    /** What socket or event stream [id] said: [kind] 0 opened, 1 a message, 2 closed. */
    external fun streamEvent(id: Long, kind: Int, event: String?, text: String, eventId: String?): ByteBuffer?
    /** The phone's connection came or went; before start too. */
    external fun setOnline(online: Boolean): ByteBuffer?

    /** A person chose tab [index] of the `Tabs` node [tabs]: the driver sees only that tab. */
    external fun tabShown(tabs: Int, index: Int): ByteBuffer?

    /** The tab already showing, tapped again. */
    external fun tabAgain(tabs: Int): ByteBuffer?
}
