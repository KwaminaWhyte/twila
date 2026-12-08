import UIKit
// lottie-ios plays the `Lottie` view (ADR-031). `kente build` leaves it out
// of apps that never show one.
#if !KENTE_NO_LOTTIE
import Lottie
#endif

/// `Lottie(source, loops:, playing:)`: an animation from the app's assets
/// or the web, fitted inside the frame. lottie-ios turns it into Core
/// Animation, so it plays on the render server: nothing runs on the main
/// thread per frame. It plays once when it shows (or again and again with
/// `loops`); with Reduce Motion it shows its last frame, still.
final class KenteLottie: UIView {
    var source: String? { didSet { if source != oldValue { load() } } }
    var loops = false { didSet { if loops != oldValue { update() } } }
    var playing = true { didSet { if playing != oldValue { update() } } }

    #if !KENTE_NO_LOTTIE
    private let player = LottieAnimationView()
    #endif

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        #if !KENTE_NO_LOTTIE
        player.frame = bounds
        player.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        player.contentMode = .scaleAspectFit
        player.backgroundBehavior = .pauseAndRestore
        addSubview(player)
        #endif
    }

    required init?(coder: NSCoder) { fatalError() }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        update()
    }

    #if !KENTE_NO_LOTTIE
    private func load() {
        player.stop()
        player.animation = nil
        guard let s = source, !s.isEmpty else { return }
        if let u = URL(string: s), ["http", "https"].contains(u.scheme?.lowercased() ?? "") {
            _ = LottieAnimation.loadedFrom(url: u, closure: { [weak self] a in
                guard let self, self.source == s, let a else { return }
                self.show(a)
            })
        } else if let dir = KenteBridge.assetsDir,
                  let a = LottieAnimation.filepath((dir as NSString).appendingPathComponent(s)) {
            show(a)
        }
    }

    private func show(_ a: LottieAnimation) {
        player.animation = a
        player.currentProgress = 0
        update()
    }

    /// Play, hold or loop as the arguments say.
    private func update() {
        guard player.animation != nil else { return }
        player.loopMode = loops ? .loop : .playOnce
        if UIAccessibility.isReduceMotionEnabled {
            player.stop()
            player.currentProgress = 1
        } else if !playing || window == nil {
            player.pause()
        } else if !player.isAnimationPlaying {
            // Played once already: shown again, it starts over.
            if !loops && player.currentProgress >= 1 { player.currentProgress = 0 }
            player.play()
        }
    }
    #else
    private func load() {}
    private func update() {}
    #endif
}
