import CoreText
import Foundation
import TwilaFFI
import UIKit

/// The Rust runtime (`hosts/ios/ffi`). Each call runs one event or frame
/// and gives the mount ops to apply, or nil when nothing changed.
enum TwilaNative {
    /// Ops, copied out of the runtime's buffer. The runtime reuses that
    /// buffer on its next call, and applying ops can make one (a view that
    /// reports its size as it's laid out): a copy stays whole until it's read.
    typealias Ops = [UInt8]

    private static func ops(_ b: TwilaBytes) -> Ops? {
        guard let p = b.ptr else { return nil }
        return Ops(UnsafeBufferPointer(start: p, count: b.len))
    }

    private static func string(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { twila_free_string(p) }
        return String(cString: p)
    }

    /// Measurement and the network: once, before anything starts.
    static func setUp() {
        twila_set_measure(measureText)
        twila_set_fetch(fetch)
        TwilaStreams.setUp()
        TwilaBridge.setUp()
    }

    static func setFilesDir(_ path: String) { twila_set_files_dir(path) }
    static func setUtcOffset(_ seconds: Int) { twila_set_utc_offset(Int64(seconds)) }
    /// The phone's model ("iPhone17,1"; the simulator says what it imitates).
    static func setDeviceModel() {
        var info = utsname()
        uname(&info)
        var model = withUnsafeBytes(of: &info.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        if let sim = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] { model = sim }
        twila_set_device_model(model)
    }
    static func setRewrites(_ lines: String) { twila_set_rewrites(lines) }
    static func setDark(_ dark: Bool) -> Ops? { ops(twila_set_dark(dark)) }
    static func setLocale(_ code: String) -> Ops? { ops(twila_set_locale(code)) }
    static func setTextScale(_ scale: CGFloat) -> Ops? { ops(twila_set_text_scale(Float(scale))) }
    static func palette() -> String { string(twila_palette()) ?? "" }
    static func remount() -> Ops? { ops(twila_remount()) }
    static func start(_ source: String, mocks: String, width: Float, height: Float) -> Ops? {
        ops(twila_start(source, mocks, width, height))
    }
    static func startEmbedded(width: Float, height: Float) -> Ops? {
        ops(twila_start_embedded(width, height))
    }
    static func reload(_ source: String) -> Ops? { ops(twila_reload(source)) }
    static func tap(_ node: Int) -> Ops? { ops(twila_tap(UInt32(node))) }
    /// A gesture on a component: `kind` and `v` (six numbers) as `twila_gesture`.
    static func gesture(_ node: Int, _ kind: UInt32, _ v: [Float]) -> Ops? {
        ops(twila_gesture(UInt32(node), kind, v[0], v[1], v[2], v[3], v[4], v[5]))
    }
    static func refresh(_ list: Int) -> Ops? { ops(twila_refresh(UInt32(list))) }
    /// A list's last rows came near the screen: its `more` runs.
    static func more(_ list: Int) -> Ops? { ops(twila_more(UInt32(list))) }
    /// What swiping row `index` shows: (label, style) per button.
    static func rowActions(_ list: Int, _ index: Int) -> [(String, String)] {
        (string(twila_row_actions(UInt32(list), UInt32(index))) ?? "")
            .split(separator: "\n")
            .map { l in
                let p = l.split(separator: "\t", maxSplits: 1).map(String.init)
                return (p.first ?? "", p.count > 1 ? p[1] : "standard")
            }
    }
    static func rowAction(_ list: Int, _ index: Int, _ k: Int) -> Ops? {
        ops(twila_row_action(UInt32(list), UInt32(index), UInt32(k)))
    }
    static func changeText(_ node: Int, _ text: String) -> Ops? { ops(twila_change_text(UInt32(node), text)) }
    static func changeBool(_ node: Int, _ on: Bool) -> Ops? { ops(twila_change_bool(UInt32(node), on)) }
    static func changeNumber(_ node: Int, _ v: Double) -> Ops? { ops(twila_change_number(UInt32(node), v)) }
    /// Starts with the cell's id (4 bytes, little-endian).
    static func bindRow(list: Int, index: Int, recycled: Int) -> Ops? {
        ops(twila_bind_row(UInt32(list), Int32(index), Int32(recycled)))
    }
    /// Nil when there's no screen to go back to.
    static func back() -> Ops? { ops(twila_back()) }
    /// A link opened the app (`ridge://card/9967`).
    static func open(_ url: String) -> Ops? { ops(twila_open(url)) }
    /// `resume` or `background`: the app's `on resume` / `on background`.
    static func lifecycle(_ event: String) -> Ops? { ops(twila_lifecycle(event)) }
    /// Something the phone tells the app by itself, with its JSON:
    /// `location` (ADR-032); `pushToken`, `push` or `backgroundRefresh` (ADR-034);
    /// `region` (ADR-037).
    static func deviceEvent(_ name: String, _ args: String) -> Ops? { ops(twila_device_event(name, args)) }
    /// Woken in the background: start the built-in program with no screen
    /// if nothing runs, then send the event the phone woke the app for
    /// (`deviceEvent`). False with no program.
    static func startBackground() -> Bool { twila_start_background() }
    static func tick(_ seconds: Double) -> Ops? { ops(twila_tick(seconds)) }
    static func resize(width: Float, height: Float) -> Ops? { ops(twila_resize(width, height)) }
    /// Room the tab bar takes under a tab's content; less than none reaches
    /// past the laid out screen.
    static func tabBar(room: Float) -> Ops? { ops(twila_tab_bar(room)) }
    static func tabCover(_ cover: Float) -> Ops? { ops(twila_tab_cover(cover)) }
    /// Seconds until a tick is needed: -1 when nothing waits, 0 for every frame.
    static func wakeIn() -> Double { twila_wake_in() }
    static func busy() -> Bool { twila_busy() }
    /// What the runtime was built from; `twila dev` checks it matches.
    static func build() -> String { String(cString: twila_build()) }
    static func error() -> String? { string(twila_error()) }
    static func logs() -> String? { string(twila_logs()) }
    static func crashReports() -> String? { string(twila_crash_reports()) }
    static func drive(_ command: String) -> Ops? { ops(twila_drive(command)) }
    static func driveReply() -> String { string(twila_drive_reply()) ?? "err\nno answer" }
    static func relaunch() -> Ops? { ops(twila_relaunch()) }
    static func tabShown(_ tabs: Int, _ index: Int) -> Ops? { ops(twila_tab_shown(UInt32(tabs), UInt32(index))) }
    /// The tab already showing, tapped again.
    static func tabAgain(_ tabs: Int) -> Ops? { ops(twila_tab_again(UInt32(tabs))) }
    static func setAssetsDir(_ path: String) {
        TwilaBridge.assetsDir = path
        twila_set_assets_dir(path)
    }
    static func nativeReply(_ id: UInt64, _ json: String) -> Ops? { ops(twila_native_reply(id, json)) }
    /// What a socket or event stream said: `kind` 0 opened, 1 a message, 2 closed.
    static func streamEvent(_ id: UInt64, _ kind: Int32, event: String?, text: String, eventId: String?) -> Ops? {
        func c<R>(_ s: String?, _ f: (UnsafePointer<CChar>?) -> R) -> R {
            guard let s else { return f(nil) }
            return s.withCString { f($0) }
        }
        return c(event) { e in c(eventId) { i in ops(twila_stream_event(id, kind, e, text, i)) } }
    }
    /// The phone's connection came or went.
    static func setOnline(_ online: Bool) -> Ops? { ops(twila_set_online(online)) }
    static func nativeEvent(_ node: Int, _ event: String, _ args: String) -> Ops? {
        ops(twila_native_event(UInt32(node), event, args))
    }
    /// A game's frame: ops only when it changed the rest of the app.
    static func canvasFrame(_ game: UInt32, _ dt: Double) -> Ops? { ops(twila_canvas_frame(game, dt)) }
}

