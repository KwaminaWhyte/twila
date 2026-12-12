import AVFoundation
import MessageUI
import StoreKit
import UIKit
import UserNotifications
// Apple turns an app away for code that reads photos, contacts or the
// location without a reason in Info.plist: `twila build` leaves these out
// unless twila.toml's `[permissions]` names them (ADR-025).
#if !TWILA_NO_PHOTOS
import Photos
#endif
#if !TWILA_NO_CONTACTS
import Contacts
#endif
// Naming a place (`Location.name`) asks for nothing; following the phone
// is left out with TWILA_NO_LOCATION.
import CoreLocation

/// `permissions`, `clipboard`, `link`, `phone` and `store` (core.twl,
/// ADR-025): what the app asks the phone to allow, and what it hands to
/// other apps.
enum DeviceServices {
    static func register() {
        TwilaBridge.register("permissions", "status") { args, reply in
            Permissions.status(args["kind"] as? String ?? "") { reply($0.rawValue) }
            return .later
        }
        TwilaBridge.register("permissions", "ask") { args, reply in
            Permissions.ask(args["kind"] as? String ?? "") { reply($0) }
            return .later
        }
        TwilaBridge.register("permissions", "openSettings") { _, _ in
            open(UIApplication.openSettingsURLString)
            return .now(nil)
        }
        TwilaBridge.register("clipboard", "copy") { args, _ in
            UIPasteboard.general.string = args["text"] as? String ?? ""
            return .now(nil)
        }
        TwilaBridge.register("clipboard", "text") { _, _ in
            // Reading shows the phone's "pasted from" notice; ask only if
            // there's text.
            guard UIPasteboard.general.hasStrings else { return .now(nil) }
            return .now(UIPasteboard.general.string)
        }
        TwilaBridge.register("link", "open") { args, _ in
            open(args["url"] as? String ?? "")
            return .now(nil)
        }
        TwilaBridge.register("phone", "call") { args, _ in
            open("tel:" + dial(args["number"] as? String ?? ""))
            return .now(nil)
        }
        TwilaBridge.register("phone", "hideKeyboard") { _, _ in
            // Not now: the keyboard going lays the app out again, and the
            // program is still running.
            DispatchQueue.main.async {
                UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
            }
            return .now(nil)
        }
        TwilaBridge.register("phone", "text") { args, _ in
            text(to: args["to"] as? String ?? "", body: args["body"] as? String ?? "")
            return .now(nil)
        }
        // `Location.current()` and `on location` (ADR-032): asked for
        // first, like `Permissions.ask(.location)`.
        TwilaBridge.register("location", "current") { args, reply in
            let precise = args["precise"] as? Bool ?? true
            let timeout = args["timeout"] as? Double ?? 15
            Permissions.ask("location") { ok in
                DispatchQueue.main.async {
                    guard ok else { return reply(nil) }
                    Locating.current(precise: precise, timeout: timeout) { reply($0) }
                }
            }
            return .later
        }
        // What's at a place, in the person's language: no permission, as the
        // app gives the place (ADR-058).
        TwilaBridge.register("location", "name") { args, reply in
            let of = args["of"] as? [String: Any] ?? [:]
            let at = CLLocation(latitude: of["latitude"] as? Double ?? 0, longitude: of["longitude"] as? Double ?? 0)
            let g = CLGeocoder()
            g.reverseGeocodeLocation(at) { places, _ in
                _ = g
                guard let p = places?.first else { return reply(nil) }
                var out: [String: Any] = ["country": p.country ?? "", "countryCode": p.isoCountryCode ?? ""]
                if let c = p.locality ?? p.subAdministrativeArea { out["city"] = c }
                if let a = p.subLocality { out["area"] = a }
                if let n = p.areasOfInterest?.first ?? p.thoroughfare { out["name"] = n }
                if let r = p.administrativeArea { out["region"] = r }
                reply(out)
            }
            return .later
        }
        // Updates never ask by themselves: they start once it's allowed.
        TwilaBridge.register("location", "watch") { args, _ in
            Locating.watch(args["on"] as? Bool ?? false)
            return .now(nil)
        }
        // Every region the app watches (ADR-037), at launch and as it
        // changes: watched once `.locationAlways` is allowed.
        TwilaBridge.register("location", "regions") { args, _ in
            Regions.set(args["regions"] as? [[String: Any]] ?? [])
            return .now(nil)
        }
        // Whether the app watches visits (ADR-044), at launch and as it
        // changes: followed once `.locationAlways` is allowed.
        TwilaBridge.register("location", "visits") { args, _ in
            Visits.set(args["on"] as? Bool ?? false)
            return .now(nil)
        }
        // Whether the app watches stops (ADR-059), the same way. iOS
        // decides how long counts as one, so `after` isn't its to say.
        TwilaBridge.register("location", "stops") { args, _ in
            Stops.set(args["on"] as? Bool ?? false)
            return .now(nil)
        }
        // The look the person picked (`Appearance`, ADR-060), at launch and
        // before the ops drawn in it.
        TwilaBridge.register("appearance", "changed") { args, _ in
            TwilaLook.mode = args["mode"] as? String ?? "system"
            TwilaLook.dark = args["dark"] as? Bool
            (TwilaBridge.controller as? TwilaViewController)?.lookChanged()
            return .now(nil)
        }
        Media.register()
        TwilaBridge.register("store", "askForReview") { _, _ in
            DispatchQueue.main.async {
                if let scene = TwilaBridge.controller?.view.window?.windowScene {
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
        guard MFMessageComposeViewController.canSendText(), let from = TwilaBridge.controller else {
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
/// what to add to twila.toml.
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
        case "locationAlways": locationAlwaysStatus(done)
        case "bluetooth": TwilaBluetooth.status(done)
        case "calendar": calendarStatus(done)
        default: done(.denied)
        }
    }

    static func ask(_ kind: String, _ done: @escaping (Bool) -> Void) {
        if let key = reasons[kind], Bundle.main.object(forInfoDictionaryKey: key) == nil {
            NSLog("Twila: the app asked for %@ without saying why: add `%@ = \"...\"` to [permissions] in twila.toml", kind, kind)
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
        case "locationAlways": askLocationAlways(done)
        case "bluetooth": TwilaBluetooth.ask(done)
        case "calendar": askCalendar(done)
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
        "locationAlways": "NSLocationAlwaysAndWhenInUseUsageDescription",
        "bluetooth": "NSBluetoothAlwaysUsageDescription",
        "calendar": "NSCalendarsFullAccessUsageDescription",
    ]

    #if TWILA_NO_CALENDAR_READING
    static func calendarStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("calendar")) }
    static func askCalendar(_ done: @escaping (Bool) -> Void) { _ = leftOut("calendar"); done(false) }
    #else
    static func calendarStatus(_ done: @escaping (PermissionStatus) -> Void) { done(CalendarReader.status()) }
    static func askCalendar(_ done: @escaping (Bool) -> Void) { CalendarReader.ask(done) }
    #endif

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

    /// Code the build left out: twila.toml doesn't name the permission.
    static func leftOut(_ kind: String) -> PermissionStatus {
        NSLog("Twila: this build has no %@ permission: add `%@ = \"...\"` to [permissions] in twila.toml", kind, kind)
        return .denied
    }

    #if TWILA_NO_PHOTOS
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

    #if TWILA_NO_CONTACTS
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

    #if TWILA_NO_LOCATION
    static func locationStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("location")) }
    static func askLocation(_ done: @escaping (Bool) -> Void) { _ = leftOut("location"); done(false) }
    static func locationAlwaysStatus(_ done: @escaping (PermissionStatus) -> Void) { done(leftOut("locationAlways")) }
    static func askLocationAlways(_ done: @escaping (Bool) -> Void) { _ = leftOut("locationAlways"); done(false) }
    #else
    /// iOS asks for "always" once after "while using": whether it has.
    static let askedAlways = "twila.askedLocationAlways"

