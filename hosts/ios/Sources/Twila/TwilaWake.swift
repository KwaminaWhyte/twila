import BackgroundTasks
import Foundation
import TwilaFFI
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
///   (`background.schedule`): a `BGAppRefreshTask` every `TwilaRefreshMinutes`
///   at the earliest (twila.toml `[background] refresh`). When iOS runs one,
///   the app's handler runs in the app that's there, or in the built-in
///   program started with no screen, and the task ends when the runtime
///   says (`background.done`) or iOS's time runs out.
/// - A watched region crossed (ADR-037) wakes the app the same way
///   (`wake`): the app's `on region` runs in the app that's there, or in
///   the built-in program started with no screen, and time passes until
///   the runtime says it's done. A location fix with the app behind
///   (`[background] location`) keeps time passing a moment (`keepAwake`).
public enum TwilaWake {
    /// The refresh task, listed in Info.plist's
    /// `BGTaskSchedulerPermittedIdentifiers`: the app's id and `.refresh`.
    static var refreshId: String { (Bundle.main.bundleIdentifier ?? "dev.twila.app") + ".refresh" }

    private static var permitted: Bool {
        let ids = Bundle.main.object(forInfoDictionaryKey: "BGTaskSchedulerPermittedIdentifiers") as? [String]
        return ids?.contains(refreshId) ?? false
    }

    /// The least time between refreshes, in minutes.
    private static var minutes: Double {
        (Bundle.main.object(forInfoDictionaryKey: "TwilaRefreshMinutes") as? NSNumber)?.doubleValue ?? 30
    }

    private static let center = Center()
    private static var task: BGTask?
    private static var ticker: Timer?
    private static var lastTick = CACurrentMediaTime()
    /// The refresh runs in a program started for it, with no screen.
    private static var headless = false
    /// The built-in program runs with no screen (`TwilaNative.startBackground`).
    private static var started = false
    /// Woken handlers still running (`on region`), and the latest time
    /// passes for them.
    private static var woken = 0
    private static var wokenUntil: CFTimeInterval = 0
    /// Time passes until then for anything else (a fix with the app behind).
    private static var awakeUntil: CFTimeInterval = 0
    private static var backgroundTask: UIBackgroundTaskIdentifier = .invalid

    /// As the app finishes launching: notifications come to Twila, and iOS
    /// learns who runs the refresh task (it must hear before launch ends).
    public static func setUp() {
        UNUserNotificationCenter.current().delegate = center
        if permitted {
            BGTaskScheduler.shared.register(forTaskWithIdentifier: refreshId, using: .main) { t in
                refresh(t)
            }
        }
        TwilaBridge.register("push", "register") { _, _ in
            UIApplication.shared.registerForRemoteNotifications()
            return .now(nil)
        }
        TwilaBridge.register("background", "schedule") { _, _ in
            schedule()
            return .now(nil)
        }
        TwilaBridge.register("background", "done") { args, _ in
            if ["region", "visit", "stop"].contains(args["what"] as? String ?? "") {
                woken = max(0, woken - 1)
            } else {
                finish(ok: args["ok"] as? Bool ?? true)
            }
            return .now(nil)
        }
        Regions.setUp()
        Visits.setUp()
        Stops.setUp()
    }

    /// The phone woke the app for `name` (`region`, ADR-037): it goes to
    /// the app, started with no screen if it isn't running, and time
    /// passes until the runtime says the handler is done, 25 s at most.
    static func wake(_ name: String, _ json: String) {
        guard startIfNeeded() else { return }
        woken += 1
        wokenUntil = max(wokenUntil, CACurrentMediaTime() + 25)
        TwilaBridge.send { TwilaNative.deviceEvent(name, json) }
        keepAwake(0)
    }

    /// Time passes for `seconds` more, with the app behind: requests are
    /// answered and sleeps end.
    static func keepAwake(_ seconds: Double) {
        awakeUntil = max(awakeUntil, CACurrentMediaTime() + seconds)
        if backgroundTask == .invalid {
            backgroundTask = UIApplication.shared.beginBackgroundTask(withName: "twila.wake") {
                woken = 0
                awakeUntil = 0
                endBackgroundTask()
            }
        }
        startTicking()
    }

