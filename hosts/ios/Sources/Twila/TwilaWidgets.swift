import ActivityKit
import Foundation
import UIKit
import WidgetKit

/// Home screen widgets and Live Activities, the app's side (ADR-045).
///
/// The runtime draws a `widget` when the app calls `Widgets.update` and
/// sends what it drew here: it goes in the App Group, and WidgetKit draws
/// the widget again from it (`hosts/ios/Widget`, the extension `twila build
/// ios` adds). Pictures from the web are fetched here first: the extension
/// can't wait for them. A Live Activity's drawing goes to ActivityKit.
enum TwilaWidgets {
    static func register() {
        TwilaBridge.register("widgets", "update") { args, _ in
            let name = args["name"] as? String ?? ""
            let json = args["json"] as? String ?? ""
            TwilaWidgetStore.defaults?.set(json, forKey: TwilaWidgetStore.key(name))
            fetchImages(in: json) {
                WidgetCenter.shared.reloadTimelines(ofKind: name)
            }
            return .now(nil)
        }
        TwilaBridge.register("widgets", "clear") { _, _ in
            if let d = TwilaWidgetStore.defaults {
                for key in d.dictionaryRepresentation().keys where key.hasPrefix("twila.widget.") {
                    d.removeObject(forKey: key)
                }
            }
            WidgetCenter.shared.reloadAllTimelines()
            return .now(nil)
        }
        #if targetEnvironment(macCatalyst)
        // A Mac has no Live Activities before macOS 27.
        TwilaBridge.register("liveactivity", "start") { _, _ in .now(false) }
        TwilaBridge.register("liveactivity", "update") { _, _ in .now(nil) }
        TwilaBridge.register("liveactivity", "end") { _, _ in .now(nil) }
        #else
        TwilaBridge.register("liveactivity", "start") { args, _ in
            guard #available(iOS 16.2, *) else { return .now(false) }
            guard ActivityAuthorizationInfo().areActivitiesEnabled else { return .now(false) }
            let attributes = TwilaActivityAttributes(
                name: args["name"] as? String ?? "",
                id: args["id"] as? String ?? ""
            )
            let state = TwilaActivityAttributes.ContentState(json: args["json"] as? String ?? "{}")
            do {
                _ = try Activity.request(
                    attributes: attributes,
                    content: ActivityContent(state: state, staleDate: nil),
                    pushType: nil
                )
                return .now(true)
            } catch {
                return .now(false)
            }
        }
        TwilaBridge.register("liveactivity", "update") { args, _ in
            guard #available(iOS 16.2, *) else { return .now(nil) }
            let id = args["id"] as? String ?? ""
            guard let json = args["json"] as? String, let a = activity(id) else { return .now(nil) }
            Task { await a.update(ActivityContent(state: .init(json: json), staleDate: nil)) }
            return .now(nil)
        }
        TwilaBridge.register("liveactivity", "end") { args, _ in
            guard #available(iOS 16.2, *) else { return .now(nil) }
            guard let a = activity(args["id"] as? String ?? "") else { return .now(nil) }
            let last = (args["json"] as? String).map {
                ActivityContent(state: TwilaActivityAttributes.ContentState(json: $0), staleDate: nil)
            }
            Task { await a.end(last, dismissalPolicy: last == nil ? .immediate : .default) }
            return .now(nil)
        }
        #endif
    }

    #if !targetEnvironment(macCatalyst)
    @available(iOS 16.2, *)
    private static func activity(_ id: String) -> Activity<TwilaActivityAttributes>? {
        Activity<TwilaActivityAttributes>.activities.first { $0.attributes.id == id }
    }
    #endif

    /// Save each web picture the drawing shows where the extension finds
    /// it, then `done`. One that can't be fetched draws as nothing.
    private static func fetchImages(in json: String, done: @escaping () -> Void) {
        var urls = Set<String>()
        collect((try? JSONSerialization.jsonObject(with: Data(json.utf8))) as Any, into: &urls)
        let wanted = urls.filter { u in
            TwilaWidgetStore.imageFile(u).map { !FileManager.default.fileExists(atPath: $0.path) } ?? false
        }
        guard !wanted.isEmpty else { return done() }
        let group = DispatchGroup()
        for u in wanted {
            // A picture in the app's folder: the extension can't read there.
            if u.hasPrefix("/") {
                guard let file = TwilaWidgetStore.imageFile(u) else { continue }
                try? FileManager.default.createDirectory(
                    at: file.deletingLastPathComponent(), withIntermediateDirectories: true
                )
                try? small(u)?.write(to: file)
                continue
            }
            guard let url = URL(string: u), let file = TwilaWidgetStore.imageFile(u) else { continue }
            group.enter()
            URLSession.shared.dataTask(with: url) { data, _, _ in
                if let data {
                    try? FileManager.default.createDirectory(
                        at: file.deletingLastPathComponent(), withIntermediateDirectories: true
                    )
                    try? data.write(to: file)
                }
                group.leave()
            }.resume()
        }
        group.notify(queue: .main, execute: done)
    }

    /// A widget may use about 30 MB in all: a photo is made to fit it.
    private static func small(_ path: String) -> Data? {
        guard let i = UIImage(contentsOfFile: TwilaBridge.file(path).path) else { return nil }
        return Pictures.upright(i, most: 1000).pngData()
    }

    private static func collect(_ v: Any, into urls: inout Set<String>) {
        if let d = v as? [String: Any] {
            if d["view"] as? String == "Image", let s = d["source"] as? String, s.hasPrefix("http") || s.hasPrefix("/") {
                urls.insert(s)
            }
            for x in d.values { collect(x, into: &urls) }
        } else if let a = v as? [Any] {
            for x in a { collect(x, into: &urls) }
        } else if let s = v as? String, s.hasPrefix("{") {
            // A widget's entries hold each drawing as an object; a Live
            // Activity's comes as text.
            if let inner = try? JSONSerialization.jsonObject(with: Data(s.utf8)) {
                collect(inner, into: &urls)
            }
        }
    }
}