    /// `.locationAlways`: "while using" is a no once iOS has asked for
    /// more, and not asked before that.
    static func locationAlwaysStatus(_ done: @escaping (PermissionStatus) -> Void) {
        let s = CLLocationManager().authorizationStatus
        switch s {
        case .authorizedAlways: done(.granted)
        case .authorizedWhenInUse: done(UserDefaults.standard.bool(forKey: askedAlways) ? .denied : .notAsked)
        default: done(location(s))
        }
    }

    /// "While using" first if not asked yet, then "always" (ADR-037).
    static func askLocationAlways(_ done: @escaping (Bool) -> Void) {
        let ask = LocationAsk(always: true) { s in
            locating = nil
            done(s == .authorizedAlways)
        }
        locating = ask
        ask.start()
    }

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

/// The phone's location for `Location.current()` and `on location`,
/// as the JSON `Shape::Location` fits.
enum Locating {
    #if TWILA_NO_LOCATION
    static func current(precise _: Bool, timeout _: Double, _ done: @escaping ([String: Double]?) -> Void) {
        _ = Permissions.leftOut("location")
        done(nil)
    }

    static func watch(_: Bool) {}
    #else
    static let follower = Follower()

    static func current(precise: Bool, timeout: Double, _ done: @escaping ([String: Double]?) -> Void) {
        follower.current(precise: precise, timeout: timeout) { done($0.map(json)) }
    }

