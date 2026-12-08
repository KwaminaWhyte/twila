import AVFoundation
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// `Camera.recordVideo`, `Photos.pick`, `files.pick`, `Scanner.scan` and
/// `Audio` (core.twl, ADR-032). What the person picks or records is copied
/// into the app's folder and given as a full path, for `Image`, `Video`,
/// `files.read` and `http.upload`.
enum Media {
    static var delegate: NSObject?

    static func register() {
        TwilaBridge.register("camera", "recordVideo") { _, reply in
            guard UIImagePickerController.isSourceTypeAvailable(.camera), let from = TwilaBridge.controller else {
                return .now(nil)
            }
            // Filming records sound: the phone needs a reason for that too.
            if Bundle.main.object(forInfoDictionaryKey: "NSMicrophoneUsageDescription") == nil {
                NSLog("Twila: Camera.recordVideo needs `microphone = \"...\"` in [permissions] in twila.toml")
                return .now(nil)
            }
            let picker = UIImagePickerController()
            picker.sourceType = .camera
            picker.mediaTypes = [UTType.movie.identifier]
            picker.cameraCaptureMode = .video
            picker.videoQuality = .typeHigh
            let d = VideoDelegate { url in
                delegate = nil
                reply(url.flatMap { keep($0, in: "videos") })
            }
            delegate = d
            picker.delegate = d
            top(from).present(picker, animated: true)
            return .later
        }
        TwilaBridge.register("photos", "pick") { args, reply in
            guard let from = TwilaBridge.controller else { return .now([String]()) }
            // The system's picker runs outside the app and gives only what
            // the person picks: no permission needed.
            var config = PHPickerConfiguration()
            config.selectionLimit = max(1, args["limit"] as? Int ?? 1)
            // HEIC and HEVC come as JPEG and H.264, which every server and
            // `Image` take.
            config.preferredAssetRepresentationMode = .compatible
            config.filter = switch args["kind"] as? String {
            case "videos": .videos
            case "any": .any(of: [.images, .videos])
            default: .images
            }
            let picker = PHPickerViewController(configuration: config)
            let d = PhotoDelegate { paths in
                delegate = nil
                reply(paths)
            }
            delegate = d
            picker.delegate = d
            top(from).present(picker, animated: true)
            return .later
        }
        TwilaBridge.register("files", "pick") { args, reply in
            guard let from = TwilaBridge.controller else { return .now([String]()) }
            let kinds = args["types"] as? [String] ?? ["any"]
            var types: [UTType] = []
            for k in kinds {
                switch k {
                case "pdf": types.append(.pdf)
                case "image": types.append(.image)
                case "video": types.append(.movie)
                case "audio": types.append(.audio)
                case "text": types += [.plainText, .commaSeparatedText, .json]
                default: types.append(.item)
                }
            }
            let limit = max(1, args["limit"] as? Int ?? 1)
            let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
            picker.allowsMultipleSelection = limit > 1
            let d = DocumentDelegate { urls in
                delegate = nil
                reply(urls.prefix(limit).compactMap { keep($0, in: "picked") })
            }
            delegate = d
            picker.delegate = d
            top(from).present(picker, animated: true)
            return .later
        }
        TwilaBridge.register("scanner", "scan") { args, reply in
            let kinds = args["kinds"] as? [String] ?? ["qr"]
            Permissions.ask("camera") { ok in
                DispatchQueue.main.async {
                    guard ok, let from = TwilaBridge.controller else { return reply(nil) }
                    guard let scanner = ScannerController(kinds: kinds, done: { reply($0) }) else {
                        NSLog("Twila: this phone has no camera to scan with")
                        return reply(nil)
                    }
                    top(from).present(scanner, animated: true)
                }
            }
            return .later
        }
        Player.register()
    }

    static func top(_ c: UIViewController) -> UIViewController {
        var t = c
        while let p = t.presentedViewController { t = p }
        return t
    }

