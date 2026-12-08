import CoreText
import Foundation
import KenteFFI
import UIKit

/// The Rust runtime (`hosts/ios/ffi`). Each call runs one event or frame
/// and gives the mount ops to apply, or nil when nothing changed. The bytes
/// are only valid until the next call: apply them first.
enum KenteNative {
    /// Ops as a buffer the renderer reads before the next call.
    typealias Ops = UnsafeBufferPointer<UInt8>

    private static func ops(_ b: KenteBytes) -> Ops? {
        guard let p = b.ptr else { return nil }
        return Ops(start: p, count: b.len)
    }

    private static func string(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { kente_free_string(p) }
        return String(cString: p)
    }

    /// Measurement and the network: once, before anything starts.
    static func setUp() {
        kente_set_measure(measureText)
        kente_set_fetch(fetch)
        KenteBridge.setUp()
    }

    static func setFilesDir(_ path: String) { kente_set_files_dir(path) }
    static func setUtcOffset(_ seconds: Int) { kente_set_utc_offset(Int64(seconds)) }
    static func setRewrites(_ lines: String) { kente_set_rewrites(lines) }
    static func setDark(_ dark: Bool) -> Ops? { ops(kente_set_dark(dark)) }
    static func setTextScale(_ scale: CGFloat) -> Ops? { ops(kente_set_text_scale(Float(scale))) }
    static func palette() -> String { string(kente_palette()) ?? "" }
    static func remount() -> Ops? { ops(kente_remount()) }
    static func start(_ source: String, mocks: String, width: Float, height: Float) -> Ops? {
        ops(kente_start(source, mocks, width, height))
    }
    static func startEmbedded(width: Float, height: Float) -> Ops? {
        ops(kente_start_embedded(width, height))
    }
    static func reload(_ source: String) -> Ops? { ops(kente_reload(source)) }
    static func tap(_ node: Int) -> Ops? { ops(kente_tap(UInt32(node))) }
    /// A gesture on a component: `kind` and `v` (six numbers) as `kente_gesture`.
    static func gesture(_ node: Int, _ kind: UInt32, _ v: [Float]) -> Ops? {
        ops(kente_gesture(UInt32(node), kind, v[0], v[1], v[2], v[3], v[4], v[5]))
    }
    static func refresh(_ list: Int) -> Ops? { ops(kente_refresh(UInt32(list))) }
    /// What swiping row `index` shows: (label, style) per button.
    static func rowActions(_ list: Int, _ index: Int) -> [(String, String)] {
        (string(kente_row_actions(UInt32(list), UInt32(index))) ?? "")
            .split(separator: "\n")
            .map { l in
                let p = l.split(separator: "\t", maxSplits: 1).map(String.init)
                return (p.first ?? "", p.count > 1 ? p[1] : "standard")
            }
    }
    static func rowAction(_ list: Int, _ index: Int, _ k: Int) -> Ops? {
        ops(kente_row_action(UInt32(list), UInt32(index), UInt32(k)))
    }
    static func changeText(_ node: Int, _ text: String) -> Ops? { ops(kente_change_text(UInt32(node), text)) }
    static func changeBool(_ node: Int, _ on: Bool) -> Ops? { ops(kente_change_bool(UInt32(node), on)) }
    static func changeNumber(_ node: Int, _ v: Double) -> Ops? { ops(kente_change_number(UInt32(node), v)) }
    /// Starts with the cell's id (4 bytes, little-endian).
    static func bindRow(list: Int, index: Int, recycled: Int) -> Ops? {
        ops(kente_bind_row(UInt32(list), Int32(index), Int32(recycled)))
    }
    /// Nil when there's no screen to go back to.
    static func back() -> Ops? { ops(kente_back()) }
    /// A link opened the app (`ridge://card/9967`).
    static func open(_ url: String) -> Ops? { ops(kente_open(url)) }
    /// `resume` or `background`: the app's `on resume` / `on background`.
    static func lifecycle(_ event: String) -> Ops? { ops(kente_lifecycle(event)) }
    static func tick(_ seconds: Double) -> Ops? { ops(kente_tick(seconds)) }
    static func resize(width: Float, height: Float) -> Ops? { ops(kente_resize(width, height)) }
    /// Room the tab bar takes under a tab's content; less than none reaches
    /// past the laid out screen.
    static func tabBar(room: Float) -> Ops? { ops(kente_tab_bar(room)) }
    /// Seconds until a tick is needed: -1 when nothing waits, 0 for every frame.
    static func wakeIn() -> Double { kente_wake_in() }
    static func busy() -> Bool { kente_busy() }
    static func error() -> String? { string(kente_error()) }
    static func logs() -> String? { string(kente_logs()) }
    static func crashReports() -> String? { string(kente_crash_reports()) }
    static func drive(_ command: String) -> Ops? { ops(kente_drive(command)) }
    static func driveReply() -> String { string(kente_drive_reply()) ?? "err\nno answer" }
    static func relaunch() -> Ops? { ops(kente_relaunch()) }
    static func tabShown(_ tabs: Int, _ index: Int) { kente_tab_shown(UInt32(tabs), UInt32(index)) }
    static func setAssetsDir(_ path: String) {
        KenteBridge.assetsDir = path
        kente_set_assets_dir(path)
    }
    static func nativeReply(_ id: UInt64, _ json: String) -> Ops? { ops(kente_native_reply(id, json)) }
    static func nativeEvent(_ node: Int, _ event: String, _ args: String) -> Ops? {
        ops(kente_native_event(UInt32(node), event, args))
    }
    /// A game's frame: ops only when it changed the rest of the app.
    static func canvasFrame(_ game: UInt32, _ dt: Double) -> Ops? { ops(kente_canvas_frame(game, dt)) }
}

/// Text measured as `UILabel` draws it (TextKit), in points.
private let measureText: KenteMeasureFn = { text, len, font, bold, family, familyLen, maxWidth, width, height in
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

/// A request over `URLSession`, on the runtime's worker thread: "status\nbody",
/// or status 0 with what went wrong.
private let fetch: KenteFetchFn = { method, url, body, timeoutMs in
    func reply(_ s: String) -> UnsafeMutablePointer<CChar>? { strdup(s) }
    guard let method, let url, let u = URL(string: String(cString: url)) else {
        return reply("0\nthe request couldn't be made")
    }
    var req = URLRequest(url: u, timeoutInterval: Double(timeoutMs) / 1000)
    req.httpMethod = String(cString: method)
    req.setValue("application/json", forHTTPHeaderField: "Accept")
    if let body {
        req.httpBody = Data(String(cString: body).utf8)
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
    }
    let done = DispatchSemaphore(value: 0)
    var out = "0\nYou're offline, or the server can't be reached."
    URLSession.shared.dataTask(with: req) { data, response, error in
        if let e = error as? URLError, e.code == .timedOut {
            out = "0\nThe request timed out."
        } else if let r = response as? HTTPURLResponse {
            out = "\(r.statusCode)\n" + String(decoding: data ?? Data(), as: UTF8.self)
        }
        done.signal()
    }.resume()
    done.wait()
    return reply(out)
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
        guard let dir = KenteBridge.assetsDir else { return nil }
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