    /// The app runs, on the screen or started with no screen for work in
    /// the background. False with no program to start (the dev host).
    private static func startIfNeeded() -> Bool {
        if controller != nil || started { return true }
        prepare()
        started = TwilaNative.startBackground()
        return started
    }

    private static func endBackgroundTask() {
        guard backgroundTask != .invalid else { return }
        UIApplication.shared.endBackgroundTask(backgroundTask)
        backgroundTask = .invalid
    }

    /// APNs gave the app its token: the app's `on pushToken`.
    public static func registered(_ token: Data) {
        let hex = token.map { String(format: "%02x", $0) }.joined()
        let json = TwilaBridge.json(["token": hex])
        TwilaBridge.send { TwilaNative.deviceEvent("pushToken", json) }
    }

    /// No token: no push entitlement (a dev host signed by a personal
    /// team), or no network. The log says so.
    public static func failed(_ error: Error) {
        twila_note("push: no token from APNs: \(error.localizedDescription)")
    }

    /// A notification's title, body and data (its keys other than `aps`),
    /// as the runtime reads a push message.
    static func message(_ c: UNNotificationContent) -> String {
        var data: [String: String] = [:]
        for (k, v) in c.userInfo {
            guard let k = k as? String, k != "aps" else { continue }
            data[k] = (v as? String) ?? "\(v)"
        }
        return TwilaBridge.json(["title": c.title, "body": c.body, "data": data])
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
            twila_note("background refresh: iOS won't schedule it: \(error.localizedDescription)")
        }
    }

    private static var controller: TwilaViewController? {
        (TwilaBridge.controller as? TwilaViewController).flatMap { $0.started ? $0 : nil }
    }

    /// iOS runs a refresh: the next is asked for, and the app's handler
    /// runs until the runtime says it's done.
    private static func refresh(_ t: BGTask) {
        schedule()
        finish(ok: false)
        task = t
        t.expirationHandler = { DispatchQueue.main.async { finish(ok: false) } }
        headless = controller == nil
        guard startIfNeeded() else { return finish(ok: true) }
        TwilaBridge.send { TwilaNative.deviceEvent("backgroundRefresh", "{}") }
        // `background.done` may have come already.
        guard task != nil else { return }
        startTicking()
    }

    private static func startTicking() {
        guard ticker == nil else { return }
        lastTick = CACurrentMediaTime()
        ticker = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in tick() }
    }

    /// The display link stops in the background: time passes here, so
    /// requests are answered and sleeps end, while a refresh, a woken
    /// handler or a moment asked for (`keepAwake`) lasts.
    private static func tick() {
        let now = CACurrentMediaTime()
        if task == nil && now >= awakeUntil && (woken == 0 || now >= wokenUntil) {
            woken = 0
            ticker?.invalidate()
            ticker = nil
            endBackgroundTask()
            return
        }
        if let c = controller {
            // The app came up while it ran with no screen: it starts
            // afresh and loads what it needs, so that work is over.
            if started {
                started = false
                woken = 0
                if headless { finish(ok: true) }
            }
            c.tickNow()
            return
        }
        let dt = max(0, now - lastTick)
        lastTick = now
        _ = TwilaNative.tick(dt)
        TwilaNative.logs()?.split(separator: "\n").forEach { print("Twila: \($0)") }
        if let c = TwilaNative.crashReports() { print("TwilaCrash: \(c)") }
    }

    private static func finish(ok: Bool) {
        task?.setTaskCompleted(success: ok)
        task = nil
    }

    /// What the view controller does before it starts the runtime: the
    /// app's files, the network, native code.
    private static func prepare() {
        TwilaNative.setUp()
        let files = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: files, withIntermediateDirectories: true)
        TwilaNative.setFilesDir(files.path)
        TwilaBridge.filesDir = files
        TwilaNative.setUtcOffset(TimeZone.current.secondsFromGMT())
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
                let json = TwilaWake.message(n.request.content)
                TwilaBridge.send { TwilaNative.deviceEvent("push", json) }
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
                TwilaViewController.open(url)
            }
            done()
        }
    }
}