    /// A copy of `url` in the app's folder (`<folder>/<id>/<its name>`):
    /// its path. The name stays, so the app can show it.
    static func keep(_ url: URL, in folder: String) -> String? {
        guard let files = TwilaBridge.filesDir else { return nil }
        let dir = files.appendingPathComponent(folder).appendingPathComponent(UUID().uuidString)
        let to = dir.appendingPathComponent(url.lastPathComponent)
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: url, to: to)
            return to.path
        } catch {
            NSLog("Twila: couldn't keep %@: %@", url.lastPathComponent, error.localizedDescription)
            return nil
        }
    }
}

private final class VideoDelegate: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    let done: (URL?) -> Void
    init(_ done: @escaping (URL?) -> Void) { self.done = done }

    func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
        picker.dismiss(animated: true)
        done(info[.mediaURL] as? URL)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        done(nil)
    }
}

private final class PhotoDelegate: NSObject, PHPickerViewControllerDelegate {
    let done: ([String]) -> Void
    init(_ done: @escaping ([String]) -> Void) { self.done = done }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        var paths = [String?](repeating: nil, count: results.count)
        let group = DispatchGroup()
        for (i, r) in results.enumerated() {
            let p = r.itemProvider
            let type = p.hasItemConformingToTypeIdentifier(UTType.movie.identifier) ? UTType.movie : UTType.image
            group.enter()
            // The file is only there during the callback: copied at once.
            p.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, _ in
                let kept = url.flatMap { Media.keep($0, in: type == .movie ? "videos" : "photos") }
                DispatchQueue.main.async {
                    paths[i] = kept
                    group.leave()
                }
            }
        }
        group.notify(queue: .main) { self.done(paths.compactMap { $0 }) }
    }
}

private final class DocumentDelegate: NSObject, UIDocumentPickerDelegate {
    let done: ([URL]) -> Void
    init(_ done: @escaping ([URL]) -> Void) { self.done = done }

    func documentPicker(_: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { done(urls) }
    func documentPickerWasCancelled(_: UIDocumentPickerViewController) { done([]) }
}

/// The camera full screen until it reads a code (`Scanner.scan`): the
/// phone's own barcode reading (AVFoundation), on every iPhone.
private final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    private let session = AVCaptureSession()
    private let output = AVCaptureMetadataOutput()
    private var done: ((String?) -> Void)?
    private let kinds: [AVMetadataObject.ObjectType]

    init?(kinds: [String], done: @escaping (String?) -> Void) {
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera),
              session.canAddInput(input), session.canAddOutput(output) else { return nil }
        self.kinds = kinds.compactMap { k -> AVMetadataObject.ObjectType? in
            switch k {
            case "qr": .qr
            case "ean13": .ean13
            case "ean8": .ean8
            case "upcE": .upce
            case "code128": .code128
            case "code39": .code39
            case "pdf417": .pdf417
            case "aztec": .aztec
            case "dataMatrix": .dataMatrix
            default: nil
            }
        }
        self.done = done
        super.init(nibName: nil, bundle: nil)
        session.addInput(input)
        session.addOutput(output)
        modalPresentationStyle = .fullScreen
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = kinds.filter { output.availableMetadataObjectTypes.contains($0) }
        let preview = AVCaptureVideoPreviewLayer(session: session)
        preview.videoGravity = .resizeAspectFill
        preview.frame = view.bounds
        view.layer.addSublayer(preview)
        // Where to hold the code.
        let frame = UIView()
        frame.layer.borderColor = UIColor.white.cgColor
        frame.layer.borderWidth = 3
        frame.layer.cornerRadius = 16
        frame.isAccessibilityElement = false
        frame.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(frame)
        let close = UIButton(type: .close)
        close.overrideUserInterfaceStyle = .dark
        close.accessibilityLabel = "Close"
        close.addAction(UIAction { [weak self] _ in self?.finish(nil) }, for: .touchUpInside)
        close.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(close)
        NSLayoutConstraint.activate([
            frame.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            frame.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            frame.widthAnchor.constraint(equalTo: view.widthAnchor, multiplier: 0.7),
            frame.heightAnchor.constraint(equalTo: frame.widthAnchor),
            close.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 12),
            close.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 16),
            close.widthAnchor.constraint(equalToConstant: 44),
            close.heightAnchor.constraint(equalToConstant: 44),
        ])
        let session = self.session
        DispatchQueue.global(qos: .userInitiated).async { session.startRunning() }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        view.layer.sublayers?.compactMap { $0 as? AVCaptureVideoPreviewLayer }.forEach { $0.frame = view.bounds }
    }

    func metadataOutput(_: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from _: AVCaptureConnection) {
        guard let code = objects.compactMap({ ($0 as? AVMetadataMachineReadableCodeObject)?.stringValue }).first else { return }
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        finish(code)
    }

    private func finish(_ code: String?) {
        guard let done else { return }
        self.done = nil
        let session = self.session
        DispatchQueue.global(qos: .userInitiated).async { session.stopRunning() }
        dismiss(animated: true) { done(code) }
    }
}

