import AVFoundation
import TwilaFFI
import LinkPresentation
import LocalAuthentication
import Security
import SwiftUI
import UIKit
import UserNotifications

/// Native code (ADR-017): an app's `extern module` functions and `extern
/// component` views, and the built-in modules only a phone can do. Values
/// cross as JSON: arguments arrive as a dictionary keyed by parameter name,
/// replies are anything `JSONSerialization` writes (nil for `none`).
///
/// `twila build` generates typed protocols for an app's own declarations
/// and registers the app's implementations (`WalletNative`, `StarsNative`)
/// here; the built-in modules register themselves.
public enum TwilaBridge {
    /// What a function did with a call.
    public enum Answer {
        /// The reply now.
        case now(Any?)
        /// It will call the reply it was given, once, later.
        case later
    }

    public typealias Function = (_ args: [String: Any], _ reply: @escaping (Any?) -> Void) -> Answer
    /// Makes a native view; `props` has its arguments and sends its events.
    public typealias Component = (_ props: TwilaProps) -> UIView

    private static var functions: [String: Function] = [:]
    private static var components: [String: Component] = [:]
    /// Applies a runtime call's ops (the view controller's).
    /// Before the view controller is up, calls go straight to the runtime.
    static var send: ((@escaping () -> TwilaNative.Ops?) -> Void) = { call in _ = call() }
    /// Presents the share sheet and the camera.
    static weak var controller: UIViewController?
    static var filesDir: URL?

    /// A file the phone gave the app, by the path it had then. iOS moves
    /// an app's folder when it's updated or restored, so a path the app
    /// stored is looked for in today's folder when it isn't there.
    static func file(_ path: String) -> URL {
        let was = URL(fileURLWithPath: path)
        guard !FileManager.default.fileExists(atPath: path), let files = filesDir else { return was }
        for folder in ["/Library/Application Support/", "/Documents/", "/Library/Caches/"] {
            let today = files.path + "/"
            guard let old = path.range(of: folder), let new = today.range(of: folder) else { continue }
            let now = URL(fileURLWithPath: String(today[..<new.upperBound]) + String(path[old.upperBound...]))
            if FileManager.default.fileExists(atPath: now.path) { return now }
        }
        return was
    }
    static var assetsDir: String?

    public static func register(_ module: String, _ name: String, _ f: @escaping Function) {
        functions["\(module).\(name)"] = f
    }

    public static func register(component name: String, _ make: @escaping Component) {
        components[name] = make
    }

    /// A SwiftUI view as a native view: it's rebuilt from `props` as they
    /// change (`TwilaProps` is observable).
    public static func register<V: View>(component name: String, swiftUI make: @escaping (TwilaProps) -> V) {
        register(component: name) { props in HostedView(root: make(props)) }
    }

    static func setUp() {
        BuiltIns.register()
        twila_set_native(nativeCall)
    }

    /// Makes `+Name`'s view, or nil when the app has no such component.
    static func make(_ kind: String, node: Int) -> (UIView, TwilaProps)? {
        guard let make = components[String(kind.dropFirst())] else { return nil }
        let props = TwilaProps(node: node)
        return (make(props), props)
    }

    fileprivate static func call(_ id: UInt64, _ module: String, _ name: String, _ args: String) -> String? {
        guard let f = functions["\(module).\(name)"] else { return nil }
        let parsed = (try? JSONSerialization.jsonObject(with: Data(args.utf8))) as? [String: Any] ?? [:]
        var answered = false
        let reply: (Any?) -> Void = { value in
            // The runtime is inside this call now: the answer goes in after it.
            DispatchQueue.main.async {
                guard !answered else { return }
                answered = true
                let json = TwilaBridge.json(value)
                send { TwilaNative.nativeReply(id, json) }
            }
        }
        switch f(parsed, reply) {
        case .now(let v):
            answered = true
            return "=" + json(v)
        case .later:
            return "~"
        }
    }

    static func json(_ v: Any?) -> String {
        guard let v, !(v is NSNull) else { return "null" }
        guard let d = try? JSONSerialization.data(withJSONObject: v, options: [.fragmentsAllowed]) else { return "null" }
        return String(decoding: d, as: UTF8.self)
    }
}

private let nativeCall: TwilaNativeFn = { id, module, name, args in
    guard let module, let name, let args else { return nil }
    guard let out = TwilaBridge.call(id, String(cString: module), String(cString: name), String(cString: args)) else {
        return nil
    }
    return strdup(out)
}

