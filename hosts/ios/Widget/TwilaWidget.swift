import ActivityKit
import SwiftUI
import WidgetKit

// The widget extension `twila build ios` adds to apps with a `widget`
// (ADR-045). It runs no Twila: the app drew each widget (a tree of views
// per size, as JSON) and left it in the App Group; this draws the tree with
// SwiftUI. Before the app first draws one, it shows what the build drew
// from the widget's defaults (`TwilaPlaceholders.json` in this bundle).
//
// The build writes `TwilaWidgetList.swift` beside this file: the bundle,
// a type per `widget` (`TwilaWidget_DataLeft`), and the Live Activity when
// the app starts one.

/// A widget's drawing at one moment.
struct TwilaEntry: TimelineEntry {
    let date: Date
    /// `{"title", "sizes", "views": {"small": tree, ...}}`
    let drawn: [String: Any]
}

struct TwilaProvider: TimelineProvider {
    let kind: String

    func placeholder(in context: Context) -> TwilaEntry {
        TwilaEntry(date: Date(), drawn: TwilaDrawings.placeholder(kind))
    }

    func getSnapshot(in context: Context, completion: @escaping (TwilaEntry) -> Void) {
        let entries = TwilaDrawings.entries(kind)
        let now = entries.last { $0.date <= Date() } ?? entries.first
        completion(now ?? placeholder(in: context))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<TwilaEntry>) -> Void) {
        var entries = TwilaDrawings.entries(kind)
        if entries.isEmpty { entries = [placeholder(in: context)] }
        // The one due now, and the ones planned after it.
        let now = Date()
        let current = entries.lastIndex { $0.date <= now } ?? 0
        var shown = Array(entries[current...])
        shown[0] = TwilaEntry(date: now, drawn: shown[0].drawn)
        completion(Timeline(entries: shown, policy: .never))
    }
}

/// What the app and the build drew.
enum TwilaDrawings {
    static func entries(_ kind: String) -> [TwilaEntry] {
        guard let text = TwilaWidgetStore.defaults?.string(forKey: TwilaWidgetStore.key(kind)),
              let root = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any],
              let list = root["entries"] as? [[String: Any]]
        else { return [] }
        return list.map { e in
            TwilaEntry(date: Date(timeIntervalSince1970: e["at"] as? Double ?? 0), drawn: e)
        }
    }

    static func placeholder(_ kind: String) -> [String: Any] {
        guard let url = Bundle.main.url(forResource: "TwilaPlaceholders", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let all = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let drawn = all[kind] as? [String: Any]
        else { return ["title": kind, "views": [String: Any]()] }
        return drawn
    }
}

/// A home screen widget: `kind` is the `widget`'s name. Each `widget` is
/// a type of its own in `TwilaWidgetList.swift` (WidgetKit makes them with
/// no arguments), whose body is this.
enum TwilaHomeWidget {
    static func configuration(
        kind: String, title: String, summary: String, families: [WidgetFamily]
    ) -> some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: TwilaProvider(kind: kind)) { entry in
            TwilaHomeView(entry: entry)
        }
        .configurationDisplayName(title)
        .description(summary)
        .supportedFamilies(families)
        .contentMarginsDisabled()
    }
}

struct TwilaHomeView: View {
    let entry: TwilaEntry
    @Environment(\.widgetFamily) var family

    var body: some View {
        let views = entry.drawn["views"] as? [String: Any] ?? [:]
        let size: String = switch family {
        case .systemMedium: "medium"
        case .systemLarge, .systemExtraLarge: "large"
        default: "small"
        }
        let tree = (views[size] ?? views["small"] ?? views.values.first) as? [String: Any] ?? [:]
        TwilaNode(node: tree, small: family == .systemSmall)
            .padding(TwilaNode.number(tree["padding"]) ?? 16)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .containerBackground(for: .widget) {
                TwilaColor.parse(tree["background"]) ?? Color(.systemBackground)
            }
            .widgetURL((tree["link"] as? String).flatMap(URL.init(string:)))
    }
}