/// `Audio`: one player for longer sound (AVPlayer: files, assets and the
/// web), and the microphone's recorder.
private enum Player {
    static let player = AVPlayer()
    static var recorder: AVAudioRecorder?

    static func register() {
        TwilaBridge.register("audio", "play") { args, _ in
            play(args["source"] as? String ?? "")
            return .now(nil)
        }
        TwilaBridge.register("audio", "pause") { _, _ in
            player.pause()
            return .now(nil)
        }
        TwilaBridge.register("audio", "resume") { _, _ in
            if player.currentItem != nil { player.play() }
            return .now(nil)
        }
        TwilaBridge.register("audio", "stop") { _, _ in
            player.pause()
            player.replaceCurrentItem(with: nil)
            return .now(nil)
        }
        TwilaBridge.register("audio", "seek") { args, _ in
            let to = max(0, args["to"] as? Double ?? 0)
            player.seek(to: CMTime(seconds: to, preferredTimescale: 600))
            return .now(nil)
        }
        TwilaBridge.register("audio", "position") { _, _ in
            let t = player.currentTime().seconds
            return .now(player.currentItem == nil || !t.isFinite ? 0 : t)
        }
        TwilaBridge.register("audio", "duration") { _, _ in
            let d = player.currentItem?.duration.seconds ?? 0
            return .now(d.isFinite ? d : 0)
        }
        TwilaBridge.register("audio", "record") { _, reply in
            Permissions.ask("microphone") { ok in
                DispatchQueue.main.async { reply(ok && record()) }
            }
            return .later
        }
        TwilaBridge.register("audio", "stopRecording") { _, _ in
            guard let r = recorder else { return .now(nil) }
            r.stop()
            recorder = nil
            try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
            return .now(r.url.path)
        }
    }

    /// A web address, a full path (a recording, a picked file) or an asset.
    static func url(_ source: String) -> URL? {
        if let u = URL(string: source), ["http", "https", "file"].contains(u.scheme?.lowercased() ?? "") { return u }
        if source.hasPrefix("/") { return URL(fileURLWithPath: source) }
        return TwilaBridge.assetsDir.map { URL(fileURLWithPath: $0).appendingPathComponent(source) }
    }

    static func play(_ source: String) {
        guard let url = url(source) else { return }
        // Plays with the silent switch on, as a voice note or a podcast does.
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio)
        try? AVAudioSession.sharedInstance().setActive(true)
        player.replaceCurrentItem(with: AVPlayerItem(url: url))
        player.play()
    }

    static func record() -> Bool {
        guard recorder == nil, let files = TwilaBridge.filesDir else { return recorder != nil }
        let dir = files.appendingPathComponent("recordings")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent(UUID().uuidString + ".m4a")
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatMPEG4AAC,
            AVSampleRateKey: 44100,
            AVNumberOfChannelsKey: 1,
            AVEncoderAudioQualityKey: AVAudioQuality.high.rawValue,
        ]
        do {
            try AVAudioSession.sharedInstance().setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker])
            try AVAudioSession.sharedInstance().setActive(true)
            let r = try AVAudioRecorder(url: url, settings: settings)
            guard r.record() else { return false }
            recorder = r
            return true
        } catch {
            NSLog("Twila: couldn't record: %@", error.localizedDescription)
            return false
        }
    }
}