/// A native view's arguments, kept up to date, and its events. SwiftUI
/// views observe it.
public final class TwilaProps: ObservableObject {
    let node: Int
    @Published public private(set) var values: [String: Any] = [:]

    init(node: Int) { self.node = node }

    func set(_ name: String, _ value: Any?) {
        values[name] = value
    }

    public func string(_ name: String) -> String { values[name] as? String ?? "" }
    public func double(_ name: String) -> Double { values[name] as? Double ?? 0 }
    public func int(_ name: String) -> Int { Int(values[name] as? Double ?? 0) }
    public func bool(_ name: String) -> Bool { values[name] as? Bool ?? false }
    /// A record, list or enum case, as parsed JSON.
    public func json(_ name: String) -> Any? {
        guard let s = values[name] as? String else { return values[name] }
        return try? JSONSerialization.jsonObject(with: Data(s.utf8), options: [.fragmentsAllowed])
    }

    /// Run the view's `fn(...)` parameter `event` with `args`.
    public func send(_ event: String, _ args: [Any?] = []) {
        let json = TwilaBridge.json(args.map { $0 ?? NSNull() })
        let node = self.node
        DispatchQueue.main.async {
            TwilaBridge.send { TwilaNative.nativeEvent(node, event, json) }
        }
    }
}

/// A SwiftUI view inside the UIKit tree; keeps its hosting controller.
private final class HostedView<V: View>: UIView {
    private let host: UIHostingController<V>

    init(root: V) {
        host = UIHostingController(rootView: root)
        super.init(frame: .zero)
        host.view.backgroundColor = .clear
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(host.view)
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        // Its controller joins the one whose view holds it (a tab's page,
        // or the screen's), for safe areas and presentation. UIKit throws
        // if it joins any other.
        if window != nil, host.parent == nil, let parent = owner() {
            parent.addChild(host)
            host.didMove(toParent: parent)
        } else if window == nil, host.parent != nil {
            host.willMove(toParent: nil)
            host.removeFromParent()
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        host.view.frame = bounds
    }

    /// The nearest view controller up the responder chain.
    private func owner() -> UIViewController? {
        var r = superview?.next
        while let x = r {
            if let c = x as? UIViewController { return c }
            r = x.next
        }
        return TwilaBridge.controller
    }
}

// ------------------------------------------------------------ built-ins

/// `sound`, `haptics`, `share`, `camera`, `notifications` and
/// `biometrics` (core.twl), and the Keychain for `secure stored state`.
private enum BuiltIns {
    static var players: [AVAudioPlayer] = []
    static var camera: CameraDelegate?

