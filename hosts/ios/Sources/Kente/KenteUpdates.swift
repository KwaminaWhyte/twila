import Foundation
import KenteFFI

/// Over-the-air updates of a release app's program (ADR-035). The runtime
/// decides and checks everything; this only downloads. An update is looked
/// for at launch and when the app comes back, in the background, and taken
/// at the next launch.
enum KenteUpdates {
    private static var checking = false

    private static func string(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { kente_free_string(p) }
        return String(cString: p)
    }

    /// Before start: pick the program to run. The update's assets folder,
    /// when it has its own.
    static func launch() -> String? { string(kente_updates_launch()) }

    /// Look for a newer update and keep it for the next launch. Main thread.
    static func check() {
        guard !checking, let address = string(kente_updates_url()), let url = URL(string: address) else { return }
        checking = true
        var request = URLRequest(url: url)
        request.cachePolicy = .reloadIgnoringLocalCacheData
        URLSession.shared.dataTask(with: request) { data, response, _ in
            guard let data, (response as? HTTPURLResponse)?.statusCode == 200,
                  let manifest = String(data: data, encoding: .utf8),
                  let bundle = string(kente_updates_wants(manifest)),
                  let bundleURL = URL(string: bundle)
            else { return done() }
            URLSession.shared.dataTask(with: bundleURL) { data, response, _ in
                if let data, (response as? HTTPURLResponse)?.statusCode == 200 {
                    _ = data.withUnsafeBytes { buf in
                        kente_updates_stage(manifest, buf.bindMemory(to: UInt8.self).baseAddress, buf.count)
                    }
                }
                done()
            }.resume()
        }.resume()
    }

    private static func done() {
        DispatchQueue.main.async { checking = false }
    }
}
