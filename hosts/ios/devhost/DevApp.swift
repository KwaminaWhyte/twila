import UIKit

/// The dev host: the Twila VM in the simulator or on an iPhone, running
/// code from `twila dev --ios` (port 7700; the simulator shares the Mac's
/// network). When the code changes it reloads in place, keeping state. With
/// no dev server it runs the bundled `app.twl`.
final class DevViewController: TwilaViewController {
    /// Set when `twila dev` or `twila test` started this app.
    private let given = ProcessInfo.processInfo.environment["TWILA_DEV_SERVER"]
    private var server: String { given ?? "http://127.0.0.1:7700" }
    /// Given with the server: the session drives only the host it started.
    private let hostId = ProcessInfo.processInfo.environment["TWILA_DEV_ID"] ?? ""
    private var version: String?
    private var mockJson: String?
    private var rewriteLines: String?
    private var running = true
    /// What this host was built from: `twila dev` says when it doesn't
    /// match its own sources (an old build, another branch).
    private let build = TwilaNative.build()
    #if targetEnvironment(macCatalyst)
    private static let platform = "mac"
    #else
    private static let platform = "ios"
    #endif

    override func viewDidLoad() {
        TwilaCanvasView.stats = true
        super.viewDidLoad()
        Thread { [weak self] in self?.watch() }.start()
        Thread { [weak self] in self?.driveLoop() }.start()
    }

    override func mocks() -> String { mockJson ?? "[]" }

    /// The dev server's `assets` folder, copied here as the code comes.
    private let assets = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("twila-assets")
    override func assetsDir() -> String? { assets.path }

    /// Fetch the assets that changed ("name size" per line from `/assets`).
    private func syncAssets() {
        guard let list = get("/assets") else { return }
        try? FileManager.default.createDirectory(at: assets, withIntermediateDirectories: true)
        for line in list.split(separator: "\n") {
            let parts = line.split(separator: " ")
            guard parts.count == 2, let size = Int(parts[1]) else { continue }
            let name = String(parts[0])
            let file = assets.appendingPathComponent(name)
            let have = (try? FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int) ?? -1
            if have == size { continue }
            if let data = getData("/asset/" + (name.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? name)) { try? data.write(to: file, options: .atomic) }
        }
    }
    override func rewrites() -> String { rewriteLines ?? "" }

    override func source() -> String? {
        var got: (String?, String?, String?, String?)
        let done = DispatchSemaphore(value: 0)
        // Over Wi-Fi the first requests can be slow: wait longer for the
        // server that started this app.
        let wait = given == nil ? 2.0 : 10.0
        let deadline = Date().addingTimeInterval(wait)
        Thread { [self] in
            // Just launched, the phone's network may not be up yet: retry.
            repeat {
                got = (get("/version"), get("/source?host=\(Self.platform)&build=\(build)"), get("/mocks"), get("/rewrites"))
                if got.1 != nil && got.2 != nil { syncAssets(); break }
                Thread.sleep(forTimeInterval: 0.2)
            } while given != nil && Date() < deadline
            done.signal()
        }.start()
        if done.wait(timeout: .now() + wait) == .success, let src = got.1 {
            (version, mockJson, rewriteLines) = (got.0, got.2, got.3)
            return src
        }
        // The bundled app; the server's code comes as a reload, and drive
        // commands wait for it.
        version = "0"
        return Bundle.main.path(forResource: "app", ofType: "twl").flatMap { try? String(contentsOfFile: $0, encoding: .utf8) }
    }

    override func onStarted(ms: Double) {
        print(String(format: "Twila: first frame in %.1f ms", ms))
    }

    /// Wait for new code: the server answers `/next` when there is some.
    private func watch() {
        while running {
            guard let seen = version else {
                Thread.sleep(forTimeInterval: 0.1)
                continue
            }
            guard let reply = get("/next?v=\(seen)", timeout: 60) else {
                Thread.sleep(forTimeInterval: 0.5)
                continue
            }
            let v = String(reply.prefix { $0 != "\n" })
            let src = String(reply.drop { $0 != "\n" }.dropFirst())
            version = v
            syncAssets()
            DispatchQueue.main.async {
                let t = CACurrentMediaTime()
                self.reload(src)
                print(String(format: "Twila: reloaded in %.1f ms", (CACurrentMediaTime() - t) * 1000))
            }
        }
    }