    static func register() {
        DeviceServices.register()
        ESims.register()
        TwilaWidgets.register()
        Purchases.register()
        Pickers.register()
        Pictures.register()
        TwilaCamera.register()
        AuthServices.register()
        TwilaPay.register()
        TwilaBluetooth.register()
        Keychain.forgetAfterReinstall()
        TwilaBridge.register("sound", "play") { args, _ in
            play(args["file"] as? String ?? "", volume: args["volume"] as? Double ?? 1)
            return .now(nil)
        }
        TwilaBridge.register("haptics", "impact") { args, _ in
            let style: UIImpactFeedbackGenerator.FeedbackStyle =
                switch args["style"] as? String { case "light": .light; case "heavy": .heavy; default: .medium }
            UIImpactFeedbackGenerator(style: style).impactOccurred()
            return .now(nil)
        }
        TwilaBridge.register("haptics", "notify") { args, _ in
            let kind: UINotificationFeedbackGenerator.FeedbackType =
                switch args["kind"] as? String { case "warning": .warning; case "error": .error; default: .success }
            UINotificationFeedbackGenerator().notificationOccurred(kind)
            return .now(nil)
        }
        TwilaBridge.register("haptics", "selection") { _, _ in
            UISelectionFeedbackGenerator().selectionChanged()
            return .now(nil)
        }
        TwilaBridge.register("share", "text") { args, reply in
            var items: [Any] = [args["text"] as? String ?? ""]
            if let u = args["url"] as? String, let url = URL(string: u) { items.append(url) }
            guard let from = TwilaBridge.controller else { return .now(false) }
            let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
            sheet.popoverPresentationController?.sourceView = from.view
            sheet.completionWithItemsHandler = { _, completed, _, _ in reply(completed) }
            top(from).present(sheet, animated: true)
            return .later
        }
        // A file the app has (a photo, a PDF), with words (ADR-044).
        TwilaBridge.register("share", "file") { args, reply in
            let url = URL(fileURLWithPath: args["path"] as? String ?? "")
            guard FileManager.default.fileExists(atPath: url.path) else { return .now(false) }
            let text = args["text"] as? String ?? ""
            var items: [Any] = [url]
            if !text.isEmpty { items.append(text) }
            return shareSheet(items, reply)
        }
        // `Share.image { ... }` (ADR-044): the runtime has laid the view out
        // off the screen as node `node`; it's drawn here into a picture at
        // the screen's scale, once this batch of ops is in.
        TwilaBridge.register("share", "view") { args, reply in
            let node = args["node"] as? Int ?? 0
            let text = args["text"] as? String ?? ""
            DispatchQueue.main.async {
                // A moment for pictures inside to finish loading.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                    let renderer = (TwilaBridge.controller as? TwilaViewController)?.renderer
                    guard let view = renderer?.view(of: node), view.bounds.width > 0, view.bounds.height > 0 else {
                        return reply(false)
                    }
                    view.layoutIfNeeded()
                    let image = UIGraphicsImageRenderer(bounds: view.bounds).image { ctx in
                        view.layer.render(in: ctx.cgContext)
                    }
                    var items: [Any] = [SharedPicture(image, title: text)]
                    if !text.isEmpty { items.append(text) }
                    if case .now(let v) = shareSheet(items, reply) { reply(v) }
                }
            }
            return .later
        }
        TwilaBridge.register("camera", "takePhoto") { _, reply in
            guard UIImagePickerController.isSourceTypeAvailable(.camera), let from = TwilaBridge.controller else {
                return .now(nil)
            }
            let picker = UIImagePickerController()
            picker.sourceType = .camera
            let d = CameraDelegate { image in
                camera = nil
                reply(image.flatMap(save))
            }
            camera = d
            picker.delegate = d
            top(from).present(picker, animated: true)
            return .later
        }
        TwilaBridge.register("notifications", "ask") { _, reply in
            UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { ok, _ in
                reply(ok)
            }
            return .later
        }
        TwilaBridge.register("notifications", "schedule") { args, _ in
            let id = UUID().uuidString
            let content = UNMutableNotificationContent()
            content.title = args["title"] as? String ?? ""
            content.body = args["body"] as? String ?? ""
            content.sound = .default
            let after = max(1, args["after"] as? Double ?? 1)
            // `every:`: a calendar trigger on the first time's minute (and
            // hour, and weekday), so a daily one keeps its clock time
            // across daylight saving.
            let parts: Set<Calendar.Component>? = switch args["every"] as? String {
            case "hour": [.minute, .second]
            case "day": [.hour, .minute, .second]
            case "week": [.weekday, .hour, .minute, .second]
            default: nil
            }
            let trigger: UNNotificationTrigger = if let parts {
                UNCalendarNotificationTrigger(
                    dateMatching: Calendar.current.dateComponents(parts, from: Date().addingTimeInterval(after)),
                    repeats: true)
            } else {
                UNTimeIntervalNotificationTrigger(timeInterval: after, repeats: false)
            }
            UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: content, trigger: trigger))
            return .now(id)
        }
        TwilaBridge.register("notifications", "cancel") { args, _ in
            let id = args["id"] as? String ?? ""
            UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: [id])
            return .now(nil)
        }
        TwilaBridge.register("notifications", "cancelAll") { _, _ in
            UNUserNotificationCenter.current().removeAllPendingNotificationRequests()
            return .now(nil)
        }
        // `secure stored state`: one Keychain item per value, readable only on
        // this phone once it has been unlocked after a restart. The runtime
        // asks for and saves values as it needs them, so both answer now.
        TwilaBridge.register("secure", "get") { args, _ in
            .now(Keychain.get(args["key"] as? String ?? ""))
        }
        TwilaBridge.register("secure", "set") { args, _ in
            let key = args["key"] as? String ?? ""
            let status = if let value = args["value"] as? String {
                Keychain.set(key, value)
            } else {
                Keychain.remove(key)
            }
            return .now(status == errSecSuccess ? true as Any : "Keychain error \(status)")
        }
        TwilaBridge.register("biometrics", "kind") { _, _ in
            let ctx = LAContext()
            guard ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) else { return .now(nil) }
            switch ctx.biometryType {
            case .faceID: return .now("face")
            case .touchID: return .now("fingerprint")
            default: return .now(nil)
            }
        }
        TwilaBridge.register("biometrics", "check") { args, reply in
            let ctx = LAContext()
            // No "Enter Password" button: the app has its own PIN.
            ctx.localizedFallbackTitle = ""
            guard ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) else { return .now(false) }
            let reason = args["reason"] as? String ?? ""
            ctx.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason.isEmpty ? " " : reason) { ok, _ in
                reply(ok)
            }
            return .later
        }
    }

    static func play(_ file: String, volume: Double) {
        guard let dir = TwilaBridge.assetsDir else { return }
        let url = URL(fileURLWithPath: dir).appendingPathComponent(file)
        guard let p = try? AVAudioPlayer(contentsOf: url) else { return }
        // Mixes with other audio and follows the silent switch.
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
        players.removeAll { !$0.isPlaying }
        p.volume = Float(volume)
        p.play()
        players.append(p)
    }

    /// The share sheet with `items`: the reply says whether the person
    /// shared them.
    static func shareSheet(_ items: [Any], _ reply: @escaping (Any?) -> Void) -> TwilaBridge.Answer {
        guard let from = TwilaBridge.controller else { return .now(false) }
        let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = from.view
        sheet.completionWithItemsHandler = { _, completed, _, _ in reply(completed) }
        top(from).present(sheet, animated: true)
        return .later
    }

    static func top(_ c: UIViewController) -> UIViewController {
        var t = c
        while let p = t.presentedViewController { t = p }
        return t
    }

    /// The photo as a JPEG in the app's files: its path.
    static func save(_ image: UIImage) -> String? {
        guard let dir = TwilaBridge.filesDir?.appendingPathComponent("photos"),
              let data = image.jpegData(compressionQuality: 0.85) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent(UUID().uuidString + ".jpg")
        return (try? data.write(to: url)) == nil ? nil : url.path
    }
}