/// A Live Activity started with a `widget`: its `lockScreen` drawing on the
/// lock screen, and its Dynamic Island sizes in the island.
@available(iOS 16.2, *)
struct TwilaLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: TwilaActivityAttributes.self) { context in
            let t = tree(context.state, "lockScreen")
            TwilaNode(node: t, small: false)
                .padding(TwilaNode.number(t["padding"]) ?? 16)
                .activityBackgroundTint(TwilaColor.parse(t["background"]))
                .widgetURL((t["link"] as? String).flatMap(URL.init(string:)))
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.bottom) {
                    TwilaNode(node: tree(context.state, "expanded"), small: false)
                }
            } compactLeading: {
                TwilaNode(node: tree(context.state, "compactLeading"), small: true)
            } compactTrailing: {
                TwilaNode(node: tree(context.state, "compactTrailing"), small: true)
            } minimal: {
                TwilaNode(node: tree(context.state, "minimal"), small: true)
            }
            .widgetURL((tree(context.state, "lockScreen")["link"] as? String).flatMap(URL.init(string:)))
        }
    }

    private func tree(_ state: TwilaActivityAttributes.ContentState, _ size: String) -> [String: Any] {
        let drawn = (try? JSONSerialization.jsonObject(with: Data(state.json.utf8))) as? [String: Any]
        let views = drawn?["views"] as? [String: Any] ?? [:]
        return (views[size] ?? views["lockScreen"]) as? [String: Any] ?? [:]
    }
}

/// One view of a drawing, and the views inside it.
struct TwilaNode: View {
    let node: [String: Any]
    /// A small widget: only the whole widget takes a tap, so a `Link` is text.
    let small: Bool
    @Environment(\.colorScheme) var scheme

    var body: some View {
        styled(content)
    }

    private var kids: [[String: Any]] { node["children"] as? [[String: Any]] ?? [] }
    private var view: String { node["view"] as? String ?? "" }

    static func number(_ v: Any?) -> CGFloat? {
        (v as? Double).map { CGFloat($0) } ?? (v as? Int).map { CGFloat($0) }
    }

    private func children() -> some View {
        ForEach(Array(kids.enumerated()), id: \.offset) { _, child in
            TwilaNode(node: child, small: small)
        }
    }

    private var gap: CGFloat? { Self.number(node["gap"]) }

    @ViewBuilder private var content: some View {
        switch view {
        case "Widget", "Column":
            VStack(alignment: horizontal, spacing: gap ?? 0) { children() }
        case "Row":
            HStack(alignment: vertical, spacing: gap ?? 8) { children() }
        case "Stack":
            ZStack { children() }
        case "Spacer":
            Spacer(minLength: 0)
        case "Divider":
            Divider()
        case "Text":
            text(node["value"] as? String ?? "")
        case "Badge":
            text(node["value"] as? String ?? "")
                .font(.system(size: Self.number(node["fontSize"]) ?? 12, weight: .semibold))
                .padding(.horizontal, 8)
                .padding(.vertical, 3)
        case "Link":
            if small {
                text(node["value"] as? String ?? "")
            } else if let to = (node["to"] as? String).flatMap(URL.init(string:)) {
                Link(destination: to) { text(node["value"] as? String ?? "") }
            } else {
                text(node["value"] as? String ?? "")
            }
        case "Icon":
            let size = Self.number(node["size"]) ?? 24
            Image(systemName: node["name"] as? String ?? "questionmark")
                .font(.system(size: size))
                .foregroundStyle(TwilaColor.parse(node["color"], scheme) ?? .primary)
        case "Image":
            picture
        case "Progress":
            progress
        default:
            VStack(alignment: .leading, spacing: 0) { children() }
        }
    }

    private var horizontal: HorizontalAlignment {
        switch node["align"] as? String {
        case "center": .center
        case "end", "trailing": .trailing
        default: .leading
        }
    }

    private var vertical: VerticalAlignment {
        switch node["align"] as? String {
        case "start", "top": .top
        case "end", "bottom": .bottom
        default: .center
        }
    }

    private func text(_ words: String) -> some View {
        var t = Text(words).font(font)
        if node["strike"] as? Bool == true { t = t.strikethrough() }
        if node["italic"] as? Bool == true { t = t.italic() }
        let fallback: Color = view == "Link" ? .accentColor : view == "Badge" ? .white : style == "caption" || style == "muted" ? .secondary : .primary
        return t.foregroundStyle(TwilaColor.parse(node["color"], scheme) ?? fallback)
            .lineLimit((node["lines"] as? Int) ?? (node["lines"] as? Double).map { Int($0) })
            .minimumScaleFactor(0.8)
    }

    private var style: String { node["style"] as? String ?? "" }