    static func watch(_ on: Bool) { follower.watch(on) }

    static func json(_ l: CLLocation) -> [String: Double] {
        ["latitude": l.coordinate.latitude, "longitude": l.coordinate.longitude,
         "accuracy": max(0, l.horizontalAccuracy)]
    }
    #endif
}

#if TWILA_NO_LOCATION
/// Regions need location: this build has none.
enum Regions {
    static func setUp() {}
    static func set(_ list: [[String: Any]]) {
        if !list.isEmpty { _ = Permissions.leftOut("locationAlways") }
    }
}

/// Stops need location too.
enum Stops {
    static func setUp() {}
    static func set(_ on: Bool) {
        if on { _ = Permissions.leftOut("locationAlways") }
    }
}

/// Visits need location too.
enum Visits {
    static func setUp() {}
    static func set(_ on: Bool) {
        if on { _ = Permissions.leftOut("locationAlways") }
    }
}
#else
/// Visits, for a travel journal (ADR-044): while the app watches them, iOS
/// says when the phone has moved a good way (significant location
/// changes: cell towers and Wi-Fi, about 500 m or more, a few times an
/// hour at most), with the app closed too, and relaunches it for each.
/// The place is named on the phone (`CLGeocoder`) and goes to the app's
/// `on visit` as its city and country; the runtime drops one the same as
/// the last. iOS follows only with "always" allowed.
final class Visits: NSObject, CLLocationManagerDelegate {
    static let shared = Visits()
    private static let key = "twila.visits"
    let manager = CLLocationManager()
    private let geocoder = CLGeocoder()

    /// As the app finishes launching: a move that relaunched the app is
    /// handed to this manager once it starts following again.
    static func setUp() { _ = shared }

    override init() {
        super.init()
        manager.delegate = self
        apply()
    }

    static func set(_ on: Bool) {
        UserDefaults.standard.set(on, forKey: key)
        shared.apply()
    }

    private var on: Bool { UserDefaults.standard.bool(forKey: Visits.key) }

    func apply() {
        guard on, manager.authorizationStatus == .authorizedAlways,
              CLLocationManager.significantLocationChangeMonitoringAvailable() else {
            manager.stopMonitoringSignificantLocationChanges()
            return
        }
        manager.startMonitoringSignificantLocationChanges()
    }