    /// `twila drive` commands: the server holds `/drive-next` until one comes.
    private func driveLoop() {
        var missed = 0
        while running {
            // The id and version say which session started this and which
            // code it runs: a session ignores other hosts and old code.
            guard let cmd = get("/drive-next?host=\(Self.platform)&id=\(hostId)&v=\(version ?? "0")&build=\(build)", timeout: 35) else {
                Thread.sleep(forTimeInterval: 0.5)
                missed += 1
                // On a Mac the window closes with its `twila dev`.
                if Self.platform == "mac", given != nil, missed > 5 { exit(0) }
                continue
            }
            missed = 0
            if cmd.isEmpty { continue }
            post("/drive-result", runDrive(cmd))
        }
    }

    private func runDrive(_ cmd: String) -> String {
        guard let args = (try? JSONSerialization.jsonObject(with: Data(cmd.utf8))) as? [String] else {
            return "err\nthat command isn't a list of words"
        }
        guard args.count >= 2, args[0] == "wait" else { return onMain { self.drive(cmd) } }
        // Wait on the phone's own clock, checking every 50 ms.
        let text = args[1]
        let given = args.count > 2 ? args[2] : "5"
        guard let secs = Double(given.hasSuffix("s") ? String(given.dropLast()) : given) else {
            return "err\n`\(given)` isn't a number of seconds"
        }
        let sees = String(decoding: try! JSONSerialization.data(withJSONObject: ["sees", text]), as: UTF8.self)
        let deadline = Date().addingTimeInterval(secs)
        while true {
            let r = onMain { self.drive(sees) }
            if r.hasPrefix("ok\n") || r.hasPrefix("err\nthe app crashed") { return r }
            if Date() > deadline {
                return "err\n\"\(text)\" didn't show within \(given) s. The screen shows:\n" + r.drop { $0 != "\n" }.dropFirst()
            }
            Thread.sleep(forTimeInterval: 0.05)
        }
    }

    private func onMain(_ f: @escaping () -> String) -> String {
        var out = "err\nthe app's main thread didn't answer within 10 s"
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.main.async {
            out = f()
            done.signal()
        }
        _ = done.wait(timeout: .now() + 10)
        return out
    }

    private func get(_ path: String, timeout: Double = 1) -> String? {
        guard let url = URL(string: server + path) else { return nil }
        return request(URLRequest(url: url, timeoutInterval: timeout))
    }

    private func post(_ path: String, _ body: String) {
        guard let url = URL(string: server + path) else { return }
        var req = URLRequest(url: url, timeoutInterval: 2)
        req.httpMethod = "POST"
        req.httpBody = Data(body.utf8)
        _ = request(req)
    }

    private func getData(_ path: String) -> Data? {
        guard let url = URL(string: server + path) else { return nil }
        var out: Data?
        let done = DispatchSemaphore(value: 0)
        URLSession.shared.dataTask(with: URLRequest(url: url, timeoutInterval: 10)) { data, response, _ in
            if (response as? HTTPURLResponse)?.statusCode == 200 { out = data }
            done.signal()
        }.resume()
        done.wait()
        return out
    }

    /// The body of a 200 answer, or nil.
    private func request(_ req: URLRequest) -> String? {
        var out: String?
        let done = DispatchSemaphore(value: 0)
        URLSession.shared.dataTask(with: req) { data, response, _ in
            if (response as? HTTPURLResponse)?.statusCode == 200 {
                out = String(decoding: data ?? Data(), as: UTF8.self)
            }
            done.signal()
        }.resume()
        done.wait()
        return out
    }
}

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        // Push and background refresh (ADR-034). A dev host signed by a
        // personal team has no push entitlement, so it gets no token.
        TwilaWake.setUp()
        return true
    }

    func application(_: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        TwilaWake.registered(token)
    }

    func application(_: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        TwilaWake.failed(error)
    }

    func application(
        _: UIApplication, configurationForConnecting session: UISceneSession,
        options _: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: session.role)
        c.delegateClass = SceneDelegate.self
        return c
    }
}

/// One window: iOS requires the scene lifecycle.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo _: UISceneSession, options _: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        #if targetEnvironment(macCatalyst)
        // The app draws up to the window's top; the traffic lights stay.
        scene.titlebar?.titleVisibility = .hidden
        scene.titlebar?.toolbar = nil
        scene.sizeRestrictions?.minimumSize = CGSize(width: 480, height: 400)
        #endif
        let w = UIWindow(windowScene: scene)
        w.rootViewController = DevViewController()
        w.makeKeyAndVisible()
        window = w
    }
}
