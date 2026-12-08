import AVFoundation
import MessageUI
import StoreKit
import UIKit
import UserNotifications
// Apple turns an app away for code that reads photos, contacts or the
// location without a reason in Info.plist: `kente build` leaves these out
// unless kente.toml's `[permissions]` names them (ADR-022).
#if !KENTE_NO_PHOTOS
import Photos
#endif
#if !KENTE_NO_CONTACTS
import Contacts
#endif
#if !KENTE_NO_LOCATION
import CoreLocation
#endif

/// `permissions`, `clipboard`, `link`, `phone` and `store` (core.kn,
/// ADR-022): what the app asks the phone to allow, and what it hands to
/// other apps.
enum DeviceServices {
    static func register() {
        KenteBridge.register("permissions", "status") { args, reply in
            Permissions.status(args["kind"] as? String ?? "") { reply($0.rawValue) }
            return .later
        }
        KenteBridge.register("permissions", "ask") { args, reply in
            Permissions.ask(args["kind"] as? String ?? "") { reply($0) }
            return .later
        }
        KenteBridge.register("permissions", "openSettings") { _, _ in
            open(UIApplication.openSettingsURLString)
            return .now(nil)
        }
        KenteBridge.register("clipboard", "copy") { args, _ in
            UIPasteboard.general.string = args["text"] as? String ?? ""
            return .now(nil)
        }
        KenteBridge.register("clipboard", "text") { _, _ in
            // Reading shows the phone's "pasted from" notice; ask only if
            // there's text.
            guard UIPasteboard.general.hasStrings else { return .now(nil) }
            return .now(UIPasteboard.general.string)
        }
        KenteBridge.register("link", "open") { args, _ in
            open(args["url"] as? String ?? "")
            return .now(nil)
        }
        KenteBridge.register("phone", "call") { args, _ in
            open("tel:" + dial(args["number"] as? String ?? ""))
            return .now(nil)
        }
        KenteBridge.register("phone", "text") { args, _ in
            text(to: args["to"] as? String ?? "", body: args["body"] as? String ?? "")
            return .now(nil)
        }
        KenteBridge.register("store", "askForReview") { _, _ in
            DispatchQueue.main.async {
                if let scene = KenteBridge.controller?.view.window?.windowScene {
                    AppStore.requestReview(in: scene)
                }
            }
            return .now(nil)
        }
    }

    static func open(_ address: String) {
        guard let url = URL(string: address) else { return }
        UIApplication.shared.open(url)
    }

    /// A number as dialled: its digits and a leading `+`.
    static func dial(_ number: String) -> String {
        var out = ""
        for (i, c) in number.enumerated() where c.isASCII && (c.isNumber || (i == 0 && c == "+")) {
            out.append(c)
        }
        return out
    }

    private static var composer: MessageDelegate?

    /// The Messages composer over the app, or the Messages app where the
    /// phone can't text from inside an app.
    static func text(to: String, body: String) {
        guard MFMessageComposeViewController.canSendText(), let from = KenteBridge.controller else {
            var c = URLComponents()
            c.scheme = "sms"
            c.path = dial(to)
            if !body.isEmpty { c.queryItems = [URLQueryItem(name: "body", value: body)] }
            if let url = c.url { UIApplication.shared.open(url) }
            return
        }
        let sheet = MFMessageComposeViewController()
        sheet.recipients = [dial(to)]
        sheet.body = body
        let d = MessageDelegate { composer = nil }
        composer = d
        sheet.messageComposeDelegate = d
        var top: UIViewController = from
        while let p = top.presentedViewController { top = p }
        top.present(sheet, animated: true)
    }
}

private final class MessageDelegate: NSObject, MFMessageComposeViewControllerDelegate {
    let done: () -> Void
    init(_ done: @escaping () -> Void) { self.done = done }

    func messageComposeViewController(_ c: MFMessageComposeViewController, didFinishWith _: MessageComposeResult) {
        c.dismiss(animated: true)
        done()
    }
}

/// `PermissionStatus`'s cases.
enum PermissionStatus: String {
    case granted, denied, notAsked, restricted
}

/// Each `Permission` on iOS. Asking for one without its reason in
/// Info.plist would crash the app: it's denied instead, and the log says
/// what to add to kente.toml.
enum Permissions {
    static func status(_ kind: String, _ done: @escaping (PermissionStatus) -> Void) {
        switch kind {
        case "camera": done(capture(AVCaptureDevice.authorizationStatus(for: .video)))
        case "microphone": done(capture(AVCaptureDevice.authorizationStatus(for: .audio)))
        case "notifications":
            UNUserNotificationCenter.current().getNotificationSettings { s in
                done(notifications(s.authorizationStatus))
            }
        case "photos": photosStatus(done)
        case "contacts": contactsStatus(done)
        case "location": locationStatus(done)
        default: done(.denied)
        }
    }