    func locationManagerDidChangeAuthorization(_: CLLocationManager) { apply() }

    func locationManager(_: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard on, let l = locations.last, l.horizontalAccuracy >= 0 else { return }
        // Naming the place needs the network: time for it with the app behind.
        let app = UIApplication.shared
        var task = UIBackgroundTaskIdentifier.invalid
        task = app.beginBackgroundTask(withName: "twila.visit") {
            app.endBackgroundTask(task)
            task = .invalid
        }
        geocoder.reverseGeocodeLocation(l) { places, error in
            defer { if task != .invalid { app.endBackgroundTask(task); task = .invalid } }
            guard let p = places?.first, let code = p.isoCountryCode else {
                if let error { NSLog("Twila: visit: iOS couldn't name the place: %@", error.localizedDescription) }
                return
            }
            var place: [String: Any] = [
                "country": p.country ?? code, "countryCode": code,
                "latitude": l.coordinate.latitude, "longitude": l.coordinate.longitude,
                "accuracy": l.horizontalAccuracy, "at": l.timestamp.timeIntervalSince1970,
            ]
            if let city = p.locality { place["city"] = city }
            TwilaWake.wake("visit", TwilaBridge.json(place))
        }
    }

    func locationManager(_: CLLocationManager, didFailWithError error: Error) {
        if (error as? CLError)?.code == .locationUnknown { return }
        NSLog("Twila: visits: %@", error.localizedDescription)
    }
}

/// Stops (ADR-059): while the app watches them, iOS says when the phone has
/// stayed somewhere and when it has left (`CLVisit`), with the app closed
/// too, and relaunches it for each. iOS does this only with "always"
/// allowed.
final class Stops: NSObject, CLLocationManagerDelegate {
    static let shared = Stops()
    private static let key = "twila.stops"
    let manager = CLLocationManager()

    static func setUp() { _ = shared }

    override init() {
        super.init()
        manager.delegate = self
        apply()
    }

    static func set(_ on: Bool) {
        UserDefaults.standard.set(on, forKey: key)
        shared.apply()
    }

    func apply() {
        if UserDefaults.standard.bool(forKey: Stops.key), manager.authorizationStatus == .authorizedAlways {
            manager.startMonitoringVisits()
        } else {
            manager.stopMonitoringVisits()
        }
    }

    func locationManagerDidChangeAuthorization(_: CLLocationManager) { apply() }

    func locationManager(_: CLLocationManager, didVisit visit: CLVisit) {
        var stop: [String: Any] = [
            "latitude": visit.coordinate.latitude, "longitude": visit.coordinate.longitude,
            "accuracy": visit.horizontalAccuracy,
        ]
        // Distant dates are iOS's way to say it doesn't know, or not yet.
        if visit.arrivalDate != .distantPast { stop["arrived"] = visit.arrivalDate.timeIntervalSince1970 }
        if visit.departureDate != .distantFuture { stop["left"] = visit.departureDate.timeIntervalSince1970 }
        TwilaWake.wake("stop", TwilaBridge.json(stop))
    }

    func locationManager(_: CLLocationManager, didFailWithError error: Error) {
        if (error as? CLError)?.code == .locationUnknown { return }
        NSLog("Twila: stops: %@", error.localizedDescription)
    }
}

/// One location manager: one-off fixes for `Location.current()`, and the
/// updates `on location` hears while something showing has one.
final class Follower: NSObject, CLLocationManagerDelegate {
    let manager = CLLocationManager()
    private var waiting: [UUID: (CLLocation?) -> Void] = [:]
    private var watching = false

    /// twila.toml `[background] location` (ADR-037): Info.plist has the
    /// location background mode, so updates go on with the app behind.
    static let inBackground =
        (Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String])?.contains("location") ?? false