/// Generic password items under this app's own Keychain, one per key.
private enum Keychain {
    static let service = "dev.twila.secure"

    static func query(_ key: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service,
         kSecAttrAccount as String: key]
    }

    static func get(_ key: String) -> String? {
        var q = query(key)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    static func set(_ key: String, _ value: String) -> OSStatus {
        let data = Data(value.utf8)
        let found = SecItemUpdate(query(key) as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        guard found == errSecItemNotFound else { return found }
        var q = query(key)
        q[kSecValueData as String] = data
        // Not in backups to other phones; readable after the first unlock,
        // so a launch in the background still finds it.
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        return SecItemAdd(q as CFDictionary, nil)
    }

    /// The Keychain outlives the app: deleting it keeps its items. Stored
    /// state goes with the app, so secure state goes too: the first launch
    /// after an install starts with none.
    static func forgetAfterReinstall() {
        let mark = "dev.twila.secure.installed"
        guard !UserDefaults.standard.bool(forKey: mark) else { return }
        SecItemDelete([kSecClass as String: kSecClassGenericPassword,
                       kSecAttrService as String: service] as CFDictionary)
        UserDefaults.standard.set(true, forKey: mark)
    }

    static func remove(_ key: String) -> OSStatus {
        let status = SecItemDelete(query(key) as CFDictionary)
        return status == errSecItemNotFound ? errSecSuccess : status
    }
}

private final class CameraDelegate: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    let done: (UIImage?) -> Void
    init(_ done: @escaping (UIImage?) -> Void) { self.done = done }

    func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
        picker.dismiss(animated: true)
        done(info[.originalImage] as? UIImage)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        done(nil)
    }
}

/// A picture for the share sheet whose header shows the picture itself,
/// titled with the words shared with it: without this, iOS heads the sheet
/// with a plain text icon when words come along.
final class SharedPicture: NSObject, UIActivityItemSource {
    let image: UIImage
    let title: String

    init(_ image: UIImage, title: String) {
        self.image = image
        self.title = title
    }

    func activityViewControllerPlaceholderItem(_: UIActivityViewController) -> Any { image }

    func activityViewController(_: UIActivityViewController, itemForActivityType _: UIActivity.ActivityType?) -> Any? {
        image
    }

    func activityViewControllerLinkMetadata(_: UIActivityViewController) -> LPLinkMetadata? {
        let m = LPLinkMetadata()
        m.title = title.isEmpty ? "Picture" : title
        let provider = NSItemProvider(object: image)
        m.imageProvider = provider
        m.iconProvider = provider
        return m
    }
}