    static func ask(_ kind: String, _ done: @escaping (Bool) -> Void) {
        if let key = reasons[kind], Bundle.main.object(forInfoDictionaryKey: key) == nil {
            NSLog("Kente: the app asked for %@ without saying why: add `%@ = \"...\"` to [permissions] in kente.toml", kind, kind)
            done(false)
            return
        }
        switch kind {
        case "camera", "microphone":
            let media: AVMediaType = kind == "camera" ? .video : .audio
            if AVCaptureDevice.authorizationStatus(for: media) == .notDetermined {
                AVCaptureDevice.requestAccess(for: media) { done($0) }
            } else {
                done(AVCaptureDevice.authorizationStatus(for: media) == .authorized)
            }
        case "notifications":
            UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { ok, _ in
                done(ok)
            }
        case "photos": askPhotos(done)
        case "contacts": askContacts(done)
        case "location": askLocation(done)
        default: done(false)
        }
    }

    /// The Info.plist key with the reason for each permission that needs one.
    static let reasons = [
        "camera": "NSCameraUsageDescription",
        "microphone": "NSMicrophoneUsageDescription",
        "photos": "NSPhotoLibraryUsageDescription",
        "contacts": "NSContactsUsageDescription",
        "location": "NSLocationWhenInUseUsageDescription",
    ]

    static func capture(_ s: AVAuthorizationStatus) -> PermissionStatus {
        switch s {
        case .authorized: .granted
        case .denied: .denied
        case .restricted: .restricted
        case .notDetermined: .notAsked
        @unknown default: .denied
        }
    }

    static func notifications(_ s: UNAuthorizationStatus) -> PermissionStatus {
        switch s {
        case .authorized, .provisional, .ephemeral: .granted
        case .denied: .denied
        case .notDetermined: .notAsked
        @unknown default: .denied
        }
    }

    /// Code the build left out: kente.toml doesn't name the permission.
    static func leftOut(_ kind: String) -> PermissionStatus {
        NSLog("Kente: this build has no %@ permission: add `%@ = \"...\"` to [permissions] in kente.toml", kind, kind)
        return .denied
    }

    #if KENTE_NO_PHOTOS
    static func photosStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("photos")) }
    static func askPhotos(_ done: @escaping (Bool) -> Void) { _ = leftOut("photos"); done(false) }
    #else
    static func photos(_ s: PHAuthorizationStatus) -> PermissionStatus {
        switch s {
        case .authorized, .limited: .granted
        case .denied: .denied
        case .restricted: .restricted
        case .notDetermined: .notAsked
        @unknown default: .denied
        }
    }

    static func photosStatus(_ done: @escaping (PermissionStatus) -> Void) {
        done(photos(PHPhotoLibrary.authorizationStatus(for: .readWrite)))
    }

    static func askPhotos(_ done: @escaping (Bool) -> Void) {
        PHPhotoLibrary.requestAuthorization(for: .readWrite) { s in done(photos(s) == .granted) }
    }
    #endif

    #if KENTE_NO_CONTACTS
    static func contactsStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("contacts")) }
    static func askContacts(_ done: @escaping (Bool) -> Void) { _ = leftOut("contacts"); done(false) }
    #else
    static let contacts = CNContactStore()

    static func contactsStatus(_ done: @escaping (PermissionStatus) -> Void) {
        switch CNContactStore.authorizationStatus(for: .contacts) {
        case .denied: done(.denied)
        case .restricted: done(.restricted)
        case .notDetermined: done(.notAsked)
        // `.authorized`, and `.limited` (iOS 18: some of them).
        default: done(.granted)
        }
    }

    static func askContacts(_ done: @escaping (Bool) -> Void) {
        contacts.requestAccess(for: .contacts) { ok, _ in done(ok) }
    }
    #endif

    #if KENTE_NO_LOCATION
    static func locationStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("location")) }
    static func askLocation(_ done: @escaping (Bool) -> Void) { _ = leftOut("location"); done(false) }
    #else
    static var locating: LocationAsk?

    static func location(_ s: CLAuthorizationStatus) -> PermissionStatus {
        switch s {
        case .authorizedWhenInUse, .authorizedAlways: .granted
        case .denied: .denied
        case .restricted: .restricted
        case .notDetermined: .notAsked
        @unknown default: .denied
        }
    }

    static func locationStatus(_ done: @escaping (PermissionStatus) -> Void) {
        done(location(CLLocationManager().authorizationStatus))
    }

    /// While the app is in use; the answer comes to the manager's delegate.
    static func askLocation(_ done: @escaping (Bool) -> Void) {
        let ask = LocationAsk { s in
            locating = nil
            done(location(s) == .granted)
        }
        locating = ask
        ask.start()
    }
    #endif
}

#if !KENTE_NO_LOCATION
final class LocationAsk: NSObject, CLLocationManagerDelegate {
    let manager = CLLocationManager()
    let done: (CLAuthorizationStatus) -> Void

    init(_ done: @escaping (CLAuthorizationStatus) -> Void) {
        self.done = done
        super.init()
    }

    func start() {
        manager.delegate = self
        if manager.authorizationStatus == .notDetermined {
            manager.requestWhenInUseAuthorization()
        } else {
            done(manager.authorizationStatus)
        }
    }

    func locationManagerDidChangeAuthorization(_ m: CLLocationManager) {
        // It's told the status once when the delegate is set: wait for
        // the person's answer.
        guard m.authorizationStatus != .notDetermined else { return }
        m.delegate = nil
        done(m.authorizationStatus)
    }
}
#endif
