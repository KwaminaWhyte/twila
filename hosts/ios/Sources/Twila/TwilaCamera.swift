import AVFoundation
import UIKit

/// `CameraView()`: what the phone's camera sees, filling its box, and
/// `Camera.capture()`, the picture it shows (ADR-058). The camera runs
/// only while a view of it is on the screen.
final class TwilaCamera: UIView, AVCapturePhotoCaptureDelegate {
    private(set) nonisolated(unsafe) static weak var showing: TwilaCamera?
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
    private var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
    private let session = AVCaptureSession()
    private let output = AVCapturePhotoOutput()
    private let queue = DispatchQueue(label: "twila.camera")
    private var waiting: ((Any?) -> Void)?
    var front = false { didSet { if front != oldValue, window != nil { start() } } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        clipsToBounds = true
        preview.videoGravity = .resizeAspectFill
        preview.session = session
        isAccessibilityElement = true
        accessibilityLabel = "Camera"
        accessibilityTraits = .image
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    static func register() {
        TwilaBridge.register("camera", "available") { _, _ in .now(AVCaptureDevice.default(for: .video) != nil) }
        TwilaBridge.register("camera", "capture") { _, reply in
            guard let c = showing, c.session.isRunning, c.waiting == nil,
                  c.output.connection(with: .video)?.isActive == true else { return .now(nil) }
            c.waiting = reply
            c.output.capturePhoto(with: AVCapturePhotoSettings(), delegate: c)
            return .later
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            if TwilaCamera.showing === self { TwilaCamera.showing = nil }
            waiting?(nil)
            waiting = nil
            queue.async { [session] in session.stopRunning() }
            return
        }
        TwilaCamera.showing = self
        Permissions.ask("camera") { ok in
            DispatchQueue.main.async { [weak self] in if ok, self?.window != nil { self?.start() } }
        }
    }

    private func start() {
        let front = front
        queue.async { [session, output] in
            session.beginConfiguration()
            session.sessionPreset = .photo
            session.inputs.forEach(session.removeInput)
            if let d = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: front ? .front : .back)
                ?? AVCaptureDevice.default(for: .video),
                let input = try? AVCaptureDeviceInput(device: d), session.canAddInput(input) {
                session.addInput(input)
            }
            if session.outputs.isEmpty, session.canAddOutput(output) { session.addOutput(output) }
            session.commitConfiguration()
            if !session.inputs.isEmpty, !session.isRunning { session.startRunning() }
        }
    }

    /// How much of it runs under the status bar and home indicator.
    var covered = UIEdgeInsets.zero

    func photoOutput(_: AVCapturePhotoOutput, didFinishProcessingPhoto photo: AVCapturePhoto, error: Error?) {
        let data = error == nil ? photo.fileDataRepresentation() : nil
        DispatchQueue.main.async { [self] in
            let reply = waiting
            waiting = nil
            guard let reply else { return }
            guard let data, let image = UIImage(data: data), let cg = image.cgImage else { return reply(nil) }
            // Only what the view shows: the sensor sees more.
            // With `bleed:`, only the part that isn't under the phone's bars,
            // which is the box the app knows.
            let r = preview.metadataOutputRectConverted(fromLayerRect: bounds.inset(by: covered))
            let w = CGFloat(cg.width), h = CGFloat(cg.height)
            let seen = cg.cropping(to: CGRect(x: r.minX * w, y: r.minY * h, width: r.width * w, height: r.height * h)) ?? cg
            let shot = UIImage(cgImage: seen, scale: 1, orientation: front ? .leftMirrored : image.imageOrientation)
            DispatchQueue.global(qos: .userInitiated).async {
                let path = Pictures.photo(Pictures.upright(shot, most: 1600))
                DispatchQueue.main.async { reply(path) }
            }
        }
    }
}