/// Text measured as `UILabel` draws it (TextKit), in points.
private let measureText: TwilaMeasureFn = { text, len, font, bold, family, familyLen, maxWidth, width, height in
    guard let text, let width, let height else { return }
    let s = String(decoding: UnsafeBufferPointer(start: text, count: len), as: UTF8.self)
    let name = family.map { String(decoding: UnsafeBufferPointer(start: $0, count: familyLen), as: UTF8.self) } ?? ""
    let f = Fonts.font(name, size: CGFloat(font), bold: bold)
    let limit = maxWidth < 0 ? CGFloat.greatestFiniteMagnitude : CGFloat(maxWidth)
    let r = (s.isEmpty ? " " : s as NSString).boundingRect(
        with: CGSize(width: limit, height: .greatestFiniteMagnitude),
        options: [.usesLineFragmentOrigin, .usesFontLeading],
        attributes: [.font: f],
        context: nil
    )
    width.pointee = s.isEmpty ? 0 : Float(ceil(r.width))
    height.pointee = Float(ceil(r.height))
}

/// One try of a request over `URLSession`, on the runtime's worker thread:
/// the status, header lines, a blank line and the body, or status 0 with
/// what went wrong. A download goes straight to its file. Says how far it
/// has got, and stops when the runtime no longer wants it.
private let fetch: TwilaFetchFn = { id, method, url, headers, body, bodyLen, to, timeoutMs in
    func reply(_ s: String) -> UnsafeMutablePointer<CChar>? { strdup(s) }
    guard let method, let url, let u = URL(string: String(cString: url)) else {
        return reply("0\nthe request couldn't be made")
    }
    var req = URLRequest(url: u, timeoutInterval: Double(timeoutMs) / 1000)
    req.httpMethod = String(cString: method)
    if let headers {
        for line in String(cString: headers).split(separator: "\n") {
            guard let colon = line.firstIndex(of: ":") else { continue }
            let name = line[..<colon].trimmingCharacters(in: .whitespaces)
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            req.setValue(value, forHTTPHeaderField: name)
        }
    }
    let payload = body.map { Data(bytes: $0, count: bodyLen) }
    let dest = to.map { URL(fileURLWithPath: String(cString: $0)) }
    let done = DispatchSemaphore(value: 0)
    let result = FetchResult()
    func finish(_ response: URLResponse?, _ data: Data?, _ error: Error?) {
        if let e = error as? URLError, e.code == .timedOut {
            result.text = "0\nThe request timed out."
        } else if let e = error as? URLError, e.code == .cancelled {
            result.text = "0\ncancelled"
        } else if let r = response as? HTTPURLResponse {
            var head = "\(r.statusCode)\n"
            for (k, v) in r.allHeaderFields {
                let value = "\(v)".replacingOccurrences(of: "\n", with: " ")
                head += "\(k): \(value)\n"
            }
            result.text = head + "\n" + String(decoding: data ?? Data(), as: UTF8.self)
        }
        done.signal()
    }
    let task: URLSessionTask
    if let dest {
        task = URLSession.shared.downloadTask(with: req) { file, response, error in
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard let file, (200..<300).contains(status) else {
                finish(response, file.flatMap { try? Data(contentsOf: $0) }, error)
                return
            }
            let fm = FileManager.default
            do {
                try fm.createDirectory(at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
                if fm.fileExists(atPath: dest.path) { try fm.removeItem(at: dest) }
                try fm.moveItem(at: file, to: dest)
                finish(response, nil, nil)
            } catch {
                result.text = "0\ncouldn't save the download: \(error.localizedDescription)"
                done.signal()
            }
        }
    } else if let payload {
        task = URLSession.shared.uploadTask(with: req, from: payload) { data, response, error in
            finish(response, data, error)
        }
    } else {
        task = URLSession.shared.dataTask(with: req) { data, response, error in
            finish(response, data, error)
        }
    }
    let watch = task.progress.observe(\.fractionCompleted) { p, _ in
        twila_http_progress(id, p.fractionCompleted)
    }
    task.resume()
    var stopped = false
    while done.wait(timeout: .now() + 0.1) == .timedOut {
        if !stopped && twila_http_cancelled(id) {
            stopped = true
            task.cancel()
        }
    }
    watch.invalidate()
    return reply(result.text)
}

/// What a request's completion handler hands back to the waiting thread.
private final class FetchResult: @unchecked Sendable {
    var text = "0\nYou're offline, or the server can't be reached."
}

/// The app's own fonts: files in its `assets` folder, by name without the
/// extension (a theme's `text title = 28 bold Fraunces`).
enum Fonts {
    /// File name to PostScript name, once registered.
    nonisolated(unsafe) private static var names: [String: String] = [:]

    /// A font at `size` points (already scaled), the app's when `family`
    /// names one it has, else the system's.
    static func font(_ family: String, size: CGFloat, bold: Bool, italic: Bool = false) -> UIFont {
        var f = UIFont.systemFont(ofSize: size, weight: bold ? .bold : .regular)
        if !family.isEmpty, let ps = name(family), let own = UIFont(name: ps, size: size) {
            f = own
            if bold { f = withTraits(f, .traitBold) }
        }
        if italic { f = withTraits(f, .traitItalic) }
        return f
    }

    private static func withTraits(_ f: UIFont, _ t: UIFontDescriptor.SymbolicTraits) -> UIFont {
        guard let d = f.fontDescriptor.withSymbolicTraits(f.fontDescriptor.symbolicTraits.union(t)) else { return f }
        return UIFont(descriptor: d, size: f.pointSize)
    }

    private static func name(_ family: String) -> String? {
        if let n = names[family] { return n }
        guard let dir = TwilaBridge.assetsDir else { return nil }
        for ext in ["ttf", "otf"] {
            let url = URL(fileURLWithPath: dir).appendingPathComponent("\(family).\(ext)")
            guard let data = CGDataProvider(url: url as CFURL), let cg = CGFont(data),
                  let ps = cg.postScriptName as String? else { continue }
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
            names[family] = ps
            return ps
        }
        return nil
    }
}
