import CoreMotion
import KenteFFI
import QuartzCore
import UIKit

/// A game's canvas (docs/02 §13): a Metal layer the runtime draws into
/// with wgpu. It asks for a frame on every display refresh while it's on
/// screen, and passes touches and the phone's tilt to the game.
final class KenteCanvasView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    let game: UInt32
    /// Runs a native call and applies its ops (the renderer's `send`).
    var send: ((() -> KenteNative.Ops?) -> Void) = { _ in }
    private var attached = false
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var touchIds: [ObjectIdentifier: UInt64] = [:]
    private var nextTouch: UInt64 = 1

    init(game: UInt32) {
        self.game = game
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = .black
        (layer as? CAMetalLayer)?.isOpaque = true
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    private var pixels: (Float, Float, Float) {
        let s = window?.screen.scale ?? UIScreen.main.scale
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
        send { KenteNative.canvasFrame(game, dt) }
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