    override init() {
        super.init()
        manager.delegate = self
        // Updates when the phone has moved 10 m: enough for "nearest".
        manager.distanceFilter = 10
        if Follower.inBackground {
            manager.allowsBackgroundLocationUpdates = true
            manager.showsBackgroundLocationIndicator = true
        }
    }

    func current(precise: Bool, timeout: Double, _ done: @escaping (CLLocation?) -> Void) {
        // A recent fix the phone already has.
        if let l = manager.location, -l.timestamp.timeIntervalSinceNow < 10,
           !precise || l.horizontalAccuracy <= 100 {
            return done(l)
        }
        let id = UUID()
        waiting[id] = done
        if !watching {
            manager.desiredAccuracy = precise ? kCLLocationAccuracyBest : kCLLocationAccuracyHundredMeters
        }
        manager.requestLocation()
        DispatchQueue.main.asyncAfter(deadline: .now() + max(1, timeout)) { [weak self] in
            self?.waiting.removeValue(forKey: id)?(nil)
        }
    }

    func watch(_ on: Bool) {
        guard on != watching else { return }
        watching = on
        if on {
            follow()
        } else {
            manager.stopUpdatingLocation()
        }
    }

    /// Updates start once location is allowed, never asking.
    private func follow() {
        guard watching, Permissions.location(manager.authorizationStatus) == .granted else { return }
        manager.desiredAccuracy = kCLLocationAccuracyBest
        manager.startUpdatingLocation()
    }

    func locationManagerDidChangeAuthorization(_: CLLocationManager) { follow() }

    func locationManager(_: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let l = locations.last else { return }
        let done = waiting
        waiting.removeAll()
        done.values.forEach { $0(l) }
        if watching {
            let json = TwilaBridge.json(Locating.json(l))
            TwilaBridge.send { TwilaNative.deviceEvent("location", json) }
            // Behind, time passes a moment for what `on location` does.
            if UIApplication.shared.applicationState == .background { TwilaWake.keepAwake(5) }
        }
    }

    func locationManager(_: CLLocationManager, didFailWithError error: Error) {
        // `locationUnknown` passes: the phone keeps trying.
        if (error as? CLError)?.code == .locationUnknown { return }
        let done = waiting
        waiting.removeAll()
        done.values.forEach { $0(nil) }
    }
}

final class LocationAsk: NSObject, CLLocationManagerDelegate {
    let manager = CLLocationManager()
    let done: (CLAuthorizationStatus) -> Void
    /// `.locationAlways`: "while using" first, then "always".
    let always: Bool
    private var answered = false
    private var prompted = false
    private var watchers: [NSObjectProtocol] = []

    init(always: Bool = false, _ done: @escaping (CLAuthorizationStatus) -> Void) {
        self.always = always
        self.done = done
        super.init()
    }

    func start() {
        manager.delegate = self
        switch manager.authorizationStatus {
        case .notDetermined: manager.requestWhenInUseAuthorization()
        case .authorizedWhenInUse where always: askAlways()
        default: finish()
        }
    }

    /// iOS asks for "always" once: after that it's the answer it has.
    /// Keeping "while using" changes nothing, so no change comes: the app
    /// coming back from the prompt says it was answered.
    private func askAlways() {
        let d = UserDefaults.standard
        guard !d.bool(forKey: Permissions.askedAlways) else { return finish() }
        d.set(true, forKey: Permissions.askedAlways)
        let n = NotificationCenter.default
        watchers.append(n.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
            self?.prompted = true
        })
        watchers.append(n.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            self?.finish()
        })
        manager.requestAlwaysAuthorization()
        // No prompt showed (iOS had asked before): the answer is as it is.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
            if self?.prompted == false { self?.finish() }
        }
    }

    private func finish() {
        guard !answered else { return }
        answered = true
        watchers.forEach { NotificationCenter.default.removeObserver($0) }
        watchers = []
        manager.delegate = nil
        done(manager.authorizationStatus)
    }

    func locationManagerDidChangeAuthorization(_ m: CLLocationManager) {
        // It's told the status once when the delegate is set: wait for
        // the person's answer.
        switch m.authorizationStatus {
        case .notDetermined: return
        case .authorizedWhenInUse where always && !prompted && !UserDefaults.standard.bool(forKey: Permissions.askedAlways):
            askAlways()
        default: finish()
        }
    }
}

