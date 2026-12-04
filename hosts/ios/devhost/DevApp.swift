import UIKit

/// The dev host: the Kente VM in the simulator or on an iPhone, running
/// code from `kente dev --ios` (port 7700; the simulator shares the Mac's
/// network). When the code changes it reloads in place, keeping state. With
/// no dev server it runs the bundled `app.kn`.
final class DevViewController: KenteViewController {
    private let server = ProcessInfo.processInfo.environment["KENTE_DEV_SERVER"] ?? "http://127.0.0.1:7700"
    private var version: String?
    private var mockJson: String?
    private var rewriteLines: String?
    private var running = true

    override func viewDidLoad() {
        super.viewDidLoad()
        Thread { [weak self] in self?.watch() }.start()
        Thread { [weak self] in self?.driveLoop() }.start()
    }

    override func mocks() -> String { mockJson ?? "[]" }
    override func rewrites() -> String { rewriteLines ?? "" }

    override func source() -> String? {
        var fetched: String?
        let done = DispatchSemaphore(value: 0)
        Thread { [self] in
            version = get("/version")
            fetched = get("/source")
            mockJson = get("/mocks")
            rewriteLines = get("/rewrites")
            done.signal()
        }.start()
        _ = done.wait(timeout: .now() + 2)
        if let fetched { return fetched }
        return Bundle.main.path(forResource: "app", ofType: "kn").flatMap { try? String(contentsOfFile: $0, encoding: .utf8) }
    }

    override func onStarted(ms: Double) {
        print(String(format: "Kente: first frame in %.1f ms", ms))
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
            DispatchQueue.main.async {
                let t = CACurrentMediaTime()
                self.reload(src)
                print(String(format: "Kente: reloaded in %.1f ms", (CACurrentMediaTime() - t) * 1000))
            }
        }
    }

    /// `kente drive` commands: the server holds `/drive-next` until one comes.
    private func driveLoop() {
        while running {
            guard let cmd = get("/drive-next?host=ios", timeout: 35) else {
                Thread.sleep(forTimeInterval: 0.5)
                continue
            }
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
            if r.hasPrefix("ok\n") { return r }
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
        let w = UIWindow(windowScene: scene)
        w.rootViewController = DevViewController()
        w.makeKeyAndVisible()
        window = w
    }
}
