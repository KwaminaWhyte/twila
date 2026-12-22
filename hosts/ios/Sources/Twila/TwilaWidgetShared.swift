#if !targetEnvironment(macCatalyst)
import ActivityKit
#endif
import Foundation

/// What the app and its widget extension share (ADR-045). `twila build ios`
/// compiles this file into both: ActivityKit matches a Live Activity's
/// attributes by this type, and both read the same App Group.
public enum TwilaWidgetStore {
    /// The App Group both are in: `group.` and the app's id. The extension's
    /// id is the app's and `.widgets`.
    public static var group: String {
        var id = Bundle.main.bundleIdentifier ?? "dev.twila.app"
        if id.hasSuffix(".widgets") { id = String(id.dropLast(".widgets".count)) }
        return "group.\(id)"
    }

    public static var defaults: UserDefaults? { UserDefaults(suiteName: group) }

    /// Where widget `name`'s drawings are kept: `{"entries": [...]}`.
    public static func key(_ name: String) -> String { "twila.widget.\(name)" }

    /// A picture from the web the app saved for its widgets: the extension
    /// can't load one while the widget draws.
    public static func imageFile(_ url: String) -> URL? {
        guard let dir = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group) else {
            return nil
        }
        // FNV-1a: the same name on both sides, every launch.
        var h: UInt64 = 0xcbf2_9ce4_8422_2325
        for b in url.utf8 {
            h ^= UInt64(b)
            h = h &* 0x100_0000_01b3
        }
        return dir.appendingPathComponent("TwilaWidgetImages/\(String(h, radix: 16))")
    }
}

#if !targetEnvironment(macCatalyst)
/// A Live Activity the app started with a `widget` (ADR-045). Its state is
/// the widget as the runtime drew it at the lock screen and Dynamic Island
/// sizes: JSON, kept small for ActivityKit's 4 KB.
@available(iOS 16.1, *)
public struct TwilaActivityAttributes: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        public var json: String
        public init(json: String) { self.json = json }
    }

    /// The `widget`'s name.
    public var name: String
    /// The runtime's id for it: `Install-1`.
    public var id: String

    public init(name: String, id: String) {
        self.name = name
        self.id = id
    }
}
#endif
