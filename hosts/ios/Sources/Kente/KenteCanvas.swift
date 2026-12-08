import CoreMotion
import KenteFFI
import QuartzCore
import UIKit

/// A game's canvas (docs/02 §13): a Metal layer the runtime draws into
/// with wgpu. It asks for a frame on every display refresh while it's on
/// screen, and passes touches and the phone's tilt to the game.
final class KenteCanvasView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
    /// Log frame rate, frame work and memory while a game runs: the dev
    /// host turns it on, and `KENTE_BENCH=game` in a release build.
    static var stats = ProcessInfo.processInfo.environment["KENTE_BENCH"] == "game"

    let game: UInt32
    /// Runs a native call and applies its ops (the renderer's `send`).
    var send: ((@escaping () -> KenteNative.Ops?) -> Void) = { _ in }
    private var attached = false
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var touchIds: [ObjectIdentifier: UInt64] = [:]
    private var nextTouch: UInt64 = 1
    // Stats: frames, late ones (over 1.5 refreshes), and time spent in Kente.
    private var frames = 0
    private var late = 0
    private var work: Double = 0
    private var workMax: Double = 0
    private var since: CFTimeInterval = 0

    init(game: UInt32) {
        self.game = game
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = .black
        (layer as? CAMetalLayer)?.isOpaque = true
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    private var pixels: (Float, Float, Float) {
        // At most 2 pixels a point: a game's art is drawn for game units, and
        // 3x drawables would take more than twice the memory for no
        // sharper picture.
        let s = min(2, window?.screen.scale ?? UIScreen.main.scale)
        return (Float(bounds.width * s), Float(bounds.height * s), Float(s))
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { start() } else { stop() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 0, bounds.height > 0 else { return }
        let (w, h, s) = pixels
        contentScaleFactor = CGFloat(s)
        (layer as? CAMetalLayer)?.drawableSize = CGSize(width: CGFloat(w), height: CGFloat(h))
        if attached {
            kente_canvas_resize(game, w, h, s)
        } else if window != nil {
            start()
        }
    }

    private func start() {
        guard window != nil, bounds.width > 0, bounds.height > 0 else { return }
        if !attached {
            let (w, h, s) = pixels
            (layer as? CAMetalLayer)?.drawableSize = CGSize(width: CGFloat(w), height: CGFloat(h))
            attached = kente_canvas_attach(game, Unmanaged.passUnretained(layer).toOpaque(), w, h, s)
        }
        guard attached, link == nil else { return }
        let l = CADisplayLink(target: self, selector: #selector(tick))
        // Up to the screen's rate (120 Hz on ProMotion): ticks stay fixed,
        // frames in between are interpolated.
        l.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        l.add(to: .main, forMode: .common)
        link = l
        last = CACurrentMediaTime()
        Tilt.shared.start()
    }

    private func stop() {
        report()
        link?.invalidate()
        link = nil
        if attached {
            kente_canvas_detach(game)
            attached = false
        }
        Tilt.shared.stop()
    }

    deinit {
        link?.invalidate()
        if attached { kente_canvas_detach(game) }
    }

    @objc private func tick(_ l: CADisplayLink) {
        let now = l.timestamp
        let dt = max(0, min(0.25, now - last))
        last = now
        if let g = Tilt.shared.gravity { kente_set_tilt(g.x, g.y) }
        let game = self.game
        let t0 = CACurrentMediaTime()
        send { KenteNative.canvasFrame(game, dt) }
        guard Self.stats else { return }
        let w = CACurrentMediaTime() - t0
        frames += 1
        work += w
        workMax = max(workMax, w)
        if frames > 1 && dt > (l.targetTimestamp - l.timestamp) * 1.5 + 0.0005 { late += 1 }
        if since == 0 { since = now }
        if now - since >= 10 { report() }
    }

    private func report() {
        guard Self.stats, frames > 1 else { return }
        let secs = max(0.001, last - since)
        kente_note(String(format: "game %u: %.1f fps over %.1f s, %d late of %d frames, work %.2f ms avg %.2f ms max, %.1f MB",
                          game, Double(frames) / secs, secs, late, frames, work / Double(frames) * 1000, workMax * 1000, KenteCanvasView.footprintMB()))
        (frames, late, work, workMax, since) = (0, 0, 0, 0, 0)
    }

    static func footprintMB() -> Double {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let r = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return r == KERN_SUCCESS ? Double(info.phys_footprint) / 1_048_576 : -1
    }

    // ------------------------------------------------------------- touches

    private func touch(_ touches: Set<UITouch>, _ phase: Int32) {
        for t in touches {
            let key = ObjectIdentifier(t)
            let id: UInt64
            if let known = touchIds[key] {
                id = known
            } else {
                id = nextTouch
                nextTouch += 1
                touchIds[key] = id
            }
            let p = t.location(in: self)
            kente_canvas_touch(game, phase, id, Float(p.x), Float(p.y))
            if phase == 2 { touchIds[key] = nil }
        }
    }

    override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent?) { touch(t, 0) }
    override func touchesMoved(_ t: Set<UITouch>, with e: UIEvent?) { touch(t, 1) }
    override func touchesEnded(_ t: Set<UITouch>, with e: UIEvent?) { touch(t, 2) }
    override func touchesCancelled(_ t: Set<UITouch>, with e: UIEvent?) { touch(t, 2) }
}

/// Gravity from Core Motion while a game shows: x leans right, y leans
/// towards the person. Motion needs no permission.
final class Tilt {
    static let shared = Tilt()
    private let motion = CMMotionManager()
    private var users = 0

    var gravity: (x: Double, y: Double)? {
        guard let g = motion.deviceMotion?.gravity else { return nil }
        return (g.x, -g.y)
    }

    func start() {
        users += 1
        guard users == 1, motion.isDeviceMotionAvailable else { return }
        motion.deviceMotionUpdateInterval = 1.0 / 60.0
        motion.startDeviceMotionUpdates()
    }

    func stop() {
        users = max(0, users - 1)
        if users == 0 { motion.stopDeviceMotionUpdates() }
    }
}
