import BackgroundTasks
import Foundation
import KenteFFI
import QuartzCore
import UIKit
import UserNotifications

/// Push notifications and background refresh (ADR-034): what the phone
/// wakes the app for. The app delegate calls `setUp()` as the app finishes
/// launching, and hands over the push token as APNs gives it
/// (`registered(_:)`, `failed(_:)`).
///
/// - The runtime asks for a token at launch when the app has `on
///   pushToken` (`push.register`); the token goes to it as hex.
/// - A push that comes while the app is open goes to `on push(message)`,
///   and shows as a banner too. Tapping a notification opens its `link`
///   through `on open(link)`, as any link does, the app closed or not.
/// - With `on backgroundRefresh`, the runtime asks for refreshes at launch
///   (`background.schedule`): a `BGAppRefreshTask` every `KenteRefreshMinutes`
///   at the earliest (kente.toml `[background] refresh`). When iOS runs one,
///   the app's handler runs in the app that's there, or in the built-in
///   program started with no screen, and the task ends when the runtime
///   says (`background.done`) or iOS's time runs out.
public enum KenteWake {
    /// The refresh task, listed in Info.plist's
    /// `BGTaskSchedulerPermittedIdentifiers`: the app's id and `.refresh`.
    static var refreshId: String { (Bundle.main.bundleIdentifier ?? "dev.kente.app") + ".refresh" }

    private static var permitted: Bool {
        let ids = Bundle.main.object(forInfoDictionaryKey: "BGTaskSchedulerPermittedIdentifiers") as? [String]
        return ids?.contains(refreshId) ?? false
    }

    /// The least time between refreshes, in minutes.
    private static var minutes: Double {
        (Bundle.main.object(forInfoDictionaryKey: "KenteRefreshMinutes") as? NSNumber)?.doubleValue ?? 30
    }

    private static let center = Center()
    private static var task: BGTask?
    private static var ticker: Timer?
    private static var lastTick = CACurrentMediaTime()
    /// The refresh runs in a program started for it, with no screen.
    private static var headless = false

    /// As the app finishes launching: notifications come to Kente, and iOS
    /// learns who runs the refresh task (it must hear before launch ends).
    public static func setUp() {
        UNUserNotificationCenter.current().delegate = center
        if permitted {
            BGTaskScheduler.shared.register(forTaskWithIdentifier: refreshId, using: .main) { t in
                refresh(t)
            }
        }
        KenteBridge.register("push", "register") { _, _ in
            UIApplication.shared.registerForRemoteNotifications()
            return .now(nil)
        }
        KenteBridge.register("background", "schedule") { _, _ in
            schedule()
            return .now(nil)
        }
        KenteBridge.register("background", "done") { args, _ in
            finish(ok: args["ok"] as? Bool ?? true)
            return .now(nil)
        }
    }

    /// APNs gave the app its token: the app's `on pushToken`.
    public static func registered(_ token: Data) {
        let hex = token.map { String(format: "%02x", $0) }.joined()
        let json = KenteBridge.json(["token": hex])
        KenteBridge.send { KenteNative.deviceEvent("pushToken", json) }
    }

    /// No token: no push entitlement (a dev host signed by a personal
    /// team), or no network. The log says so.
    public static func failed(_ error: Error) {
        kente_note("push: no token from APNs: \(error.localizedDescription)")
    }

    /// A notification's title, body and data (its keys other than `aps`),
    /// as the runtime reads a push message.
    static func message(_ c: UNNotificationContent) -> String {
        var data: [String: String] = [:]
        for (k, v) in c.userInfo {
            guard let k = k as? String, k != "aps" else { continue }
            data[k] = (v as? String) ?? "\(v)"
        }
        return KenteBridge.json(["title": c.title, "body": c.body, "data": data])
    }

    // -------------------------------------------------- background refresh

    /// Ask for the next refresh, `minutes` from now at the earliest.
    static func schedule() {
        guard permitted else { return }
        let r = BGAppRefreshTaskRequest(identifier: refreshId)
        r.earliestBeginDate = Date(timeIntervalSinceNow: minutes * 60)
        do {
            try BGTaskScheduler.shared.submit(r)
        } catch {
            kente_note("background refresh: iOS won't schedule it: \(error.localizedDescription)")
        }
    }

    private static var controller: KenteViewController? {
        (KenteBridge.controller as? KenteViewController).flatMap { $0.started ? $0 : nil }
    }

    /// iOS runs a refresh: the next is asked for, and the app's handler
    /// runs until the runtime says it's done.
    private static func refresh(_ t: BGTask) {
        schedule()
        finish(ok: false)
        task = t
        t.expirationHandler = { DispatchQueue.main.async { finish(ok: false) } }
        if controller != nil {
            headless = false
            KenteBridge.send { KenteNative.deviceEvent("backgroundRefresh", "{}") }
        } else {
            headless = true
            prepare()
            guard KenteNative.startBackground() else { return finish(ok: true) }
        }
        // `background.done` may have come already.
        guard task != nil else { return }
        lastTick = CACurrentMediaTime()
        ticker = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in tick() }
    }

    /// The display link stops in the background: time passes here, so
    /// requests are answered and sleeps end.
    private static func tick() {
        if let c = controller {
            // The app came up while a headless refresh ran: it starts
            // afresh and loads what it needs, so the refresh is over.
            if headless { return finish(ok: true) }
            c.tickNow()
            return
        }
        let now = CACurrentMediaTime()
        let dt = max(0, now - lastTick)
        lastTick = now
        _ = KenteNative.tick(dt)
        KenteNative.logs()?.split(separator: "\n").forEach { print("Kente: \($0)") }
        if let c = KenteNative.crashReports() { print("KenteCrash: \(c)") }
    }

    private static func finish(ok: Bool) {
        ticker?.invalidate()
        ticker = nil
        task?.setTaskCompleted(success: ok)
        task = nil
    }

    /// What the view controller does before it starts the runtime: the
    /// app's files, the network, native code.
    private static func prepare() {
        KenteNative.setUp()
        let files = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: files, withIntermediateDirectories: true)
        KenteNative.setFilesDir(files.path)
        KenteBridge.filesDir = files
        KenteNative.setUtcOffset(TimeZone.current.secondsFromGMT())
    }

    /// Notifications while the app is open, and taps on them.
    private final class Center: NSObject, UNUserNotificationCenterDelegate {
        /// A push while the app is open: the app's `on push`, and a banner
        /// as when it's closed. Local notifications show as banners too.
        func userNotificationCenter(
            _: UNUserNotificationCenter, willPresent n: UNNotification,
            withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void
        ) {
            if n.request.trigger is UNPushNotificationTrigger {
                let json = KenteWake.message(n.request.content)
                KenteBridge.send { KenteNative.deviceEvent("push", json) }
            }
            done([.banner, .list, .sound])
        }

        /// A tap on a notification opens its `link` (`on open(link)`); one
        /// that launched the app waits for it to start.
        func userNotificationCenter(
            _: UNUserNotificationCenter, didReceive r: UNNotificationResponse,
            withCompletionHandler done: @escaping () -> Void
        ) {
            if let link = r.notification.request.content.userInfo["link"] as? String, let url = URL(string: link) {
                KenteViewController.open(url)
            }
            done()
        }
    }
}