    private var font: Font {
        let weight: Font.Weight? = switch node["fontWeight"] as? String {
        case "bold": .bold
        case "semibold": .semibold
        case "medium": .medium
        case "regular": .regular
        default: nil
        }
        if let size = Self.number(node["fontSize"]) {
            return .system(size: size, weight: weight ?? .regular)
        }
        let base: Font = switch style {
        case "title": .title2.bold()
        case "headline": .headline
        case "caption": .caption
        default: .body
        }
        return weight.map { base.weight($0) } ?? base
    }

    @ViewBuilder private var picture: some View {
        let source = node["source"] as? String ?? ""
        let image: UIImage? = if source.hasPrefix("http") || source.hasPrefix("/") {
            TwilaWidgetStore.imageFile(source).flatMap { UIImage(contentsOfFile: $0.path) }
        } else {
            Bundle.main.url(forResource: "assets/\(source)", withExtension: nil)
                .flatMap { UIImage(contentsOfFile: $0.path) } ?? UIImage(named: source)
        }
        if let image {
            let fit = node["fit"] as? String
            Image(uiImage: image)
                .resizable()
                .aspectRatio(contentMode: fit == "contain" ? .fit : .fill)
        } else {
            Color.secondary.opacity(0.15)
        }
    }

    @ViewBuilder private var progress: some View {
        let value = min(max((node["value"] as? Double) ?? 0, 0), 1)
        let tint = TwilaColor.parse(node["color"], scheme) ?? .accentColor
        if node["style"] as? String == "ring" {
            ZStack {
                Circle().stroke(Color.secondary.opacity(0.2), lineWidth: 8)
                Circle()
                    .trim(from: 0, to: value)
                    .stroke(tint, style: StrokeStyle(lineWidth: 8, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                if let label = node["label"] as? String {
                    Text(label)
                        .font(.system(size: 13, weight: .bold, design: .rounded))
                        .multilineTextAlignment(.center)
                        .minimumScaleFactor(0.6)
                        .padding(10)
                }
            }
            .aspectRatio(1, contentMode: .fit)
        } else {
            ProgressView(value: value).tint(tint)
        }
    }

    @ViewBuilder private func styled(_ v: some View) -> some View {
        let w = Self.number(node["width"])
        let h = Self.number(node["height"])
        let grows = (Self.number(node["grow"]) ?? 0) > 0
        let base = v
            .padding(view == "Widget" ? 0 : (Self.number(node["padding"]) ?? 0))
            .frame(width: w, height: h)
            .frame(maxWidth: grows ? .infinity : nil, maxHeight: grows && view != "Row" ? .infinity : nil)
            .opacity((node["opacity"] as? Double) ?? 1)
        if view != "Widget", let bg = TwilaColor.parse(node["background"], scheme) {
            base.background(bg, in: RoundedRectangle(cornerRadius: Self.number(node["radius"]) ?? (view == "Badge" ? 10 : 0)))
        } else if view == "Badge" {
            base.background(Color.accentColor, in: Capsule())
        } else {
            base
        }
    }
}

/// Colors as the runtime writes them: `#RRGGBB`, `#light/#dark`, or a theme
/// color's name the app's theme doesn't set.
enum TwilaColor {
    static func parse(_ v: Any?, _ scheme: ColorScheme = .light) -> Color? {
        guard let s = v as? String, !s.isEmpty else { return nil }
        if s.contains("/") {
            let parts = s.split(separator: "/").map(String.init)
            let light = hex(parts[0])
            let dark = hex(parts.count > 1 ? parts[1] : parts[0])
            guard let light, let dark else { return nil }
            return Color(UIColor { $0.userInterfaceStyle == .dark ? dark : light })
        }
        if let c = hex(s) { return Color(c) }
        switch s {
        case "primary": return .accentColor
        case "success": return .green
        case "danger", "error": return .red
        case "warning": return .orange
        case "muted", "secondary": return .secondary
        case "text", "ink": return .primary
        case "onPrimary": return .white
        case "surface", "background": return Color(.systemBackground)
        default: return nil
        }
    }

    private static func hex(_ s: String) -> UIColor? {
        var t = s.trimmingCharacters(in: .whitespaces)
        guard t.hasPrefix("#") else { return nil }
        t.removeFirst()
        guard t.count == 6 || t.count == 8, let n = UInt64(t, radix: 16) else { return nil }
        let a = t.count == 8 ? CGFloat(n & 0xFF) / 255 : 1
        let v = t.count == 8 ? n >> 8 : n
        return UIColor(
            red: CGFloat((v >> 16) & 0xFF) / 255,
            green: CGFloat((v >> 8) & 0xFF) / 255,
            blue: CGFloat(v & 0xFF) / 255,
            alpha: a
        )
    }
}