/// Regions the phone watches (ADR-037): the runtime gives the whole list
/// (`location.regions`), kept here too, and iOS watches them with the app
/// closed and after a restart. A crossing wakes the app (`TwilaWake.wake`);
/// a region watched with the phone in it counts as going in, as the
/// runtime's stand-in does. iOS watches only with "always" allowed.
final class Regions: NSObject, CLLocationManagerDelegate {
    static let shared = Regions()
    private static let key = "twila.regions"
    let manager = CLLocationManager()
    /// Regions just watched: iOS says whether the phone is in them.
    private var fresh: Set<String> = []

    /// As the app finishes launching, so iOS can hand over a crossing
    /// that woke it.
    static func setUp() { _ = shared }

    override init() {
        super.init()
        manager.delegate = self
    }

    static func set(_ list: [[String: Any]]) {
        UserDefaults.standard.set(list, forKey: key)
        shared.apply()
    }

    /// Watch what the app watches, and stop watching the rest.
    func apply() {
        guard manager.authorizationStatus == .authorizedAlways,
              CLLocationManager.isMonitoringAvailable(for: CLCircularRegion.self) else { return }
        let list = UserDefaults.standard.array(forKey: Regions.key) as? [[String: Any]] ?? []
        var wanted: [String: CLCircularRegion] = [:]
        for r in list {
            guard let id = r["id"] as? String, let lat = r["latitude"] as? Double,
                  let lng = r["longitude"] as? Double, let radius = r["radius"] as? Double else { continue }
            let c = CLCircularRegion(
                center: CLLocationCoordinate2D(latitude: lat, longitude: lng),
                radius: min(radius, manager.maximumRegionMonitoringDistance), identifier: id)
            c.notifyOnEntry = true
            c.notifyOnExit = true
            wanted[id] = c
        }
        for old in manager.monitoredRegions {
            let w = wanted[old.identifier]
            if let o = old as? CLCircularRegion, let w, o.center.latitude == w.center.latitude,
               o.center.longitude == w.center.longitude, o.radius == w.radius {
                wanted[old.identifier] = nil
            } else {
                manager.stopMonitoring(for: old)
            }
        }
        for r in wanted.values {
            fresh.insert(r.identifier)
            manager.startMonitoring(for: r)
        }
    }

    private func crossed(_ id: String, _ entered: Bool) {
        let json = TwilaBridge.json(["id": id, "entered": entered])
        TwilaWake.wake("region", json)
    }

    func locationManagerDidChangeAuthorization(_: CLLocationManager) { apply() }

    func locationManager(_ m: CLLocationManager, didStartMonitoringFor r: CLRegion) {
        m.requestState(for: r)
    }

    func locationManager(_: CLLocationManager, didDetermineState state: CLRegionState, for r: CLRegion) {
        guard fresh.remove(r.identifier) != nil, state == .inside else { return }
        crossed(r.identifier, true)
    }

    func locationManager(_: CLLocationManager, didEnterRegion r: CLRegion) {
        fresh.remove(r.identifier)
        crossed(r.identifier, true)
    }

    func locationManager(_: CLLocationManager, didExitRegion r: CLRegion) {
        fresh.remove(r.identifier)
        crossed(r.identifier, false)
    }

    func locationManager(_: CLLocationManager, monitoringDidFailFor r: CLRegion?, withError e: Error) {
        NSLog("Twila: region %@: iOS can't watch it: %@", r?.identifier ?? "?", e.localizedDescription)
    }
}
#endif
