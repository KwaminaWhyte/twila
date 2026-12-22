import AVKit
import CryptoKit
import ImageIO
import MapKit
import UIKit
import UIKit.UIGestureRecognizerSubclass
import WebKit

/// A view that puts each child exactly where Rust's layout said (`Frame`
/// ops, in points, relative to this box). It does no layout of its own.
class TwilaBox: UIView {
    /// `says:`, read in place of what's inside.
    var says: String?
    /// Read as one element: it `says:` something, or is tapped as a whole.
    var combined = false
    /// Tapped as a whole (`on tap`): VoiceOver calls it a button.
    var isButton = false

    override var isAccessibilityElement: Bool {
        get { combined }
        set { combined = newValue }
    }

    override var accessibilityLabel: String? {
        get { says ?? (combined ? Self.words(in: self).joined(separator: ", ") : nil) }
        set { says = newValue }
    }

    override var accessibilityTraits: UIAccessibilityTraits {
        get { isButton ? super.accessibilityTraits.union(.button) : super.accessibilityTraits }
        set { super.accessibilityTraits = newValue }
    }

    /// What VoiceOver would read inside `v`, in order.
    static func words(in v: UIView) -> [String] {
        v.subviews.filter { !$0.isHidden && $0.alpha > 0.01 && !$0.accessibilityElementsHidden }.flatMap { c -> [String] in
            if c.isAccessibilityElement, let l = c.accessibilityLabel, !l.isEmpty { return [l] }
            return words(in: c)
        }
    }

    /// Height of the content: the lowest child's bottom.
    var contentHeight: CGFloat { subviews.reduce(0) { max($0, $1.frame.maxY) } }

    /// Touches reach a child drawn outside this box, as it's seen: a `Tabs`
    /// bar reaches down past the safe area the app is laid out in.
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        if super.point(inside: point, with: event) { return true }
        if clipsToBounds { return false }
        return subviews.contains {
            !$0.isHidden && $0.alpha > 0.01 && $0.isUserInteractionEnabled
                && $0.point(inside: convert(point, to: $0), with: event)
        }
    }

    /// A box that shows nothing and listens for nothing lets touches through
    /// to what's behind it in a `Stack`, as on Android.
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        let hit = super.hitTest(point, with: event)
        guard hit === self, backgroundColor.map({ $0.cgColor.alpha < 0.01 }) ?? true,
              gestureRecognizers?.isEmpty ?? true, interactions.isEmpty else { return hit }
        return nil
    }
}

/// Applies mount ops from Rust to real UIKit views: one buffer per event or
/// frame, decoded and applied in place. Views go where `Frame` ops say.
final class UIKitRenderer {
    final class Node {
        let id: Int
        let kind: String
        let view: UIView
        /// Where children go (nil for leaves).
        let slot: UIView?
        var children: [Int] = []
        var parent = 0
        var props: [String: Any] = [:]
        /// A `Text(markdown: true)`'s first link: a tap opens it.
        var link: URL?
        /// A `RichText` paragraph's links: where each is in the text.
        var links: [(NSRange, String)] = []
        /// Set while we change the view, so its handler doesn't echo back.
        var updating = false
        var message: UILabel?
        var scroll: UIScrollView?
        /// An expandable sheet the person dragged up to full height.
        var expanded = false
        /// Shown by an `if` or `for` with `transition:`: comes in once it
        /// has a frame.
        var appearing = false
        /// Its `menu:`, shown on a long press.
        var contextMenu: ContextMenu?
        /// What its `gestures` prop asked for (`on drag`, `on pinch`...).
        var recognizers: [UIGestureRecognizer] = []
        /// `Tabs`: the system tab bar controller (Liquid Glass on iOS 26), a
        /// page per tab, what the bar shows (to set it only on a change), its
        /// delegate, and the frame layout gave it.
        var tabs: UITabBarController?
        var tabPages: [Int: UIViewController] = [:]
        var barItems: [String] = []
        var barHandler: TabBarHandler?
        var laidOut: CGRect = .zero
        var selected = 0
        var shown: UIViewController?
        weak var controller: UIViewController?
        /// A native view's arguments (`+Stars`, ADR-017).
        var native: TwilaProps?
        /// `Picker(style: .segmented)`.
        var segments: UISegmentedControl?

        init(_ id: Int, _ kind: String, _ view: UIView, _ slot: UIView?) {
            self.id = id
            self.kind = kind
            self.view = view
            self.slot = slot
        }
    }

    struct Col { let hex: String }
    struct Tok { let name: String }

    private let host: UIView
    private weak var controller: UIViewController?
    private(set) var nodes: [Int: Node] = [:]
    private var changedLists: [Int] = []
    private var scrolls: Set<Int> = []
    /// How much of a tab's page the floating bar covers, as last told.
    private var tabCover: Float = 0
    /// The navigation stack: the root `App`'s children, bottom first. The
    /// runtime keeps them all mounted; the top one shows. `stack` is the
    /// children as last shown; `leaving` a top removed in this batch, still
    /// on screen until it slides away; `swiped` a top the back swipe
    /// already moved off.
    private var rootId = 0
    private var stack: [Int] = []
    private var leaving: UIView?
    private var leavingStyle: (present: String, move: String)?
    /// The tab `leaving` was pushed inside, if it was.
    private var leavingTab: Int?
    /// `leaving`'s views with `shared:`, by name, and whether it moved the
    /// platform's way (so a shared view's flight can take its place).
    private var leavingShared: [String: Shared] = [:]
    private var leavingPlatform = false
    private var swiped = false
    /// The app is in a right-to-left language (its `App` says `rtl`): the
    /// layout mirrors the frames; UIKit mirrors its own bars, chevrons and
    /// the natural side of text.
    private(set) var rtl = false
    /// The trailing side: screens come in from it and go back to it.
    private var lead: CGFloat { rtl ? -1 : 1 }
    /// Run one native call and apply what it returns; set by the controller.
    var send: ((@escaping () -> TwilaNative.Ops?) -> Void) = { _ in }

    init(host: UIView, controller: UIViewController) {
        self.host = host
        self.controller = controller
    }

    func view(of id: Int) -> UIView? { nodes[id]?.view }

    /// Return on a field: on to the next one, or done (its `submit:`).
    private func returned(from n: Node) {
        guard let box = n.view as? TwilaField else { return }
        if let next = box.next() {
            next.field.becomeFirstResponder()
            return
        }
        box.field.resignFirstResponder()
        if n.props["submits"] as? Bool == true {
            let id = n.id
            send { TwilaNative.nativeEvent(id, "submit", "") }
        }
    }

    /// `autofill:` as the phone's content type.
    private func contentType(_ name: String?) -> UITextContentType? {
        switch name {
        case "name": .name
        case "email": .emailAddress
        case "phone": .telephoneNumber
        case "username": .username
        case "password": .password
        case "newPassword": .newPassword
        case "oneTimeCode": .oneTimeCode
        case "address": .fullStreetAddress
        case "postalCode": .postalCode
        default: nil
        }
    }

    // ---------------------------------------------------------------- decode

    private struct Reader {
        let b: TwilaNative.Ops
        var at: Int
        var more: Bool { at < b.count }
        mutating func u8() -> UInt8 { defer { at += 1 }; return b[at] }
        mutating func u32() -> UInt32 {
            var v: UInt32 = 0
            for i in 0..<4 { v |= UInt32(b[at + i]) << (8 * UInt32(i)) }
            at += 4
            return v
        }
        mutating func int() -> Int { Int(Int32(bitPattern: u32())) }
        mutating func f32() -> CGFloat { CGFloat(Float(bitPattern: u32())) }
        mutating func f64() -> Double {
            var v: UInt64 = 0
            for i in 0..<8 { v |= UInt64(b[at + i]) << (8 * UInt64(i)) }
            at += 8
            return Double(bitPattern: v)
        }
        mutating func str() -> String {
            let n = Int(u32())
            defer { at += n }
            return String(decoding: b[at..<(at + n)], as: UTF8.self)
        }
    }

    /// Done once, before the next ops: the app's colors changed.
    var beforeNext: (() -> Void)?

    func apply(_ ops: TwilaNative.Ops?, from start: Int = 0) {
        guard let ops, ops.count >= start + 2, ops[start] == UInt8(ascii: "K") else { return }
        if let before = beforeNext {
            beforeNext = nil
            before()
        }
        precondition(ops[start + 1] == 3, "op buffer version \(ops[start + 1]), but this host reads 3")
        var r = Reader(b: ops, at: start + 2)
        // `animate { }`: the whole update animates.
        if ops.count > start + 2, ops[start + 2] == 9 {
            _ = r.u8()
            let curve = r.str()
            let duration = Double(r.f32())
            guard !UIAccessibility.isReduceMotionEnabled, UIView.areAnimationsEnabled else {
                applyOps(&r)
                return
            }
            // What changed before this is laid out first, or it would
            // animate too.
            UIView.performWithoutAnimation { host.layoutIfNeeded() }
            born.removeAll()
            animating = true
            let (d, damping): (Double, CGFloat) = switch curve {
            case "spring": (0.5, 1)
            case "bouncy": (0.6, 0.62)
            case "quick": (0.2, 1)
            default: (0.35, 1)
            }
            let options: UIView.AnimationOptions = [.beginFromCurrentState, .allowUserInteraction,
                                                    curve == "quick" ? .curveEaseOut : .curveEaseInOut]
            UIView.animate(withDuration: duration > 0 ? duration : d, delay: 0,
                           usingSpringWithDamping: curve == "spring" || curve == "bouncy" ? damping : 1,
                           initialSpringVelocity: 0, options: options) {
                self.applyOps(&r)
                self.host.layoutIfNeeded()
            }
            animating = false
            return
        }
        applyOps(&r)
    }

    /// Views made by an animated update: they fade in where they belong
    /// rather than grow from nothing.
    private var born = Set<Int>()
    private var animating = false

    private func applyOps(_ r: inout Reader) {
        while r.more {
            switch r.u8() {
            case 1:
                let id = r.int()
                create(id, r.str())
                if animating {
                    born.insert(id)
                    UIView.performWithoutAnimation { nodes[id]?.view.alpha = 0 }
                }
            case 2:
                let id = r.int()
                let name = r.str()
                let value: Any
                switch r.u8() {
                case 1: value = r.str()
                case 2: value = r.f64()
                case 3: value = r.u8() != 0
                case 4: value = Col(hex: r.str())
                case 5: value = Tok(name: r.str())
                case 6: value = CGPoint(x: r.f64(), y: r.f64())
                default: fatalError("bad prop tag")
                }
                if let n = nodes[id] { set(n, name, value) }
            case 3:
                let id = r.int()
                let name = r.str()
                if let n = nodes[id] { n.props[name] = nil; set(n, name, nil) }
            case 4:
                let p = r.int(), i = r.int(), c = r.int()
                insert(parent: p, index: i, child: c)
            case 5:
                let p = r.int(), c = r.int()
                remove(parent: p, child: c)
            case 6:
                let p = r.int(), c = r.int(), i = r.int()
                move(parent: p, child: c, index: i)
            case 7:
                root(r.int())
            case 8:
                let id = r.int()
                let f = CGRect(x: r.f32(), y: r.f32(), width: r.f32(), height: r.f32())
                if let n = nodes[id] {
                    if born.contains(id) {
                        UIView.performWithoutAnimation { place(n, f); n.view.layoutIfNeeded() }
                        if !n.appearing { n.view.alpha = Self.opacity(n) }
                    } else {
                        place(n, f)
                    }
                    if n.appearing { appear(n) }
                }
            case 9:
                // Only first in a buffer means anything (above).
                _ = r.str()
                _ = r.f32()
            default:
                fatalError("bad op tag")
            }
        }
        // Lists change once all their properties are in.
        for id in changedLists {
            if let n = nodes[id], let list = n.view as? TwilaList { list.update(n) }
        }
        changedLists.removeAll()
        fillBars()
        bleedOut()
        for id in scrolls { if let n = nodes[id] { fitScroll(n) } }
        settleStack()
        statusBar()
    }

    // ------------------------------------------------------- navigation bars

    /// `Screen(leading:, trailing:)`: what's in them as the navigation bar's
    /// own buttons, so they look and press as the system's do (Liquid Glass
    /// on iOS 26). Filled again only when what they show changes.
    private func fillBars() {
        for n in nodes.values where n.kind == "Screen" {
            guard let screen = n.view as? ScreenView else { continue }
            let bars = n.children.compactMap { nodes[$0] }.filter { $0.kind == "Bar" }
            let shows = bars.map { barText($0) }.joined(separator: "|")
            if screen.barShows != shows {
                screen.barShows = shows
                var leading: [UIBarButtonItem] = [], trailing: [UIBarButtonItem] = []
                var middle: UIView?
                for b in bars {
                    let items = b.children.compactMap { nodes[$0] }.flatMap { barButtons($0, &middle) }
                    if (b.props["edge"] as? Tok)?.name == "leading" { leading += items } else { trailing += items }
                }
                // The system lays trailing buttons out from the edge inward.
                screen.fill(leading: leading, trailing: trailing.reversed(), middle: middle)
            }
            // A button it has no item for is the view itself, as laid out.
            for b in bars { sizeBarViews(b) }
        }
    }

    /// A tappable view that only shows an icon (`RoundButton`'s kind).
    private func iconOf(_ n: Node) -> Node? {
        var icon: Node?
        var only = true
        func look(_ n: Node) {
            switch n.kind {
            case "Icon": only = only && icon == nil; icon = n
            case "Column", "Row", "Stack": n.children.compactMap { nodes[$0] }.forEach(look)
            case _ where n.kind.hasPrefix("@"): n.children.compactMap { nodes[$0] }.forEach(look)
            default: only = false
            }
        }
        look(n)
        return only ? icon : nil
    }

    private func taps(_ n: Node) -> Bool {
        (n.props["gestures"] as? String)?.split(separator: " ").contains("tap") == true
    }

    /// The node inside `n` (a component's outer views have no look of their
    /// own) that's tapped, and its icon.
    private func iconButton(_ n: Node) -> (tap: Node, icon: Node)? {
        guard let icon = iconOf(n) else { return nil }
        var p: Node? = icon
        while let a = p {
            if taps(a) { return (a, icon) }
            if a === n { return nil }
            p = nodes[a.parent]
        }
        return nil
    }

    private func barButtons(_ n: Node, _ middle: inout UIView?) -> [UIBarButtonItem] {
        if n.kind == "Button" {
            let id = n.id
            let item = UIBarButtonItem(primaryAction: UIAction(title: n.props["label"] as? String ?? "") { [weak self] _ in
                self?.send { TwilaNative.tap(id) }
            })
            item.isEnabled = n.props["enabled"] as? Bool != false
            switch (n.props["style"] as? Tok)?.name {
            case "primary":
                if #available(iOS 26.0, *) { item.style = .prominent } else { item.style = .done }
                item.tintColor = Palette.primary
            case "destructive": item.tintColor = Palette.danger
            default: item.tintColor = color(n.props["color"]) ?? Palette.primary
            }
            return [item]
        }
        if n.kind == "Picker", let seg = n.segments {
            // In the title's place, as in the system's own apps.
            seg.removeFromSuperview()
            seg.translatesAutoresizingMaskIntoConstraints = true
            middle = seg
            return []
        }
        if let (tap, icon) = iconButton(n) {
            let id = tap.id
            let item = UIBarButtonItem(primaryAction: UIAction(
                image: UIImage(systemName: icon.props["name"] as? String ?? "")) { [weak self] _ in
                self?.send { TwilaNative.tap(id) }
            })
            var said: Node? = icon
            while let a = said, a !== n, a.props["says"] == nil { said = nodes[a.parent] }
            item.accessibilityLabel = said?.props["says"] as? String
            item.tintColor = Palette.ink
            item.isEnabled = said.map { Self.opacity($0) > 0.5 } ?? true
            return [item]
        }
        // A component's own views: what's inside them.
        if n.kind.hasPrefix("@") { return n.children.compactMap { nodes[$0] }.flatMap { barButtons($0, &middle) } }
        n.view.removeFromSuperview()
        n.view.translatesAutoresizingMaskIntoConstraints = false
        return [UIBarButtonItem(customView: n.view)]
    }

    /// What a bar's content shows, to tell when to fill it again.
    private func barText(_ n: Node) -> String {
        let own = ["edge", "label", "enabled", "style", "name", "says", "color", "opacity", "options"].compactMap { k -> String? in
            guard let v = n.props[k] else { return nil }
            return "\(k)=\((v as? Tok)?.name ?? (v as? Col)?.hex ?? "\(v)")"
        }
        return "\(n.id)\(n.kind)(\(own.joined(separator: ",")))" + n.children.compactMap { nodes[$0] }.map(barText).joined()
    }

    private func sizeBarViews(_ b: Node) {
        for c in b.children.compactMap({ nodes[$0] }) where !c.view.translatesAutoresizingMaskIntoConstraints {
            let size = c.view.bounds.size
            guard size.width > 0 else { continue }
            let own = c.view.constraints.filter { $0.identifier == "bar" }
            if own.count == 2 {
                own[0].constant = size.width
                own[1].constant = size.height
            } else {
                let w = c.view.widthAnchor.constraint(equalToConstant: size.width)
                let h = c.view.heightAnchor.constraint(equalToConstant: size.height)
                for x in [w, h] { x.identifier = "bar"; x.isActive = true }
            }
        }
    }

    private func place(_ n: Node, _ f: CGRect) {
        if n.kind == "Banner", let m = n.message {
            // At the top: the banner's buttons go under it.
            let w = f.width - 28
            let h = m.sizeThatFits(CGSize(width: w, height: .greatestFiniteMagnitude)).height
            m.frame = CGRect(x: 14, y: 12, width: w, height: min(ceil(h), max(0, f.height - 24)))
        }
        if n.kind == "Sheet" {
            n.view.frame = CGRect(x: 0, y: 0, width: f.width, height: f.height)
        } else if n.kind == "Tabs" {
            n.laidOut = f
        } else if n.parent == rootId, n.parent != 0, tabOf(n) != nil {
            // Pushed inside a tab: in its page (see `placeInTab`).
            n.laidOut = f
            placeInTab(n)
        } else if n.parent != 0, n.parent == rootId, style(n).present != "push",
                  let slot = nodes[rootId]?.slot, let w = slot.window {
            // A presented screen runs down past the home indicator, as the
            // system's sheets do.
            var f = f
            let bottom = slot.convert(CGPoint(x: 0, y: w.bounds.maxY), from: w).y
            f.size.height = max(f.height, bottom - f.minY)
            n.view.frame = f
        } else if n.kind == "Picker", let slot = nodes[n.parent]?.slot, n.view.superview !== slot {
            // In the navigation bar's middle, which places it.
        } else if n.parent != 0, !n.view.transform.isIdentity {
            // Scaled, turned or moved: its frame is what layout gave it
            // before that.
            n.view.bounds.size = f.size
            n.view.center = CGPoint(x: f.midX, y: f.midY)
        } else if n.parent != 0 {
            n.view.frame = f
            if n.props["bleed"] as? Bool == true { n.laidOut = f; bleeding.insert(n.id) }
            if n.kind == "Image", let src = n.props["source"] as? String { loadImage(n, src) }
        } else if n.kind == "Cell" {
            n.view.frame = CGRect(x: 0, y: 0, width: f.width, height: f.height)
        }
        // The bar sits at the bottom of the frame it was just given (it was
        // built before the first frame, at zero size).
        if n.kind == "Tabs" { layoutTabs(n) }
        if n.scroll != nil { scrolls.insert(n.id) }
        // A child moved: its scrolling ancestor's content may be taller.
        var p = nodes[n.parent]
        while let a = p {
            if a.scroll != nil { scrolls.insert(a.id); break }
            p = nodes[a.parent]
        }
    }

    /// Views with `bleed:`, placed at least once.
    private var bleeding: Set<Int> = []

    /// `bleed: true`: a view that reaches the top or bottom of its screen
    /// runs on under the status bar or home indicator. The layout doesn't
    /// know: what scrolls in it keeps clear of them with insets.
    private func bleedOut() {
        for id in bleeding {
            guard let n = nodes[id], n.props["bleed"] as? Bool == true else { bleeding.remove(id); continue }
            guard let w = n.view.window, let sup = n.view.superview, let root = nodes[rootId]?.slot else { continue }
            var up: UIView? = sup
            while let v = up, !(v is ScreenView), v !== root { up = v.superview }
            // The app's whole area, for a screen with no `Screen(...)` in it.
            guard let screen = up else { continue }
            let at = sup.convert(n.laidOut, to: screen)
            let safe = w.safeAreaInsets
            let top = at.minY <= 1 ? safe.top : 0
            // On a tab's page the floating bar covers the end: on under it.
            let cover = barOverlap(screen)
            let bottom = cover > 0 && at.maxY >= screen.bounds.height - cover - 1
                ? max(0, screen.bounds.height - at.maxY)
                : at.maxY >= min(screen.bounds.height, root.bounds.height) - 1 ? safe.bottom : 0
            let f = n.laidOut.inset(by: UIEdgeInsets(top: -top, left: 0, bottom: -bottom, right: 0))
            // What holds it lets it out.
            up = sup
            while top + bottom > 0, let v = up, v !== root { v.clipsToBounds = false; up = v.superview }
            if n.view.frame != f { n.view.frame = f }
            let inset = UIEdgeInsets(top: top, left: 0, bottom: bottom, right: 0)
            (n.view as? TwilaCamera)?.covered = inset
            let old = bled[id] ?? .zero
            bled[id] = inset
            if let s = (n.view as? TwilaList) ?? n.scroll {
                if top > 0 { (screen as? ScreenView)?.follow(s) }
                if old != inset {
                    let atTop = s.contentOffset.y <= -s.adjustedContentInset.top + 1
                    s.contentInset.top += inset.top - old.top
                    s.contentInset.bottom += inset.bottom - old.bottom
                    s.scrollIndicatorInsets = inset
                    if atTop { s.contentOffset.y = -s.adjustedContentInset.top }
                }
                if n.scroll != nil { scrolls.insert(id) }
            }
        }
        bled = bled.filter { bleeding.contains($0.key) }
    }
    /// The insets each has been given for it.
    private var bled: [Int: UIEdgeInsets] = [:]

    /// A scroll view's content as tall as its children reach (as wide, for
    /// `Scroll(.horizontal)`).
    private func fitScroll(_ n: Node) {
        guard let scroll = n.scroll, let content = n.slot as? TwilaBox else { return }
        if let screen = n.view as? ScreenView { screen.placeScroll() } else { scroll.frame = n.view.bounds }
        if (n.props["axis"] as? Tok)?.name == "horizontal" {
            let w = max(content.subviews.reduce(0) { max($0, $1.frame.maxX) }, scroll.bounds.width)
            content.frame = CGRect(x: 0, y: 0, width: w, height: scroll.bounds.height)
            scroll.contentSize = content.frame.size
            scroll.alwaysBounceVertical = false
            scroll.showsHorizontalScrollIndicator = false
            scroll.isPagingEnabled = n.props["paging"] as? Bool == true
            return
        }
        // A screen on a tab's page runs under the floating bar: its content
        // scrolls on until the last of it clears the bar.
        let under = n.kind == "Screen" ? barOverlap(scroll) : 0
        let room = scroll.bounds.height - scroll.contentInset.top - scroll.contentInset.bottom
        let h = max(content.contentHeight + under, room)
        content.frame = CGRect(x: 0, y: 0, width: scroll.bounds.width, height: h)
        scroll.contentSize = content.frame.size
    }

    /// How far a floating tab bar reaches over the bottom of `v`.
    private func barOverlap(_ v: UIView) -> CGFloat {
        for n in nodes.values where n.kind == "Tabs" {
            guard let tc = n.tabs, !tc.tabBar.isHidden, v.isDescendant(of: tc.view) else { continue }
            let bar = tc.tabBar.convert(tc.tabBar.bounds, to: nil)
            return max(0, v.convert(v.bounds, to: nil).maxY - bar.minY)
        }
        return 0
    }

    // ----------------------------------------------------------------- views

    private func label(_ size: CGFloat = 16, color: UIColor = Palette.ink) -> UILabel {
        let l = InsetLabel()
        l.font = kfont(size)
        l.textColor = color
        l.numberOfLines = 0
        return l
    }

    private func rounded(_ v: UIView, fill: UIColor?, line: UIColor? = nil, radius: CGFloat = 12) {
        v.backgroundColor = fill
        v.layer.cornerRadius = radius
        v.layer.borderWidth = line == nil ? 0 : 1
        v.layer.borderColor = line?.cgColor
        v.clipsToBounds = true
    }

    private func create(_ id: Int, _ kind: String) {
        let node: Node
        switch kind {
        case "Text":
            node = Node(id, kind, label(), nil)
        // The layout pads it; the words sit in the middle.
        case "Badge":
            let l = label()
            l.textAlignment = .center
            node = Node(id, kind, l, nil)
        // Text that opens its `to` when tapped.
        case "Link":
            let l = label()
            l.isUserInteractionEnabled = true
            l.accessibilityTraits = .link
            let n = Node(id, kind, l, nil)
            l.addGestureRecognizer(TapRecognizer { [weak n] in
                if let url = n?.link { UIApplication.shared.open(url) }
            })
            node = n
        case "Icon":
            let v = UIImageView()
            v.contentMode = .scaleAspectFit
            v.tintColor = Palette.ink
            node = Node(id, kind, v, nil)
        case "Button":
            let b = UIButton(type: .custom)
            b.titleLabel?.font = kfont(16)
            b.titleLabel?.lineBreakMode = .byTruncatingTail
            b.setTitleColor(Palette.ink, for: .normal)
            rounded(b, fill: Palette.surface, line: Palette.line)
            b.addAction(UIAction { [weak self] _ in self?.send { TwilaNative.tap(id) } }, for: .touchUpInside)
            node = Node(id, kind, b, nil)
        case "TextField":
            let box = TwilaField()
            let f = box.field
            f.font = kfont(16)
            f.textColor = Palette.ink
            rounded(f, fill: Palette.field, line: Palette.line)
            box.message.font = kfont(FieldError.font)
            box.message.textColor = Palette.danger
            let n = Node(id, kind, box, nil)
            f.addAction(UIAction { [weak self, weak n] _ in
                guard let n, !n.updating else { return }
                self?.send { TwilaNative.changeText(id, f.text ?? "") }
            }, for: .editingChanged)
            box.returned = { [weak self, weak n] in
                guard let self, let n else { return }
                self.returned(from: n)
            }
            node = n
        case "TextArea":
            let t = TwilaTextArea()
            t.font = kfont(16)
            t.textColor = Palette.ink
            t.textContainerInset = UIEdgeInsets(top: 10, left: 8, bottom: 10, right: 8)
            rounded(t, fill: Palette.field, line: Palette.line)
            let n = Node(id, kind, t, nil)
            t.changed = { [weak self, weak n] text in
                guard let n, !n.updating else { return }
                self?.send { TwilaNative.changeText(id, text) }
            }
            node = n
        case "Checkbox", "Toggle":
            let c = TwilaCheck(toggle: kind == "Toggle")
            let n = Node(id, kind, c, nil)
            c.changed = { [weak self, weak n] on in
                guard let n, !n.updating else { return }
                self?.send { TwilaNative.changeBool(id, on) }
            }
            node = n
        case "Skeleton":
            node = Node(id, kind, TwilaSkeleton(), nil)
        case "Video":
            node = Node(id, kind, TwilaVideo(owner: controller), nil)
        case "Lottie":
            node = Node(id, kind, TwilaLottie(), nil)
        case "Map":
            let m = TwilaMap()
            m.moved = { [weak self] c in
                self?.send { TwilaNative.nativeEvent(id, "move", "[\(c.latitude),\(c.longitude)]") }
            }
            m.picked = { [weak self] i in
                self?.send { TwilaNative.nativeEvent(id, "pick", "[\(i)]") }
            }
            node = Node(id, kind, m, nil)
        case "WebView":
            let w = TwilaWebView(frame: .zero, configuration: WKWebViewConfiguration())
            w.isOpaque = false
            w.backgroundColor = Palette.bg
            w.allowsBackForwardNavigationGestures = true
            node = Node(id, kind, w, nil)
        case "Stepper":
            let st = TwilaStepper()
            let n = Node(id, kind, st, nil)
            st.stepper.addAction(UIAction { [weak self, weak n] _ in
                guard let n, !n.updating else { return }
                self?.send { TwilaNative.changeNumber(id, st.stepper.value) }
            }, for: .valueChanged)
            node = n
        case "Slider":
            let s = UISlider()
            s.minimumTrackTintColor = Palette.primary
            let n = Node(id, kind, s, nil)
            s.addAction(UIAction { [weak self, weak n] _ in
                guard let n, !n.updating else { return }
                self?.send { TwilaNative.changeNumber(id, Double(s.value)) }
            }, for: .valueChanged)
            node = n
        case "Progress":
            node = Node(id, kind, TwilaProgress(), nil)
        // ADR-042: the runtime worked out what they draw.
        case "Chart":
            let c = TwilaChart()
            c.picked = { [weak self] i in self?.send { TwilaNative.changeNumber(id, Double(i)) } }
            node = Node(id, kind, c, nil)
        case "QRCode":
            node = Node(id, kind, TwilaQR(), nil)
        case "Path":
            node = Node(id, kind, TwilaPath(), nil)
        case "CameraView":
            node = Node(id, kind, TwilaCamera(), nil)
        case "Spinner":
            let row = UIView()
            let spin = UIActivityIndicatorView(style: .medium)
            spin.startAnimating()
            spin.frame = CGRect(x: 16, y: 16, width: 20, height: 20)
            row.addSubview(spin)
            let l = label(color: Palette.muted)
            row.addSubview(l)
            node = Node(id, kind, row, nil)
            node.message = l
        case "Image":
            let v = TwilaImage(frame: .zero)
            rounded(v, fill: Palette.surface)
            node = Node(id, kind, v, nil)
        case "Picker", "DatePicker", "Menu":
            let b = LabelButton(centered: kind == "Menu")
            rounded(b, fill: kind == "Menu" ? Palette.surface : Palette.field, line: Palette.line)
            let n = Node(id, kind, b, nil)
            b.addAction(UIAction { [weak self, weak n] _ in
                guard let self, let n else { return }
                switch kind {
                case "Picker": self.pick(n)
                case "DatePicker": self.pickDate(n)
                default: self.menu(n)
                }
            }, for: .touchUpInside)
            node = n
        case "Tabs":
            // The system tab bar controller: it places and draws the bar
            // as the platform does (Liquid Glass on iOS 26). Each tab's
            // content is in a page of its own.
            let tc = UITabBarController()
            tc.tabBar.tintColor = Palette.primary
            tc.view.backgroundColor = .clear
            let n = Node(id, kind, tc.view, nil)
            n.tabs = tc
            let handler = TabBarHandler { [weak self, weak n] i in
                guard let self, let n else { return }
                n.selected = i
                self.tabBar(n)
                // With `stacks: true`, the runtime shows that tab's stack.
                self.send { TwilaNative.tabShown(n.id, i) }
                self.settleStack()
                // `Tabs(selection: $tab)` hears of it.
                if n.props["selection"] != nil { self.send { TwilaNative.changeNumber(n.id, Double(i)) } }
            } again: { [weak self, weak n] in
                // The tab showing, tapped again: with `stacks: true` and a
                // screen pushed inside it, back to its first screen (true);
                // else it scrolls to the top.
                guard let self, let n, n === self.stackTabs(),
                      self.stack.contains(where: { self.nodes[$0].flatMap { self.tabOf($0) } == n.selected })
                else { return false }
                self.send { TwilaNative.tabAgain(n.id) }
                return true
            }
            tc.delegate = handler
            n.barHandler = handler
            if let c = controller {
                c.addChild(tc)
                tc.didMove(toParent: c)
            }
            node = n
        case "Sheet":
            let box = TwilaBox()
            box.backgroundColor = Palette.bg
            node = Node(id, kind, box, box)
        case "Alert":
            node = Node(id, kind, UIView(), nil)
        case "Bar":
            // `Screen(leading:, trailing:)`: buttons in the screen's bar.
            let box = TwilaBox()
            node = Node(id, kind, box, box)
        case "Confirm":
            // Shown as an alert; its buttons only say what the alert offers.
            let box = UIView()
            box.isHidden = true
            node = Node(id, kind, box, box)
        case "Divider":
            let v = UIView()
            v.backgroundColor = Palette.line
            node = Node(id, kind, v, nil)
        case "Spacer":
            node = Node(id, kind, UIView(), nil)
        case "Screen":
            let frame = ScreenView()
            frame.backgroundColor = Palette.bg
            let scroll = UIScrollView()
            scroll.alwaysBounceVertical = true
            scroll.keyboardDismissMode = .interactive
            // The layout keeps room for a bar over the screen (a floating
            // tab bar); the scroll view adds none of its own.
            scroll.contentInsetAdjustmentBehavior = .never
            let content = TwilaBox()
            scroll.addSubview(content)
            frame.addSubview(scroll)
            frame.back = { [weak self] in self?.goBack() }
            frame.scroll = scroll
            frame.scrolls = { [weak self] in self?.statusBar() }
            node = Node(id, kind, frame, content)
            node.scroll = scroll
        // `toast("Saved")`: a dark pill near the bottom that fades in;
        // VoiceOver reads it out.
        // `Share.image { ... }` (ADR-044): laid out off the screen, drawn
        // into a picture, never seen, touched or read aloud.
        case "Snapshot":
            let box = TwilaBox()
            box.isUserInteractionEnabled = false
            box.accessibilityElementsHidden = true
            node = Node(id, kind, box, box)
        case "Toast":
            let l = label(15, color: Palette.bg)
            l.textAlignment = .center
            rounded(l, fill: Palette.ink.withAlphaComponent(0.92), radius: 14)
            l.isUserInteractionEnabled = false
            l.alpha = 0
            UIView.animate(withDuration: 0.2) { l.alpha = 1 }
            node = Node(id, kind, l, nil)
        case "Banner":
            let box = TwilaBox()
            rounded(box, fill: Palette.infoBg)
            let msg = label()
            box.addSubview(msg)
            node = Node(id, kind, box, box)
            node.message = msg
        case "Scroll":
            let frame = UIView()
            let scroll = UIScrollView()
            let content = TwilaBox()
            scroll.addSubview(content)
            frame.addSubview(scroll)
            node = Node(id, kind, frame, content)
            node.scroll = scroll
        case "List":
            node = Node(id, kind, TwilaList(list: id, renderer: self), nil)
        case "Canvas":
            // The game's view goes in once its `game` prop is known.
            node = Node(id, kind, TwilaCanvasBox(), nil)
        case "Cell":
            let box = TwilaBox()
            box.addGestureRecognizer(TapRecognizer { [weak self] in self?.send { TwilaNative.tap(id) } })
            node = Node(id, kind, box, box)
        case _ where kind.hasPrefix("+"):
            // The app's native view, or a note that this host lacks it
            // (the dev host doesn't have the app's own native code).
            let box = TwilaBox()
            box.clipsToBounds = true
            let n = Node(id, kind, box, nil)
            if let (v, props) = TwilaBridge.make(kind, node: id) {
                v.frame = box.bounds
                v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                box.addSubview(v)
                n.native = props
            } else {
                let l = label(13, color: Palette.muted)
                l.text = "\(kind.dropFirst()): native view (not in this host)"
                l.textAlignment = .center
                l.frame = box.bounds
                l.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                rounded(box, fill: Palette.surface, line: Palette.line)
                box.addSubview(l)
            }
            node = n
        default:
            let box = TwilaBox()
            node = Node(id, kind, box, box)
        }
        nodes[id] = node
        // A new tree starts left to right, until its `App` says otherwise.
        if kind == "App" { direction(false) }
    }

    /// Views made from now on, and the window's, run this way.
    private func direction(_ rtl: Bool) {
        self.rtl = rtl
        let attr: UISemanticContentAttribute = rtl ? .forceRightToLeft : .forceLeftToRight
        UIView.appearance().semanticContentAttribute = attr
        UINavigationBar.appearance().semanticContentAttribute = attr
        UITabBar.appearance().semanticContentAttribute = attr
        host.semanticContentAttribute = attr
        controller?.view.semanticContentAttribute = attr
    }

    /// What VoiceOver says for it: `says:`, `hint:`, `role:`. A container
    /// that `says:` something or is tapped as a whole is one element.
    private func accessibility(_ n: Node) {
        let v: UIView = (n.view as? TwilaField)?.field ?? n.view
        let says = n.props["says"] as? String
        let role = (n.props["role"] as? Tok)?.name
        let tappable = (n.props["gestures"] as? String)?.split(separator: " ").contains("tap") == true
        if role == "decoration" {
            v.isAccessibilityElement = false
            v.accessibilityElementsHidden = true
            return
        }
        v.accessibilityElementsHidden = false
        // A chart reads its own values; a ring its label and how far.
        if let c = v as? TwilaChart {
            c.says = says
            c.hint = n.props["hint"] as? String
            return
        }
        if let p = v as? TwilaProgress { p.says = says }
        if let box = v as? TwilaBox {
            box.says = says
            box.combined = says != nil || tappable
            box.isButton = tappable
        } else if let says {
            v.isAccessibilityElement = true
            v.accessibilityLabel = says
        }
        // A field's error is read after its name, then the hint.
        let hints = [n.props["error"] as? String, n.props["hint"] as? String].compactMap { $0 }.filter { !$0.isEmpty }
        v.accessibilityHint = hints.isEmpty ? nil : hints.joined(separator: ". ")
        var traits = v.accessibilityTraits.subtracting([.header, .link, .image])
        let style = (n.props["style"] as? Tok)?.name
        if role == "header" || (n.kind == "Text" && (style == "title" || style == "headline")) {
            traits.insert(.header)
        }
        switch role {
        case "button": traits.insert(.button)
        case "link": traits.insert(.link)
        case "image": traits.insert(.image)
        default: break
        }
        if n.kind == "Link" { traits.insert(.link) }
        if n.kind == "Image" || n.kind == "QRCode" { traits.insert(.image) }
        v.accessibilityTraits = traits
    }

    /// A view's own background: its color, rounded by `radius`, with a
    /// `border` line.
    private func box(_ n: Node) {
        // A field's look is its box's, not the error under it.
        let view: UIView = (n.view as? TwilaField)?.field ?? n.view
        let r = n.props["radius"] as? Double
        // An image shows its surface until its picture comes, then only
        // the picture (a logo's clear parts stay clear).
        if let img = view as? TwilaImage {
            img.placeholder = n.props["background"] == nil
        }
        view.backgroundColor = color(n.props["background"])
            ?? ((view as? TwilaImage)?.image == nil && n.kind == "Image" ? Palette.surface : nil)
            ?? (view is TwilaCamera ? .black : nil)
        // `gradient(...)`: a view under the children, as big as the view.
        let old = view.subviews.first { $0.accessibilityIdentifier == "twila.gradient" } as? GradientView
        if let (toward, cols) = gradient(n.props["background"]) {
            let g = old ?? GradientView(frame: view.bounds)
            let layer = g.layer as! CAGradientLayer
            layer.colors = cols.map(\.cgColor)
            let x: CGFloat = toward.hasSuffix("eading") ? 0 : toward.hasSuffix("railing") ? 1 : 0.5
            let y: CGFloat = toward.hasPrefix("top") ? 0 : toward.hasPrefix("bottom") ? 1 : 0.5
            layer.startPoint = CGPoint(x: 1 - x, y: 1 - y)
            layer.endPoint = CGPoint(x: x, y: y)
            g.layer.cornerRadius = CGFloat(r ?? 0)
            if old == nil { view.insertSubview(g, at: 0) }
        } else {
            old?.removeFromSuperview()
        }
        // `.material`: what's behind shows through, blurred.
        let frost = view.subviews.first { $0.accessibilityIdentifier == "twila.material" }
        if (n.props["background"] as? Tok)?.name == "material" {
            if frost == nil {
                let fx = UIVisualEffectView(effect: UIBlurEffect(style: .systemThinMaterial))
                fx.accessibilityIdentifier = "twila.material"
                fx.isUserInteractionEnabled = false
                fx.frame = view.bounds
                fx.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                view.insertSubview(fx, at: 0)
            }
            // It cuts its own corners: a box with a shadow doesn't.
            let fx = view.subviews.first { $0.accessibilityIdentifier == "twila.material" }
            fx?.layer.cornerRadius = CGFloat(r ?? 0)
            fx?.clipsToBounds = r != nil
        } else {
            frost?.removeFromSuperview()
        }
        view.layer.cornerRadius = CGFloat(r ?? 0)
        // `shadow:` falls outside the box, so nothing cuts it there. A
        // rounded picture keeps its corners and casts none.
        let depth = CGFloat((n.props["shadow"] as? Double) ?? 0)
        let picture = view is TwilaImage
        let casts = depth > 0 && !(picture && r != nil)
        view.clipsToBounds = casts ? false : picture || r != nil
        view.layer.shadowColor = UIColor.black.cgColor
        view.layer.shadowOpacity = casts ? 0.15 : 0
        view.layer.shadowOffset = CGSize(width: 0, height: depth)
        view.layer.shadowRadius = depth * 1.5
        let line = color(n.props["border"])
        let dashed = line != nil && n.props["dashed"] as? Bool == true
        view.layer.borderWidth = line == nil || dashed ? 0 : 1
        view.layer.borderColor = line?.cgColor
        // `dashed: true`: the border in dashes, as big as the box.
        let dashes = view.subviews.first { $0.accessibilityIdentifier == "twila.dashes" } as? DashView
        if dashed {
            let d = dashes ?? DashView(frame: view.bounds)
            d.line.strokeColor = line?.cgColor
            d.corner = CGFloat(r ?? 0)
            if dashes == nil { view.insertSubview(d, at: 0) }
        } else {
            dashes?.removeFromSuperview()
        }
    }

    private func set(_ n: Node, _ name: String, _ value: Any?) {
        if let value { n.props[name] = value } else { n.props[name] = nil }
        let v = n.view
        if ["says", "hint", "role", "gestures", "style", "error"].contains(name) { accessibility(n) }
        switch name {
        case "says", "hint", "role": return
        case "rtl" where n.kind == "App":
            direction(value as? Bool ?? false)
            n.view.semanticContentAttribute = rtl ? .forceRightToLeft : .forceLeftToRight
            return
        case "background", "radius", "border", "shadow", "dashed":
            box(n)
            return
        case "padding":
            // Containers place children inside their padding already; a
            // text draws inset by it.
            if n.kind == "List", !changedLists.contains(n.id) { changedLists.append(n.id) }
            if let l = v as? UILabel, n.slot == nil {
                let p = CGFloat((value as? Double) ?? 0)
                (l as? InsetLabel)?.inset = p
            }
            return
        case "gap", "grow", "width", "height", "align", "justify", "transition", "shared",
             "minWidth", "maxWidth", "minHeight", "maxHeight", "aspectRatio", "place", "wrap":
            return
        // Animatable: inside `animate { }` they move there.
        case "opacity":
            v.alpha = Self.opacity(n)
            return
        case "scale", "rotation", "offset":
            v.transform = Self.transform(n)
            return
        case "gestures":
            listen(n, (value as? String ?? "").split(separator: " ").map(String.init))
            return
        default:
            break
        }
        if let native = n.native {
            native.set(name, value)
            return
        }
        switch n.kind {
        case "Canvas":
            if name == "game", let g = value as? Double, !v.subviews.contains(where: { $0 is TwilaCanvasView }) {
                let c = TwilaCanvasView(game: UInt32(g))
                c.frame = v.bounds
                c.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                c.send = { [weak self] call in self?.send(call) }
                v.addSubview(c)
            }
            if name == "fill", let box = v as? TwilaCanvasBox {
                box.bleeds = value as? Bool == true
                statusBar()
            }
        case "Text", "Badge", "Link":
            let t = v as! UILabel
            switch name {
            case "value": t.text = value as? String ?? ""
            case "to": n.link = (value as? String).flatMap { URL(string: $0) }
            // `lines:`: at most that many, the last cut short.
            case "lines":
                t.numberOfLines = (value as? Double).map { max(0, Int($0)) } ?? 0
                t.lineBreakMode = t.numberOfLines > 0 ? .byTruncatingTail : .byWordWrapping
            case "style", "color", "fontSize", "fontWeight", "italic", "fontFamily": textStyle(n)
            case "strike", "tracking": marks(n)
            default: break
            }
            if name == "value", n.props["strike"] as? Bool == true || n.props["tracking"] is Double { marks(n) }
            // A link is underlined, whatever the theme's colors.
            if n.kind == "Link", ["value", "style", "color", "fontSize", "fontWeight", "italic", "fontFamily"].contains(name) {
                t.attributedText = NSAttributedString(string: t.text ?? "", attributes: [
                    .underlineStyle: NSUnderlineStyle.single.rawValue,
                    .font: t.font as Any, .foregroundColor: t.textColor as Any,
                ])
            }
            if ["value", "markdown", "style", "color", "fontSize", "fontWeight", "italic", "fontFamily"].contains(name),
               n.props["markdown"] as? Bool == true { rich(n) }
            // A `RichText` paragraph's styled and linked words (ADR-040).
            if ["value", "runs", "style", "color", "fontSize", "fontWeight", "italic", "fontFamily"].contains(name),
               n.props["runs"] is String { runs(n) }
            if name == "runs", value == nil {
                t.text = n.props["value"] as? String ?? ""
                n.links = []
            }
        case "Icon":
            let i = v as! UIImageView
            switch name {
            case "name": i.image = UIImage(systemName: value as? String ?? "") ?? UIImage(systemName: "questionmark.diamond")
            case "color": i.tintColor = color(value) ?? Palette.ink
            default: break
            }
        case "Button":
            let b = v as! UIButton
            switch name {
            case "label": b.setTitle(value as? String ?? "", for: .normal)
            case "enabled":
                b.isEnabled = value as? Bool != false
                b.alpha = value as? Bool == false ? 0.45 : 1
            case "style":
                switch (value as? Tok)?.name {
                case "primary": rounded(b, fill: Palette.primary); b.setTitleColor(Palette.onPrimary, for: .normal)
                case "destructive": rounded(b, fill: Palette.danger); b.setTitleColor(Palette.onPrimary, for: .normal)
                case "plain": rounded(b, fill: nil); b.setTitleColor(Palette.primary, for: .normal)
                default: rounded(b, fill: Palette.surface, line: Palette.line); b.setTitleColor(Palette.ink, for: .normal)
                }
                // `color:` wins over the style's text color.
                if let c = color(n.props["color"]) { b.setTitleColor(c, for: .normal) }
            case "color":
                if let c = color(value) { b.setTitleColor(c, for: .normal) }
            default: break
            }
        case "TextField":
            let box = v as! TwilaField
            let f = box.field
            switch name {
            case "error":
                let e = value as? String ?? ""
                let was = box.message.text ?? ""
                box.message.text = e
                box.message.isHidden = e.isEmpty
                f.layer.borderColor = (e.isEmpty ? Palette.line : Palette.danger).cgColor
                box.setNeedsLayout()
                // Said once when it appears, while the person is in the field.
                if !e.isEmpty, e != was, f.isFirstResponder {
                    UIAccessibility.post(notification: .announcement, argument: e)
                }
            case "autofill":
                f.textContentType = contentType((value as? Tok)?.name)
            case "submits": break
            case "placeholder":
                f.attributedPlaceholder = NSAttributedString(
                    string: value as? String ?? "", attributes: [.foregroundColor: Palette.muted])
            case "text":
                let s = value as? String ?? ""
                if f.text != s {
                    n.updating = true
                    f.text = s
                    n.updating = false
                }
            case "secure": f.isSecureTextEntry = value as? Bool == true
            case "keyboard":
                switch (value as? Tok)?.name {
                case "number": f.keyboardType = .numberPad
                case "decimal": f.keyboardType = .decimalPad
                case "phone": f.keyboardType = .phonePad
                case "email":
                    f.keyboardType = .emailAddress
                    f.autocapitalizationType = .none
                    f.autocorrectionType = .no
                default: f.keyboardType = .default
                }
                f.reloadInputViews()
            default: break
            }
        case "TextArea":
            let t = v as! TwilaTextArea
            if name == "text", let s = value as? String, t.text != s {
                n.updating = true
                t.text = s
                n.updating = false
            }
            if name == "placeholder" { t.placeholder = value as? String ?? "" }
        case "Checkbox", "Toggle":
            let c = v as! TwilaCheck
            switch name {
            case "checked", "on":
                n.updating = true
                c.on = value as? Bool == true
                n.updating = false
            case "label": c.label.text = value as? String ?? ""
            default: break
            }
        case "Slider":
            let s = v as! UISlider
            n.updating = true
            switch name {
            case "value": s.value = Float((value as? Double) ?? 0)
            case "min": s.minimumValue = Float((value as? Double) ?? 0)
            case "max": s.maximumValue = Float((value as? Double) ?? 1)
            case "color": s.minimumTrackTintColor = color(value) ?? Palette.primary
            default: break
            }
            n.updating = false
        case "Video":
            let video = v as! TwilaVideo
            switch name {
            case "source": video.source = value as? String
            case "autoplay": video.autoplay = value as? Bool == true
            case "loops": video.loops = value as? Bool == true
            default: break
            }
        case "Lottie":
            let l = v as! TwilaLottie
            switch name {
            case "source": l.source = value as? String
            case "loops": l.loops = value as? Bool == true
            case "playing": l.playing = value as? Bool ?? true
            default: break
            }
        case "Map":
            let m = v as! TwilaMap
            switch name {
            case "latitude": m.latitude = (value as? Double) ?? 0
            case "longitude": m.longitude = (value as? Double) ?? 0
            case "zoom": m.zoom = (value as? Double) ?? 14
            case "pins": m.pins = (value as? String) ?? ""
            case "route": m.route = (value as? String) ?? ""
            case "picks": m.picks = value as? Bool == true
            default: break
            }
        case "WebView":
            // Only web pages: not files on the phone, not other schemes.
            guard let w = v as? TwilaWebView else { break }
            // `headers:` go with every page it opens on the url's own site
            // (a YouTube embed needs a `Referer`). They come before `url`.
            if name == "headers" { w.headers = TwilaWebView.headers(value as? String) }
            if name == "url", let s = value as? String, let url = URL(string: s),
               ["http", "https"].contains(url.scheme?.lowercased() ?? ""),
               w.url?.absoluteString != s {
                w.site = TwilaWebView.origin(url)
                w.load(w.withHeaders(URLRequest(url: url)))
            }
        case "Skeleton":
            if name == "lines" { (v as! TwilaSkeleton).lines = max(1, Int((value as? Double) ?? 1)) }
        case "Stepper":
            let s = (v as! TwilaStepper).stepper
            n.updating = true
            switch name {
            case "label": (v as! TwilaStepper).label.text = value as? String ?? ""
            case "min": s.minimumValue = (value as? Double) ?? 0
            case "max": s.maximumValue = (value as? Double) ?? 100
            case "step": s.stepValue = max(1, (value as? Double) ?? 1)
            case "value": s.value = (value as? Double) ?? 0
            default: break
            }
            n.updating = false
        case "Progress":
            let p = v as! TwilaProgress
            switch name {
            case "value": p.value = (value as? Double) ?? 0
            case "style": p.ring = (value as? Tok)?.name == "ring"
            case "label": p.label = value as? String
            case "color": p.tint = color(value) ?? Palette.primary
            default: break
            }
        case "Chart":
            let c = v as! TwilaChart
            let lines = { (value as? String).map { $0.isEmpty ? [] : $0.components(separatedBy: "\n") } ?? [] }
            switch name {
            case "values": c.values = lines().map { Double($0) ?? 0 }
            case "heights": c.heights = lines().map { Double($0) ?? 0 }
            case "labels": c.labels = lines()
            case "style": c.style = (value as? Tok)?.name ?? "bar"
            case "selection": c.selection = Int((value as? Double) ?? -1)
            case "selects": c.selects = value as? Bool == true
            case "color": c.tint = color(value) ?? Palette.primary
            default: break
            }
        case "QRCode":
            let q = v as! TwilaQR
            switch name {
            case "modules": q.modules = value as? String ?? ""
            case "color": q.tint = color(value) ?? .black
            default: break
            }
        case "CameraView":
            if name == "front" { (v as! TwilaCamera).front = value as? Bool == true }
        case "Path":
            let p = v as! TwilaPath
            switch name {
            case "d": p.d = value as? String ?? ""
            case "thickness": p.shape.lineWidth = CGFloat((value as? Double) ?? 2)
            case "color": p.tint = color(value) ?? Palette.ink
            case "fill": p.inside = color(value)
            default: break
            }
        case "List":
            switch name {
            case "at": (v as! TwilaList).at = (value as? Double).map { Int($0) }
            case "count", "head", "sections", "columns": if !changedLists.contains(n.id) { changedLists.append(n.id) }
            case "anchor": (v as! TwilaList).bottom = (value as? Tok)?.name == "bottom"
            case "refreshable": (v as! TwilaList).refreshable = value as? Bool == true
            case "refreshing": if value as? Bool == false { (v as! TwilaList).refreshed() }
            case "loadsMore": (v as! TwilaList).loadsMore = value as? Bool == true
            case "loadingMore": (v as! TwilaList).loadingMore = value as? Bool == true
            case "swipeable": (v as! TwilaList).swipeable = value as? Bool == true
            default: break
            }
        case "Spinner":
            if name == "label" {
                n.message?.text = value as? String ?? ""
                n.message?.frame = CGRect(x: 44, y: 16, width: 1000, height: 20)
            }
        case "Picker":
            let options = (n.props["options"] as? String)?.components(separatedBy: "\n") ?? []
            let i = Int((n.props["selected"] as? Double) ?? -1)
            if (n.props["style"] as? Tok)?.name == "segmented" {
                segmented(n, options, i)
                return
            }
            n.segments?.removeFromSuperview()
            n.segments = nil
            (v as! LabelButton).label.isHidden = false
            let choice = i >= 0 && i < options.count ? options[i] : "Choose"
            (v as! LabelButton).label.text = "\(n.props["label"] as? String ?? ""): \(choice) ▾"
        case "DatePicker":
            let date = Date(timeIntervalSince1970: (n.props["date"] as? Double) ?? 0)
            let shows = (n.props["shows"] as? Tok)?.name ?? "date"
            let text = DateFormatter.localizedString(
                from: date,
                dateStyle: shows == "time" ? .none : .medium,
                timeStyle: shows == "date" ? .none : .short)
            (v as! LabelButton).label.text = "\(n.props["label"] as? String ?? ""): \(text)"
        case "Menu":
            if name == "label" { (v as! LabelButton).label.text = "\(value as? String ?? "") ▾" }
        case "Image":
            let im = v as! TwilaImage
            switch name {
            case "source": if let s = value as? String { loadImage(n, s) }
            case "fit":
                switch (value as? Tok)?.name {
                case "contain": im.contentMode = .scaleAspectFit
                case "fill": im.contentMode = .scaleToFill
                default: im.contentMode = .scaleAspectFill
                }
            case "description":
                // No description: decoration, which screen readers skip.
                im.isAccessibilityElement = value is String
                im.accessibilityLabel = value as? String
            default: break
            }
        case "Sheet":
            if name == "isPresented" { showSheet(n, value as? Bool == true) }
        case "Alert":
            if name == "isPresented" { showAlert(n, value as? Bool == true) }
        case "Tab":
            if name == "title" || name == "icon" || name == "badge", let t = tabsAbove(n.id) { tabBar(t) }
        case "Tabs":
            if name == "selection", let i = value as? Double {
                n.selected = Int(i)
                tabBar(n)
            }
        case "Screen":
            switch name {
            case "title":
                (n.view as? ScreenView)?.title = value as? String ?? ""
                if let t = tabsAbove(n.id) { tabBar(t) }
            case "subtitle":
                (n.view as? ScreenView)?.subtitle = value as? String
            case "bar":
                (n.view as? ScreenView)?.barStyle = (value as? Tok)?.name ?? "standard"
            case "search":
                let screen = n.view as! ScreenView
                if value == nil {
                    screen.search?.removeFromSuperview()
                    screen.search = nil
                } else {
                    let bar = screen.search ?? searchBar(n)
                    if bar.text != value as? String {
                        n.updating = true
                        bar.text = value as? String
                        n.updating = false
                    }
                }
                screen.setNeedsLayout()
            default: break
            }
        case "Toast":
            if name == "message", let text = value as? String {
                (v as? UILabel)?.text = text
                UIAccessibility.post(notification: .announcement, argument: text)
            }
        case "Banner":
            switch name {
            case "message": n.message?.text = value as? String ?? ""
            case "kind":
                let (bg, fg): (UIColor, UIColor)
                switch (value as? Tok)?.name {
                case "error": (bg, fg) = (Palette.errorBg, Palette.danger)
                case "success": (bg, fg) = (Palette.successBg, Palette.success)
                case "warning": (bg, fg) = (Palette.warnBg, Palette.warn)
                default: (bg, fg) = (Palette.infoBg, Palette.ink)
                }
                v.backgroundColor = bg
                n.message?.textColor = fg
            default: break
            }
            announce(n)
        default:
            break
        }
    }

    /// An error or warning `Banner` that shows or changes is read out by
    /// VoiceOver at once: it may be why the person's tap did nothing.
    private var announcing: String?
    private func announce(_ n: Node) {
        guard UIAccessibility.isVoiceOverRunning,
              let kind = (n.props["kind"] as? Tok)?.name, kind == "error" || kind == "warning",
              let text = n.props["message"] as? String, !text.isEmpty, announcing != text
        else { return }
        announcing = text
        DispatchQueue.main.async { [weak self] in
            UIAccessibility.post(notification: .announcement, argument: text)
            self?.announcing = nil
        }
    }

    /// A text's look from all its props, as the layout measured it.
    private func textStyle(_ n: Node) {
        let t = n.view as! UILabel
        let style = (n.props["style"] as? Tok)?.name
        let (builtSize, builtBold, builtColor) = builtin(style)
        let size = (n.props["fontSize"] as? Double).map { CGFloat($0) } ?? builtSize
        let weight = n.props["fontWeight"] as? String
        let bold = weight != nil ? (weight == "bold" || weight == "semibold") : (size >= 18 && builtBold)
        t.font = Fonts.font(n.props["fontFamily"] as? String ?? "", size: size * Palette.textScale,
                            bold: bold, italic: n.props["italic"] as? Bool == true)
        t.textColor = color(n.props["color"]) ?? color(n.props["style"]) ?? builtColor
    }

    /// `Text(strike:, tracking:)`: its words struck through, with extra
    /// room after each letter.
    private func marks(_ n: Node) {
        let t = n.view as! UILabel
        var a: [NSAttributedString.Key: Any] = [:]
        if n.props["strike"] as? Bool == true { a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        if let k = n.props["tracking"] as? Double, k != 0 { a[.kern] = k }
        t.attributedText = NSAttributedString(string: t.text ?? "", attributes: a)
    }

    /// `Text(markdown: true)`: **bold**, *italic*, ~~struck~~, `code` and
    /// [links](url), in the label's own font and color. A tap opens the
    /// first link.
    private func rich(_ n: Node) {
        let t = n.view as! UILabel
        let base = t.font ?? kfont(16)
        let out = NSMutableAttributedString()
        var bold = false, italic = false, strike = false, code = false
        var link: URL?
        func add(_ text: String) {
            var font = base
            var traits: UIFontDescriptor.SymbolicTraits = []
            if bold { traits.insert(.traitBold) }
            if italic { traits.insert(.traitItalic) }
            if !traits.isEmpty, let d = base.fontDescriptor.withSymbolicTraits(
                base.fontDescriptor.symbolicTraits.union(traits)) {
                font = UIFont(descriptor: d, size: base.pointSize)
            }
            if code { font = UIFont.monospacedSystemFont(ofSize: base.pointSize * 0.92, weight: .regular) }
            var a: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: t.textColor ?? Palette.ink]
            if strike { a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
            if link != nil {
                a[.foregroundColor] = Palette.primary
                a[.underlineStyle] = NSUnderlineStyle.single.rawValue
            }
            out.append(NSAttributedString(string: text, attributes: a))
        }
        var rest = Substring(n.props["value"] as? String ?? "")
        var first: URL?
        var word = ""
        func flush() { if !word.isEmpty { add(word); word = "" } }
        while let c = rest.first {
            if c == "[", let close = rest.range(of: "]("), let end = rest[close.upperBound...].firstIndex(of: ")") {
                flush()
                link = URL(string: String(rest[close.upperBound..<end]))
                first = first ?? link
                add(String(rest[rest.index(after: rest.startIndex)..<close.lowerBound]))
                link = nil
                rest = rest[rest.index(after: end)...]
                continue
            }
            if rest.hasPrefix("**") { flush(); bold.toggle(); rest = rest.dropFirst(2); continue }
            if rest.hasPrefix("~~") { flush(); strike.toggle(); rest = rest.dropFirst(2); continue }
            if c == "*" { flush(); italic.toggle(); rest = rest.dropFirst(); continue }
            if c == "`" { flush(); code.toggle(); rest = rest.dropFirst(); continue }
            word.append(c)
            rest = rest.dropFirst()
        }
        flush()
        t.attributedText = out
        n.link = first
        t.isUserInteractionEnabled = first != nil || t.isUserInteractionEnabled
        if first != nil, !(t.gestureRecognizers ?? []).contains(where: { $0.name == "twila.link" }) {
            let g = TapRecognizer { [weak n] in
                if let url = n?.link { UIApplication.shared.open(url) }
            }
            g.name = "twila.link"
            t.addGestureRecognizer(g)
        }
    }

    /// A `RichText` paragraph (ADR-040): its `runs`, each bold, italic,
    /// underlined, struck, code or a link, in the label's own font and
    /// color. A tap on a link tells Rust, which runs the app's `open:` or
    /// opens it on the phone.
    private func runs(_ n: Node) {
        let t = n.view as! UILabel
        guard let s = n.props["runs"] as? String, let data = s.data(using: .utf8),
              let list = (try? JSONSerialization.jsonObject(with: data)) as? [[String: Any]]
        else { return }
        // The paragraph's own font and color, not the last run's.
        textStyle(n)
        let base = t.font ?? kfont(16)
        let ink = t.textColor ?? Palette.ink
        let out = NSMutableAttributedString()
        var links: [(NSRange, String)] = []
        for r in list {
            let text = r["t"] as? String ?? ""
            let on = { (k: String) in r[k] as? Bool == true }
            var font = base
            var traits: UIFontDescriptor.SymbolicTraits = []
            if on("b") { traits.insert(.traitBold) }
            if on("i") { traits.insert(.traitItalic) }
            if !traits.isEmpty, let d = base.fontDescriptor.withSymbolicTraits(
                base.fontDescriptor.symbolicTraits.union(traits)) {
                font = UIFont(descriptor: d, size: base.pointSize)
            }
            if on("c") { font = UIFont.monospacedSystemFont(ofSize: base.pointSize * 0.92, weight: .regular) }
            var a: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: ink]
            if on("u") { a[.underlineStyle] = NSUnderlineStyle.single.rawValue }
            if on("s") { a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
            if let href = r["a"] as? String {
                a[.foregroundColor] = Palette.primary
                a[.underlineStyle] = NSUnderlineStyle.single.rawValue
                links.append((NSRange(location: out.length, length: (text as NSString).length), href))
            }
            out.append(NSAttributedString(string: text, attributes: a))
        }
        t.attributedText = out
        n.links = links
        let id = n.id
        // VoiceOver: each link is an action on the paragraph.
        t.accessibilityCustomActions = links.map { range, href in
            UIAccessibilityCustomAction(name: (out.string as NSString).substring(with: range)) { [weak self] _ in
                self?.openLink(id, href)
                return true
            }
        }
        guard !links.isEmpty else { return }
        t.isUserInteractionEnabled = true
        if !(t.gestureRecognizers ?? []).contains(where: { $0.name == "twila.links" }) {
            let g = recognize(UITapGestureRecognizer.self) { [weak self, weak n, weak t] g in
                guard let self, let n, let t, let href = Self.link(in: t, n.links, at: g.location(in: t))
                else { return }
                self.openLink(n.id, href)
            }
            g.name = "twila.links"
            g.cancelsTouchesInView = false
            t.addGestureRecognizer(g)
        }
    }

    private func openLink(_ id: Int, _ href: String) {
        let json = (try? JSONSerialization.data(withJSONObject: [href]))
            .flatMap { String(data: $0, encoding: .utf8) } ?? "[]"
        send { TwilaNative.nativeEvent(id, "open", json) }
    }

    /// The link under `point` in label `t`, laid out as UILabel does:
    /// wrapped to its width and centred in its height.
    private static func link(in t: UILabel, _ links: [(NSRange, String)], at point: CGPoint) -> String? {
        guard let text = t.attributedText, !links.isEmpty else { return nil }
        let storage = NSTextStorage(attributedString: text)
        let manager = NSLayoutManager()
        let container = NSTextContainer(size: CGSize(width: t.bounds.width, height: .greatestFiniteMagnitude))
        container.lineFragmentPadding = 0
        container.maximumNumberOfLines = t.numberOfLines
        container.lineBreakMode = t.lineBreakMode
        manager.addTextContainer(container)
        storage.addLayoutManager(manager)
        let used = manager.usedRect(for: container)
        let p = CGPoint(x: point.x, y: point.y - max(0, (t.bounds.height - used.height) / 2))
        let glyph = manager.glyphIndex(for: p, in: container)
        // A tap past the end of a line isn't on its last word.
        let box = manager.boundingRect(forGlyphRange: NSRange(location: glyph, length: 1), in: container)
        guard box.insetBy(dx: -6, dy: -6).contains(p) else { return nil }
        let i = manager.characterIndexForGlyph(at: glyph)
        return links.first { NSLocationInRange(i, $0.0) }?.1
    }

    private func builtin(_ style: String?) -> (CGFloat, Bool, UIColor) {
        switch style {
        case "display": return (40, true, Palette.ink)
        case "title": return (28, true, Palette.ink)
        case "score": return (24, true, Palette.ink)
        case "headline": return (18, true, Palette.ink)
        case "caption": return (12, false, Palette.muted)
        case "muted": return (16, false, Palette.muted)
        default: return (16, false, Palette.ink)
        }
    }

    /// Views a container draws under its children (a `.material` blur).
    private func decor(_ v: UIView) -> Int {
        v.subviews.prefix { $0.accessibilityIdentifier?.hasPrefix("twila.") == true }.count
    }

    /// `gradient(...)`'s direction and colors: "gradient toward from to".
    func gradient(_ v: Any?) -> (String, [UIColor])? {
        guard let c = v as? Col, c.hex.hasPrefix("gradient ") else { return nil }
        let w = c.hex.split(separator: " ").map(String.init)
        guard w.count >= 4 else { return nil }
        let cols = w[2...].compactMap { s in
            s.hasPrefix(".") ? color(Tok(name: String(s.dropFirst()))) : UIColor(hex: s)
        }
        return (w[1], cols)
    }

    func color(_ v: Any?) -> UIColor? {
        if let c = v as? Col { return c.hex.hasPrefix("gradient ") ? nil : UIColor(hex: c.hex) }
        if let t = v as? Tok {
            switch t.name {
            case "primary": return Palette.primary
            case "success": return Palette.success
            case "danger", "error": return Palette.danger
            case "warning": return Palette.warn
            case "muted", "secondary": return Palette.muted
            case "surface": return Palette.surface
            case "background": return Palette.bg
            case "line", "border": return Palette.line
            case "text", "ink": return Palette.ink
            case "onPrimary": return Palette.onPrimary
            default: return Palette.named[t.name]
            }
        }
        return nil
    }

    // ------------------------------------------------------------ presented

    private func loadImage(_ n: Node, _ source: String) {
        guard let v = n.view as? TwilaImage, !source.isEmpty, v.source != source else { return }
        v.source = source
        if let image = ImageLoader.cached(source) { return v.show(image, fade: false) }
        v.loading()
        // Decoded at the size it shows, once the layout has given it one.
        v.whenSized { [weak v] px in
            ImageLoader.load(source, maxPixels: px) { image in
                guard let v, v.source == source else { return }
                if let image { v.show(image, fade: true) } else { v.failed() }
            }
        }
    }

    /// A picker's choices in a native action sheet; the runtime gets the index.
    /// `Picker(style: .segmented)`: the choices side by side.
    private func segmented(_ n: Node, _ options: [String], _ selected: Int) {
        let b = n.view as! LabelButton
        let seg: UISegmentedControl
        if let s = n.segments, s.numberOfSegments == options.count,
           (0..<options.count).allSatisfy({ s.titleForSegment(at: $0) == options[$0] }) {
            seg = s
        } else {
            n.segments?.removeFromSuperview()
            seg = UISegmentedControl(items: options)
            seg.translatesAutoresizingMaskIntoConstraints = false
            seg.selectedSegmentTintColor = Palette.surface
            let id = n.id
            seg.addAction(UIAction { [weak self, weak n, weak seg] _ in
                guard let n, let seg, !n.updating else { return }
                self?.send { TwilaNative.changeNumber(id, Double(seg.selectedSegmentIndex)) }
            }, for: .valueChanged)
            b.addSubview(seg)
            NSLayoutConstraint.activate([
                seg.leadingAnchor.constraint(equalTo: b.leadingAnchor),
                seg.trailingAnchor.constraint(equalTo: b.trailingAnchor),
                seg.topAnchor.constraint(equalTo: b.topAnchor),
                seg.bottomAnchor.constraint(equalTo: b.bottomAnchor),
            ])
            n.segments = seg
        }
        // `padding:` is room around the control, as the layout sized it.
        let p = CGFloat((n.props["padding"] as? Double) ?? 0)
        for c in b.constraints where c.firstItem === seg {
            switch c.firstAttribute {
            case .leading, .top: c.constant = p
            case .trailing, .bottom: c.constant = -p
            default: break
            }
        }
        b.label.isHidden = true
        b.backgroundColor = .clear
        b.layer.borderWidth = 0
        n.updating = true
        seg.selectedSegmentIndex = selected >= 0 && selected < options.count ? selected : UISegmentedControl.noSegment
        n.updating = false
    }

    /// `Screen(search: $q)`: a search field under the title.
    private func searchBar(_ n: Node) -> UISearchBar {
        let bar = UISearchBar()
        bar.searchBarStyle = .minimal
        bar.placeholder = "Search"
        let id = n.id
        let delegate = SearchDelegate { [weak self, weak n] text in
            guard let n, !n.updating else { return }
            self?.send { TwilaNative.changeText(id, text) }
        }
        bar.delegate = delegate
        (n.view as! ScreenView).search = bar
        (n.view as! ScreenView).searchDelegate = delegate
        n.view.addSubview(bar)
        return bar
    }

    private func pick(_ n: Node) {
        let options = (n.props["options"] as? String)?.components(separatedBy: "\n") ?? []
        let a = UIAlertController(title: n.props["label"] as? String, message: nil, preferredStyle: .actionSheet)
        for (i, o) in options.enumerated() {
            a.addAction(UIAlertAction(title: o, style: .default) { [weak self] _ in
                self?.send { TwilaNative.changeNumber(n.id, Double(i)) }
            })
        }
        a.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        present(a, from: n.view)
    }

    /// The system's date picker in a sheet. A date alone closes on the
    /// pick; a time (turned on wheels) waits for Done.
    private func pickDate(_ n: Node) {
        let shows = (n.props["shows"] as? Tok)?.name ?? "date"
        let p = UIDatePicker()
        p.datePickerMode = shows == "time" ? .time : shows == "dateAndTime" ? .dateAndTime : .date
        p.preferredDatePickerStyle = shows == "time" ? .wheels : .inline
        p.tintColor = Palette.primary
        p.date = Date(timeIntervalSince1970: (n.props["date"] as? Double) ?? 0)
        let vc = UIViewController()
        vc.view.backgroundColor = Palette.bg
        vc.view.addSubview(p)
        p.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            p.leadingAnchor.constraint(equalTo: vc.view.leadingAnchor, constant: 8),
            p.trailingAnchor.constraint(equalTo: vc.view.trailingAnchor, constant: -8),
            p.topAnchor.constraint(equalTo: vc.view.safeAreaLayoutGuide.topAnchor),
        ])
        p.addAction(UIAction { [weak self, weak vc] _ in
            let secs = p.date.timeIntervalSince1970
            // The runtime doesn't echo a control's own change.
            self?.set(n, "date", secs)
            self?.send { TwilaNative.changeNumber(n.id, secs) }
            if shows == "date" { vc?.dismiss(animated: true) }
        }, for: .valueChanged)
        if shows == "date" {
            vc.sheetPresentationController?.detents = [.medium()]
            present(vc, from: n.view)
            return
        }
        vc.title = n.props["label"] as? String
        vc.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .done, primaryAction: UIAction { [weak vc] _ in vc?.dismiss(animated: true) })
        let nav = UINavigationController(rootViewController: vc)
        nav.sheetPresentationController?.detents = shows == "time" ? [.medium()] : [.large()]
        present(nav, from: n.view)
    }

    /// A menu's buttons, as a native action sheet; picking one taps it.
    private func menu(_ n: Node) {
        let a = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        for child in n.children {
            guard let label = nodes[child]?.props["label"] as? String else { continue }
            a.addAction(UIAlertAction(title: label, style: .default) { [weak self] _ in
                self?.send { TwilaNative.tap(child) }
            })
        }
        a.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        present(a, from: n.view)
    }

    private func present(_ vc: UIViewController, from view: UIView) {
        vc.popoverPresentationController?.sourceView = view
        var top = controller
        while let p = top?.presentedViewController { top = p }
        top?.present(vc, animated: true)
    }

    /// Show tab `index` of the `Tabs` node `id`, as tapping it would
    /// (`twila drive tap "Settings"`).
    func selectTab(_ id: Int, _ index: Int) {
        guard let n = nodes[id], n.kind == "Tabs" else { return }
        n.selected = index
        tabBar(n)
        // As a finger's pick: `Tabs(selection: $tab)` hears of it, and with
        // `stacks: true` the runtime shows that tab's stack.
        send { TwilaNative.tabShown(n.id, index) }
        if n.props["selection"] != nil { send { TwilaNative.changeNumber(n.id, Double(index)) } }
        settleStack()
    }

    /// A tab's label: its `Tab("Home")` title, else the title of the first
    /// `Screen` in it (the tab itself, or one inside a component).
    private func tabTitle(_ id: Int) -> String? {
        guard let n = nodes[id] else { return nil }
        if n.kind == "Tab" || n.kind == "Screen" { return n.props["title"] as? String }
        for c in n.children {
            if let t = tabTitle(c) { return t }
        }
        return nil
    }

    /// The `Tabs` whose bar shows a label from node `id`, if any.
    private func tabsAbove(_ id: Int) -> Node? {
        var at = nodes[id]?.parent ?? 0
        while let p = nodes[at] {
            if p.kind == "Tabs" { return p }
            at = p.parent
        }
        return nil
    }

    /// The tab bar: a page per tab, each with its title and SF Symbol icon
    /// (`Tab("Home", icon: "house")`), and the picked one showing.
    private func tabBar(_ n: Node) {
        guard let tc = n.tabs else { return }
        n.selected = min(max(0, n.selected), max(0, n.children.count - 1))
        let pages = n.children.compactMap { n.tabPages[$0] }
        if tc.viewControllers ?? [] != pages { tc.setViewControllers(pages, animated: false) }
        let tabs = n.children.enumerated().map { i, child in
            (tabTitle(child) ?? "Tab \(i + 1)", nodes[child]?.props["icon"] as? String)
        }
        let key = tabs.map { "\($0.0)\u{1}\($0.1 ?? "")" }
        if key != n.barItems {
            n.barItems = key
            for (i, page) in pages.enumerated() where i < tabs.count {
                page.tabBarItem = UITabBarItem(
                    title: tabs[i].0, image: tabs[i].1.flatMap { UIImage(systemName: $0) }, tag: i)
            }
        }
        // `Tab(badge: "3")`: the red count on its icon.
        for (i, page) in pages.enumerated() where i < n.children.count {
            let badge = nodes[n.children[i]]?.props["badge"] as? String
            if page.tabBarItem.badgeValue != badge { page.tabBarItem.badgeValue = badge }
        }
        if !pages.isEmpty, tc.selectedIndex != n.selected { tc.selectedIndex = n.selected }
        layoutTabs(n)
    }

    private func layoutTabs(_ n: Node) {
        // Not before it has a size: a bar made while the app's first
        // `animate { }` runs would be squeezed to nothing and back, and
        // keeps its labels cut off.
        guard let tc = n.tabs, !n.laidOut.isEmpty else { return }
        // Down to the bottom of the screen: the controller keeps the bar
        // clear of the home indicator (its safe area), as in any app.
        var f = n.laidOut
        if let w = tc.view.window, let sup = tc.view.superview {
            let bottom = sup.convert(CGPoint(x: 0, y: w.bounds.maxY), from: w).y
            f.size.height = max(f.height, bottom - f.minY)
        }
        if tc.view.frame != f {
            tc.view.frame = f
            // The bar finds its own place when the controller is next laid
            // out: look again then. Tabs that come after the app opened
            // (a sign-in) have nothing else to bring this round.
            DispatchQueue.main.async { [weak self, weak n] in
                guard let self, let n, let tc = n.tabs, tc.view.window != nil else { return }
                tc.view.layoutIfNeeded()
                self.layoutTabs(n)
            }
        }
        // Tab content runs under the floating bar (`twila_tab_bar`), and
        // each screen on a page keeps room at the end of its content for
        // the part the bar covers (`twila_tab_cover`): a map that fills the
        // screen, or the last row, stays clear of it.
        let bar = tc.tabBar
        let cover = bar.isHidden ? 0 : Float(max(0, tc.view.bounds.maxY - bar.frame.minY))
        if abs(cover - tabCover) > 0.5 {
            tabCover = cover
            send { TwilaNative.tabCover(cover) }
        }
    }


    /// A sheet over the screen while `isPresented`; closing it says so.
    private func showSheet(_ n: Node, _ show: Bool) {
        if show, n.shown == nil {
            let vc = SheetController(content: n.view) { [weak self, weak n] in
                guard let n, n.shown != nil else { return }
                n.shown = nil
                if n.props["isPresented"] as? Bool == true { self?.send { TwilaNative.changeBool(n.id, false) } }
            }
            n.shown = vc
            present(vc, from: host)
        } else if !show, let vc = n.shown {
            n.shown = nil
            vc.dismiss(animated: true)
        }
    }

    private func showAlert(_ n: Node, _ show: Bool) {
        if show, n.shown == nil {
            let a = UIAlertController(
                title: n.props["title"] as? String ?? "", message: n.props["message"] as? String ?? "",
                preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "OK", style: .default) { [weak self, weak n] _ in
                guard let n else { return }
                n.shown = nil
                self?.send { TwilaNative.changeBool(n.id, false) }
            })
            n.shown = a
            present(a, from: host)
        } else if !show, let a = n.shown {
            n.shown = nil
            a.dismiss(animated: true)
        }
    }

    // ------------------------------------------------------------------ tree

    private func insert(parent: Int, index: Int, child: Int) {
        guard let p = nodes[parent], let c = nodes[child] else { return }
        if p.kind == "Tabs" {
            // A tab's content goes in a page of the tab bar controller.
            let page = p.tabPages[child] ?? UIViewController()
            page.view.backgroundColor = .clear
            c.view.removeFromSuperview()
            page.view.addSubview(c.view)
            p.tabPages[child] = page
            p.children.insert(child, at: min(index, p.children.count))
            c.parent = parent
            tabBar(p)
            backButtons()
            return
        }
        if c.kind == "ContextMenu" {
            // `menu:`: the system's menu on a long press, made from its
            // buttons when it opens.
            p.children.insert(child, at: min(index, p.children.count))
            c.parent = parent
            if p.contextMenu == nil {
                let m = ContextMenu { [weak self, weak p] in
                    guard let self, let p,
                          let id = p.children.first(where: { self.nodes[$0]?.kind == "ContextMenu" })
                    else { return nil }
                    return self.menuItems(id)
                }
                p.contextMenu = m
                p.view.isUserInteractionEnabled = true
                p.view.addInteraction(UIContextMenuInteraction(delegate: m))
            }
            return
        }
        if c.kind == "Sheet" || p.kind == "Menu" {
            // Shown in a sheet or an action sheet, not in the parent.
            p.children.insert(child, at: min(index, p.children.count))
            c.parent = parent
            return
        }
        if c.kind == "Bar", let screen = p.view as? ScreenView {
            // Its buttons become the navigation bar's (`fillBars`).
            p.children.insert(child, at: min(index, p.children.count))
            c.parent = parent
            screen.setNeedsLayout()
            return
        }
        guard let slot = p.slot else { return }
        c.view.removeFromSuperview()
        // `transition:`: it comes in, if what it joins is on screen.
        if let t = (c.props["transition"] as? Tok)?.name, t != "instant", p.view.window != nil,
           !UIAccessibility.isReduceMotionEnabled {
            c.appearing = true
            UIView.performWithoutAnimation { c.view.alpha = 0 }
        }
        let offset = (p.kind == "Banner" ? 1 : 0) + decor(slot)
        slot.insertSubview(c.view, at: min(index + offset, slot.subviews.count))
        p.children.insert(child, at: min(index, p.children.count))
        c.parent = parent
        if p.kind == "Tabs" {
            tabBar(p)
        } else if c.kind == "Screen" || c.kind == "Tab", let t = tabsAbove(child) {
            tabBar(t)
        }
        backButtons()
    }

    private func remove(parent: Int, child: Int) {
        guard let p = nodes[parent], let c = nodes[child] else { return }
        if parent == rootId, child == stack.last, c.view.superview != nil {
            // The screen showing: it slides away once the batch is in (from
            // its tab's page, if it was pushed inside a tab).
            leaving?.removeFromSuperview()
            leaving = c.view
            leavingStyle = style(c)
            leavingTab = tabOf(c)
            leavingShared = shared(in: c.view)
            leavingPlatform = platformMove(c)
        } else if parent == rootId, tabOf(c) != nil {
            c.view.removeFromSuperview()
        } else if let t = (c.props["transition"] as? Tok)?.name, t != "instant",
                  c.view.superview === p.slot, c.view.window != nil, !UIAccessibility.isReduceMotionEnabled {
            // `transition:`: it goes the way it came, then goes.
            let v = c.view
            v.isUserInteractionEnabled = false
            UIView.animate(withDuration: 0.2, delay: 0,
                           options: [.curveEaseIn, .overrideInheritedDuration, .overrideInheritedCurve]) {
                v.alpha = 0
                v.transform = Self.offstage(t)
            } completion: { _ in v.removeFromSuperview() }
        } else if c.view.superview === p.slot || p.kind == "Tabs" {
            c.view.removeFromSuperview()
        }
        p.children.removeAll { $0 == child }
        p.tabPages[child] = nil
        forget(child)
        if p.kind == "Tabs" { tabBar(p) }
    }

    /// The buttons in a `ContextMenu` node, as the system menu's items.
    private func menuItems(_ id: Int) -> UIMenu? {
        guard let m = nodes[id] else { return nil }
        var items: [UIMenuElement] = []
        func add(_ cid: Int) {
            guard let c = nodes[cid] else { return }
            if c.kind == "Button" {
                let destructive = (c.props["style"] as? Tok)?.name == "destructive"
                let a = UIAction(title: c.props["label"] as? String ?? "",
                                 image: (c.props["icon"] as? String).flatMap { UIImage(systemName: $0) },
                                 attributes: destructive ? .destructive : []) { [weak self] _ in
                    self?.send { TwilaNative.tap(cid) }
                }
                if c.props["enabled"] as? Bool == false { a.attributes.insert(.disabled) }
                items.append(a)
            } else {
                c.children.forEach(add)
            }
        }
        m.children.forEach(add)
        return items.isEmpty ? nil : UIMenu(children: items)
    }

    /// `opacity:`, 1 when not given.
    static func opacity(_ n: Node) -> CGFloat {
        CGFloat(min(1, max(0, n.props["opacity"] as? Double ?? 1)))
    }

    /// `offset:`, `rotation:` (degrees) and `scale:`, around the centre.
    static func transform(_ n: Node) -> CGAffineTransform {
        var t = CGAffineTransform.identity
        if let o = n.props["offset"] as? CGPoint { t = t.translatedBy(x: o.x, y: o.y) }
        if let r = n.props["rotation"] as? Double { t = t.rotated(by: CGFloat(r) * .pi / 180) }
        if let k = n.props["scale"] as? Double { t = t.scaledBy(x: CGFloat(k), y: CGFloat(k)) }
        return t
    }

    /// The gestures a component's `on` handlers hear, as recognizers.
    private func listen(_ n: Node, _ names: [String]) {
        for r in n.recognizers { n.view.removeGestureRecognizer(r) }
        n.recognizers.removeAll()
        let id = n.id, v = n.view
        v.isUserInteractionEnabled = true
        let has = Set(names)
        func gesture(_ kind: UInt32, _ a: CGFloat = 0, _ b: CGFloat = 0, _ c: CGFloat = 0,
                     _ d: CGFloat = 0, _ e: CGFloat = 0, _ f: CGFloat = 0) {
            send { TwilaNative.gesture(id, kind, [a, b, c, d, e, f].map(Float.init)) }
        }
        var double: UITapGestureRecognizer?
        if has.contains("doubleTap") {
            let g = recognize(UITapGestureRecognizer.self) { _ in gesture(1) }
            g.numberOfTapsRequired = 2
            double = g
            n.recognizers.append(g)
        }
        if has.contains("tap") {
            let g = TapRecognizer { [weak self] in self?.send { TwilaNative.tap(id) } }
            g.presses = true
            if let double { g.require(toFail: double) }
            n.recognizers.append(g)
        }
        if has.contains("longPress") {
            n.recognizers.append(recognize(UILongPressGestureRecognizer.self) { g in
                if g.state == .began {
                    UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                    gesture(2)
                }
            })
        }
        let drags = has.contains("drag") || has.contains("dragEnd")
        if drags {
            n.recognizers.append(recognize(UIPanGestureRecognizer.self) { g in
                let pan = g as! UIPanGestureRecognizer
                let at = pan.location(in: v), by = pan.translation(in: v.superview)
                let speed = pan.velocity(in: v.superview)
                switch pan.state {
                case .changed:
                    if has.contains("drag") { gesture(4, at.x, at.y, by.x, by.y, speed.x, speed.y) }
                case .ended, .cancelled:
                    if has.contains("dragEnd") { gesture(5, at.x, at.y, by.x, by.y, speed.x, speed.y) }
                    // A quick flick is a swipe too.
                    if has.contains("swipe"), pan.state == .ended, max(abs(speed.x), abs(speed.y)) > 600 {
                        gesture(3, speed.x, speed.y)
                    }
                default: break
                }
            })
        } else if has.contains("swipe") {
            for (dir, dx, dy) in [(UISwipeGestureRecognizer.Direction.left, -1, 0), (.right, 1, 0),
                                  (.up, 0, -1), (.down, 0, 1)] as [(UISwipeGestureRecognizer.Direction, CGFloat, CGFloat)] {
                let g = recognize(UISwipeGestureRecognizer.self) { _ in gesture(3, dx, dy) }
                g.direction = dir
                n.recognizers.append(g)
            }
        }
        if has.contains("pinch") || has.contains("pinchEnd") {
            n.recognizers.append(recognize(UIPinchGestureRecognizer.self) { g in
                let p = g as! UIPinchGestureRecognizer
                if has.contains("pinch"), p.state == .changed || p.state == .ended { gesture(6, p.scale, p.velocity) }
                if has.contains("pinchEnd"), p.state == .ended || p.state == .cancelled { gesture(7, p.scale, p.velocity) }
            })
        }
        if has.contains("rotate") || has.contains("rotateEnd") {
            n.recognizers.append(recognize(UIRotationGestureRecognizer.self) { g in
                let r = g as! UIRotationGestureRecognizer
                let deg = 180 / CGFloat.pi
                if has.contains("rotate"), r.state == .changed { gesture(8, r.rotation * deg, r.velocity * deg) }
                if has.contains("rotateEnd"), r.state == .ended || r.state == .cancelled {
                    gesture(9, r.rotation * deg, r.velocity * deg)
                }
            })
        }
        for r in n.recognizers { v.addGestureRecognizer(r) }
    }

    /// Where a view with `transition:` comes from and goes to.
    static func offstage(_ t: String) -> CGAffineTransform {
        switch t {
        case "slide": CGAffineTransform(translationX: 32, y: 0)
        case "slideUp": CGAffineTransform(translationX: 0, y: 24)
        case "scale": CGAffineTransform(scaleX: 0.85, y: 0.85)
        default: .identity
        }
    }

    /// A view shown by `if` or `for` comes in, now that it has a frame.
    private func appear(_ n: Node) {
        n.appearing = false
        let t = (n.props["transition"] as? Tok)?.name ?? "fade"
        UIView.performWithoutAnimation {
            n.view.alpha = 0
            n.view.transform = Self.offstage(t)
        }
        UIView.animate(withDuration: 0.3, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0,
                       options: [.allowUserInteraction, .overrideInheritedDuration, .overrideInheritedCurve]) {
            n.view.alpha = Self.opacity(n)
            n.view.transform = Self.transform(n)
        }
    }

    private func forget(_ id: Int) {
        guard let n = nodes.removeValue(forKey: id) else { return }
        if let vc = n.shown { n.shown = nil; vc.dismiss(animated: false) }
        if let tc = n.tabs { tc.willMove(toParent: nil); tc.removeFromParent() }
        scrolls.remove(id)
        for c in n.children { forget(c) }
    }

    private func move(parent: Int, child: Int, index: Int) {
        if let p = nodes[parent], p.kind == "Tabs" {
            p.children.removeAll { $0 == child }
            p.children.insert(child, at: min(index, p.children.count))
            tabBar(p)
            return
        }
        guard let p = nodes[parent], let c = nodes[child], let slot = p.slot else { return }
        if parent == rootId, tabOf(c) != nil {
            // Pushed inside a tab: it stays in its tab's page.
            p.children.removeAll { $0 == child }
            p.children.insert(child, at: min(index, p.children.count))
            return
        }
        c.view.removeFromSuperview()
        let offset = (p.kind == "Banner" ? 1 : 0) + decor(slot)
        slot.insertSubview(c.view, at: min(index + offset, slot.subviews.count))
        p.children.removeAll { $0 == child }
        p.children.insert(child, at: min(index, p.children.count))
    }

    private func root(_ id: Int) {
        guard let n = nodes[id] else { return }
        rootId = id
        stack = []
        leaving?.removeFromSuperview()
        leaving = nil
        host.subviews.forEach { $0.removeFromSuperview() }
        n.view.frame = host.bounds
        n.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        host.addSubview(n.view)
    }

    /// A screen deeper than the first shows a back button in its toolbar:
    /// a chevron when it was pushed, a close mark when it was presented.
    private func backButtons() {
        for n in nodes.values where n.kind == "Screen" {
            var depth = 0.0
            var shown = "push"
            var p = nodes[n.parent]
            while let a = p {
                if let d = a.props["depth"] as? Double {
                    depth = d
                    shown = style(a).present
                    break
                }
                p = nodes[a.parent]
            }
            // `depth` counts the screens on the stack: the first is 1.
            guard let screen = n.view as? ScreenView else { continue }
            screen.leaves = depth < 2 ? .none : shown == "push" ? .back : .close
            screen.card = shown == "modal" || shown == "sheet"
        }
    }

    // ------------------------------------------------------ navigation stack

    /// How a stack screen came on: its presentation (`push`, `modal`,
    /// `fullScreen`, `sheet`) and the transition it moves with, the
    /// platform's for that presentation unless it says otherwise.
    private func style(_ n: Node) -> (present: String, move: String) {
        let present = (n.props["presentation"] as? Tok)?.name ?? "push"
        var move = (n.props["transition"] as? Tok)?.name ?? "platform"
        if move == "platform" { move = present == "push" ? "slide" : "slideUp" }
        return (present, move)
    }

    /// A modal or a sheet leaves the screen below in sight, dimmed.
    private func overlays(_ n: Node) -> Bool {
        let p = style(n).present
        return p == "modal" || p == "sheet"
    }

    /// Show the top of the stack, as a navigation controller does. A pushed
    /// screen slides in from the trailing edge over the one it covers, which
    /// drifts back; a presented one rises from the bottom (or fades, or
    /// appears at once, as its transition says), and going back runs it in
    /// reverse. A `replace` swaps in place. The screens under the top stay
    /// as they were, hidden unless a modal or sheet leaves one in sight.
    private func settleStack() {
        guard let app = nodes[rootId], let slot = app.slot else { return }
        let all = app.children.filter { nodes[$0] != nil && nodes[$0]?.kind != "Confirm" }
        showConfirm(app)
        // `Tabs(stacks: true)`: screens pushed inside a tab live in that
        // tab's page, under the bar; only the tab showing's stack is on the
        // stack (ADR-020). A tab switch shows its stack as it was.
        let tabs = stackTabs()
        for id in all { if let n = nodes[id], tabOf(n) != nil { placeInTab(n) } }
        let ids = all.filter { id in nodes[id].map { tabOf($0) == nil || tabOf($0) == tabs?.selected } ?? false }
        let switched = tabs?.selected != lastTab
        lastTab = tabs?.selected
        let old = stack
        stack = ids
        let gone = leaving
        let goneStyle = leavingStyle
        let goneTab = leavingTab
        let goneShared = leavingShared
        let gonePlatform = leavingPlatform
        leaving = nil
        leavingStyle = nil
        leavingTab = nil
        leavingShared = [:]
        guard let topId = ids.last, let top = nodes[topId] else {
            gone?.removeFromSuperview()
            return
        }
        let under = ids.count > 1 ? nodes[ids[ids.count - 2]] : nil
        // A modal or sheet keeps the screen under it in sight, and so on
        // down while those are modals or sheets too.
        var seen = Set<Int>()
        var i = ids.count - 1
        while i > 0, let n = nodes[ids[i]], overlays(n) {
            seen.insert(ids[i - 1])
            i -= 1
        }
        // Screens pushed inside a tab are in the first screen's view: it
        // stays in sight while any of them is on the stack.
        if let first = ids.first, ids.contains(where: { nodes[$0].map { tabOf($0) != nil } ?? false }) {
            seen.insert(first)
        }
        for id in ids.dropLast() where id != old.last && !seen.contains(id) {
            if let n = nodes[id] { backdrop(n, under: top).isHidden = true }
        }
        for id in seen { nodes[id]?.view.isHidden = false }
        top.view.isHidden = false
        // VoiceOver stays in a modal or sheet: what it covers is in sight,
        // not in reach. (A screen inside a tab sits in the first one's view.)
        for id in ids {
            guard let v = nodes[id]?.view else { continue }
            v.accessibilityElementsHidden = id != topId && overlays(top) && !top.view.isDescendant(of: v)
        }
        dressUp(top)
        statusBar()
        backButtons()
        let w = slot.bounds.width, h = slot.bounds.height
        let animate = UIView.areAnimationsEnabled && w > 0 && !old.isEmpty && !switched
        if old.last == topId {
            gone?.removeFromSuperview()
            coverTabs()
        } else if !switched, let below = old.last.flatMap({ nodes[$0] }), ids.contains(below.id) {
            // On top of `below`.
            let belowView = backdrop(below, under: top)
            top.view.superview?.bringSubviewToFront(top.view)
            let s = style(top)
            showScrim(under: top, in: slot, on: overlays(top))
            let keepBelow = overlays(top)
            guard animate, s.move != "instant" else {
                belowView.isHidden = !keepBelow
                scrim?.alpha = keepBelow ? 1 : 0
                swiped = false
                coverTabs()
                return
            }
            // Views both screens share fly from one to the other; the
            // screen fades in under them unless it says how it comes.
            let trips = flights(from: shared(in: belowView), to: top.view)
            let move = !trips.isEmpty && platformMove(top) ? "fade" : s.move
            switch move {
            case "fade": top.view.alpha = 0
            case "slideUp": top.view.transform = CGAffineTransform(translationX: 0, y: h)
            default: top.view.transform = CGAffineTransform(translationX: lead * w, y: 0)
            }
            shadow(top.view, move == "slide")
            scrim?.alpha = 0
            fly(trips, duration: 0.4)
            UIView.animate(withDuration: move == "fade" ? 0.3 : 0.4, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0) {
                top.view.alpha = 1
                top.view.transform = self.rest(top)
                self.scrim?.alpha = 1
                if move == "slide" { belowView.transform = CGAffineTransform(translationX: -lead * w * 0.3, y: 0) }
            } completion: { _ in
                belowView.transform = .identity
                belowView.isHidden = self.stack.last != below.id && !(keepBelow && self.stack.last == top.id)
                self.shadow(top.view, false)
                self.coverTabs()
            }
        } else if let gone, old.contains(topId) {
            // Back to `top`: the screen that was showing goes the way it came.
            // Back from a screen inside a tab: the tab's content comes back,
            // not the whole first screen with its bar.
            let topView = tabOf(top) == nil ? goneTab.flatMap { content(ofTab: $0) } ?? top.view : top.view
            topView.isHidden = false
            var s = goneStyle ?? (present: "push", move: "slide")
            let wasOver = s.present == "modal" || s.present == "sheet"
            gone.superview?.bringSubviewToFront(gone)
            // Back to a modal or sheet: the scrim goes under it. Else it
            // fades with the screen leaving.
            let topOver = overlays(top)
            if topOver {
                showScrim(under: top, in: slot, on: true)
            } else if wasOver, let sc = scrim {
                slot.insertSubview(sc, belowSubview: gone)
            } else {
                showScrim(under: top, in: slot, on: false)
            }
            guard animate, !swiped, s.move != "instant" else {
                gone.removeFromSuperview()
                topView.transform = topView === top.view ? rest(top) : .identity
                if !topOver { scrim?.removeFromSuperview(); scrim = nil }
                swiped = false
                coverTabs()
                return
            }
            // Shared views fly back to the screen below; the one leaving
            // fades unless it says how it goes.
            let trips = flights(from: goneShared, to: topView)
            if !trips.isEmpty && gonePlatform { s.move = "fade" }
            if s.move == "slide" { topView.transform = CGAffineTransform(translationX: -lead * w * 0.3, y: 0) }
            shadow(gone, s.move == "slide")
            fly(trips, duration: 0.35)
            UIView.animate(withDuration: s.move == "fade" ? 0.25 : 0.35, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0) {
                switch s.move {
                case "fade": gone.alpha = 0
                case "slideUp": gone.transform = CGAffineTransform(translationX: 0, y: h)
                default: gone.transform = CGAffineTransform(translationX: lead * w, y: 0)
                }
                topView.transform = topView === top.view ? self.rest(top) : .identity
                if wasOver && !topOver { self.scrim?.alpha = 0 }
            } completion: { _ in
                gone.removeFromSuperview()
                if let last = self.stack.last.flatMap({ self.nodes[$0] }), !self.overlays(last) {
                    self.scrim?.removeFromSuperview()
                    self.scrim = nil
                }
                self.coverTabs()
            }
        } else {
            gone?.removeFromSuperview()
            top.view.transform = rest(top)
            if let o = old.last.flatMap({ nodes[$0] }), o.id != topId, !seen.contains(o.id) {
                backdrop(o, under: top).isHidden = ids.last != o.id
            }
            showScrim(under: top, in: slot, on: overlays(top))
            if let under { backdrop(under, under: top).isHidden = !overlays(top) }
            coverTabs()
        }
        swiped = false
    }

    // ------------------------------------------- shared views (`shared:`)

    /// The screen says nothing of how it moves: the platform's way, which a
    /// shared view's flight may replace with a fade.
    private func platformMove(_ n: Node) -> Bool {
        ((n.props["transition"] as? Tok)?.name ?? "platform") == "platform"
    }

    /// The views with `shared:` inside `root` that show, by name: in sight
    /// (not hidden, not see-through, not scrolled away), the first of each.
    private func shared(in root: UIView) -> [String: Shared] {
        var out: [String: Shared] = [:]
        for n in nodes.values.sorted(by: { $0.id < $1.id }) {
            guard let key = n.props["shared"] as? String, !key.isEmpty, out[key] == nil,
                  n.view.isDescendant(of: root), n.view.bounds.width > 0 else { continue }
            var v: UIView? = n.view
            var seen = true
            while let x = v, x !== root {
                if x.isHidden || x.alpha < 0.01 { seen = false; break }
                v = x.superview
            }
            let f = n.view.convert(n.view.bounds, to: root)
            if seen, root.bounds.intersects(f) { out[key] = Shared(id: n.id, view: n.view, radius: radius(n)) }
        }
        return out
    }

    /// A view with `shared:`, and the corners it shows: its own `radius:`,
    /// or, for a component, its one child's.
    struct Shared {
        let id: Int
        let view: UIView
        let radius: CGFloat
    }

    private func radius(_ n: Node) -> CGFloat {
        if let r = n.props["radius"] as? Double { return CGFloat(r) }
        if n.children.count == 1, let c = nodes[n.children[0]] { return radius(c) }
        return 0
    }

    /// One flight per name shared by `from` (views on the screen leaving)
    /// and the screen `to`: where it starts and ends, measured now, before
    /// the screens move.
    private func flights(from: [String: Shared], to root: UIView) -> [Flight] {
        guard !from.isEmpty, !UIAccessibility.isReduceMotionEnabled, let window = host.window else { return [] }
        return shared(in: root).compactMap { key, end in
            guard let start = from[key], start.view.window != nil else { return nil }
            return Flight(from: start, to: end,
                          start: start.view.convert(start.view.bounds, to: window),
                          end: end.view.convert(end.view.bounds, to: window))
        }
    }

    struct Flight {
        let from: Shared
        let to: Shared
        let start: CGRect
        let end: CGRect
    }

    /// Each shared view grows or shrinks from where it was to where its
    /// namesake is, its corners rounding to match, the one picture fading
    /// into the other. Pictures of the two fly over everything; the views
    /// themselves hide until they land. One UIView animation: Core
    /// Animation runs it, with no Twila work per frame.
    private func fly(_ trips: [Flight], duration: Double) {
        guard let window = host.window else { return }
        for t in trips {
            let box = UIView(frame: t.start)
            box.clipsToBounds = true
            box.isUserInteractionEnabled = false
            box.layer.cornerRadius = t.from.radius
            box.layer.cornerCurve = .continuous
            let a = UIImageView(image: picture(t.from.view))
            let b = UIImageView(image: picture(t.to.view))
            for v in [a, b] {
                v.frame = box.bounds
                v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                v.contentMode = .scaleToFill
                box.addSubview(v)
            }
            b.alpha = 0
            window.addSubview(box)
            t.from.view.alpha = 0
            t.to.view.alpha = 0
            UIView.animate(withDuration: duration, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0) {
                box.frame = t.end
                box.layer.cornerRadius = t.to.radius
                a.alpha = 0
                b.alpha = 1
            } completion: { _ in
                // As the program last said: it may have changed mid-flight.
                if let n = self.nodes[t.to.id] { t.to.view.alpha = Self.opacity(n) }
                t.from.view.alpha = self.nodes[t.from.id].map { Self.opacity($0) } ?? 1
                box.removeFromSuperview()
            }
        }
    }

    /// A view as a picture, as it's drawn now.
    private func picture(_ v: UIView) -> UIImage {
        UIGraphicsImageRenderer(bounds: v.bounds).image { v.layer.render(in: $0.cgContext) }
    }

    // ------------------------------------------------- a stack per tab

    /// The tab showing when the stack last settled (`Tabs(stacks: true)`).
    private var lastTab: Int?

    /// The first screen's `Tabs(stacks: true)`, if it has one (ADR-020).
    private func stackTabs() -> Node? {
        func find(_ id: Int) -> Node? {
            guard let n = nodes[id] else { return nil }
            if n.kind == "Tabs" { return n.props["stacks"] as? Bool == true ? n : nil }
            for c in n.children { if let t = find(c) { return t } }
            return nil
        }
        return nodes[rootId]?.children.first.flatMap(find)
    }

    /// The tab whose stack a screen was pushed on, if it was pushed inside one.
    private func tabOf(_ n: Node) -> Int? {
        (n.props["tab"] as? Double).map { Int($0) }
    }

    /// Tab `k`'s own content (its `Tab`), in its page.
    private func content(ofTab k: Int) -> UIView? {
        guard let t = stackTabs(), k >= 0, k < t.children.count else { return nil }
        return nodes[t.children[k]]?.view
    }

    /// What shows of `n` under `top`: a screen pushed inside a tab covers
    /// that tab's content, not the first screen with its tab bar.
    private func backdrop(_ n: Node, under top: Node) -> UIView {
        if tabOf(n) == nil, let k = tabOf(top), let v = content(ofTab: k) { return v }
        return n.view
    }

    /// A screen pushed inside tab `k` goes in that tab's page, over its
    /// content and under its bar, where layout put it (`laidOut`, in the
    /// app's space).
    private func placeInTab(_ n: Node) {
        guard let k = tabOf(n), let t = stackTabs(), k < t.children.count,
              let page = t.tabPages[t.children[k]], let tc = t.tabs, let slot = nodes[rootId]?.slot
        else { return }
        if n.view.superview !== page.view {
            n.view.removeFromSuperview()
            page.view.addSubview(n.view)
        }
        let o = tc.view.superview?.convert(tc.view.frame.origin, to: slot) ?? .zero
        let f = n.laidOut.offsetBy(dx: -o.x, dy: -o.y)
        if n.view.transform.isIdentity {
            if n.view.frame != f { n.view.frame = f }
        } else {
            n.view.bounds.size = f.size
            n.view.center = CGPoint(x: f.midX, y: f.midY)
        }
    }

    /// Each tab's content hides while a screen pushed inside it covers it
    /// (so VoiceOver doesn't read it), and shows again when uncovered.
    private func coverTabs() {
        guard let t = stackTabs(), let app = nodes[rootId] else { return }
        let covered = Set(app.children.compactMap { nodes[$0].flatMap { tabOf($0) } })
        for (k, c) in t.children.enumerated() { nodes[c]?.view.isHidden = covered.contains(k) }
    }

    /// The dim layer between a modal or sheet and the screen it covers;
    /// tapping it closes a sheet.
    private var scrim: UIView?
    private func showScrim(under top: Node, in slot: UIView, on: Bool) {
        guard on else {
            if scrim != nil, style(top).present == "push" || style(top).present == "fullScreen" {
                scrim?.removeFromSuperview()
                scrim = nil
            }
            return
        }
        let v = scrim ?? UIView()
        v.backgroundColor = UIColor.black.withAlphaComponent(0.35)
        v.frame = slot.bounds.insetBy(dx: 0, dy: -200)
        v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        if v.gestureRecognizers?.isEmpty ?? true {
            v.addGestureRecognizer(TapRecognizer { [weak self] in
                guard let self, let t = self.stack.last.flatMap({ self.nodes[$0] }),
                      self.style(t).present == "sheet" else { return }
                self.goBack()
            })
        }
        scrim = v
        slot.insertSubview(v, belowSubview: top.view)
    }

    /// A presented screen's card: rounded top corners, and a drag down from
    /// its top bar closes a modal or sheet as on iOS.
    /// A whole-screen game is on top, or a dark view with `bleed:`: it runs
    /// under the status bar, whose words go light to show on it.
    private(set) var gameShowing = false

    private func statusBar() {
        let showing = stack.last.flatMap { nodes[$0] }.map { Self.bleeding(in: $0.view) } == true || darkTop()
        guard showing != gameShowing else { return }
        gameShowing = showing
        controller?.setNeedsStatusBarAppearanceUpdate()
    }

    /// Whether what shows behind the status bar is dark: its words go light
    /// over it, as the content scrolls under them.
    private func darkTop() -> Bool {
        guard let root = nodes[rootId]?.slot, let w = root.window else { return false }
        let at = CGPoint(x: w.bounds.midX, y: w.safeAreaInsets.top / 2)
        guard let c = Self.paint(at: at, in: root, of: w) else { return false }
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        c.resolvedColor(with: w.traitCollection).getRed(&r, green: &g, blue: &b, alpha: &a)
        func linear(_ x: CGFloat) -> CGFloat { x <= 0.04 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) < 0.18
    }

    /// The color of the topmost filled view over a point of the window.
    private static func paint(at p: CGPoint, in v: UIView, of w: UIWindow) -> UIColor? {
        if v.isHidden || v.alpha < 0.5 || v is UINavigationBar { return nil }
        let inside = v.bounds.contains(v.convert(p, from: w))
        // A scroll view's content only shows where the scroll view is.
        if !inside && v.clipsToBounds { return nil }
        for c in v.subviews.reversed() {
            if let found = paint(at: p, in: c, of: w) { return found }
        }
        guard inside else { return nil }
        if v is TwilaCamera { return .black }
        guard let c = v.backgroundColor, c.cgColor.alpha > 0.9 else { return nil }
        return c
    }

    private static func bleeding(in v: UIView) -> Bool {
        if let b = v as? TwilaCanvasBox, b.bleeds { return true }
        return v.subviews.contains { bleeding(in: $0) }
    }

    private func dressUp(_ n: Node) {
        let s = style(n)
        let card = s.present == "modal" || s.present == "sheet"
        // Its own background, down past the home indicator.
        n.view.backgroundColor = s.present == "push" ? nil : Palette.bg
        // Round the same center as the bar's buttons, as the system's are.
        var corner: CGFloat = 12
        if #available(iOS 26.0, *) { corner = 38 }
        n.view.layer.cornerRadius = card ? corner : 0
        n.view.layer.cornerCurve = .continuous
        n.view.layer.maskedCorners = [.layerMinXMinYCorner, .layerMaxXMinYCorner]
        n.view.clipsToBounds = card
        // A sheet shows the grabber that says it can be dragged.
        let grabTag = 7301
        if s.present == "sheet", n.view.viewWithTag(grabTag) == nil {
            let g = UIView()
            g.tag = grabTag
            g.backgroundColor = UIColor.tertiaryLabel
            g.layer.cornerRadius = 2.5
            g.isUserInteractionEnabled = false
            g.frame = CGRect(x: (n.view.bounds.width - 36) / 2, y: 5, width: 36, height: 5)
            g.autoresizingMask = [.flexibleLeftMargin, .flexibleRightMargin]
            n.view.addSubview(g)
        }
        if let g = n.view.viewWithTag(grabTag) {
            g.isHidden = s.present != "sheet"
            n.view.bringSubviewToFront(g)
        }
        let has = n.view.gestureRecognizers?.contains { $0 is DismissPan } ?? false
        if card, !has {
            n.view.addGestureRecognizer(DismissPan { [weak self, weak n] g in
                guard let self, let n else { return }
                self.dragDown(n, g)
            })
        }
        for case let p as DismissPan in n.view.gestureRecognizers ?? [] {
            p.rises = n.props["expands"] as? Bool == true
        }
    }

    /// How far down an expandable sheet (`Screen(expands: true)`) sits
    /// while it shows only its lower part: it's laid out full height.
    private func lift(_ n: Node) -> CGFloat {
        guard n.props["expands"] as? Bool == true, let slot = nodes[rootId]?.slot else { return 0 }
        // twila-layout: a sheet is SHEET_HEIGHT (55%) of the screen; a
        // full one starts MODAL_TOP (12) from the top.
        return max(0, slot.bounds.height * 0.45 - 12)
    }

    /// Where a presented screen rests: an expandable sheet down by `lift`
    /// until the person drags it up.
    private func rest(_ n: Node) -> CGAffineTransform {
        n.expanded ? .identity : CGAffineTransform(translationX: 0, y: lift(n))
    }

    private func dragDown(_ n: Node, _ g: UIPanGestureRecognizer) {
        guard stack.last == n.id else { return }
        let h = max(n.view.bounds.height, 1)
        let lift = lift(n)
        let from = n.expanded ? 0 : lift
        // Up only as far as full height.
        let y = max(0, from + g.translation(in: n.view.superview).y)
        let v = g.velocity(in: n.view.superview).y
        // Past the half stop, it's on its way out.
        let out = max(0, y - lift)
        let settle = { (to: CGAffineTransform) in
            UIView.animate(withDuration: 0.3, delay: 0, usingSpringWithDamping: 0.9, initialSpringVelocity: 0) {
                n.view.transform = to
                self.scrim?.alpha = 1
            }
        }
        switch g.state {
        case .began, .changed:
            n.view.transform = CGAffineTransform(translationX: 0, y: y)
            scrim?.alpha = 1 - out / max(h - lift, 1)
        case .ended where lift > 0 && (y < lift / 2 || v < -500) && out == 0:
            n.expanded = true
            settle(.identity)
        case .ended where (out > (h - lift) * 0.25 || (v > 800 && !n.expanded)) && guarded(n):
            // It asks first: back in place, then the question.
            settle(rest(n))
            goBack()
        case .ended where out > (h - lift) * 0.25 || (v > 800 && !n.expanded):
            UIView.animate(withDuration: 0.25, delay: 0, options: .curveEaseOut) {
                n.view.transform = CGAffineTransform(translationX: 0, y: h + 40)
                self.scrim?.alpha = 0
            } completion: { _ in
                self.swiped = true
                self.goBack()
            }
        case .ended where lift > 0:
            // Expanded and dragged down: back to the half stop.
            n.expanded = y < lift / 2
            settle(rest(n))
        default:
            settle(rest(n))
        }
    }

    /// The screen asks before the person leaves it (`Screen(confirmLeave:)`).
    private func guarded(_ n: Node) -> Bool {
        if n.kind == "Screen", n.props["confirmLeave"] is String { return true }
        return n.children.contains { nodes[$0].map(guarded) ?? false }
    }

    /// The leave guard's question, as an alert with its two buttons.
    private func showConfirm(_ app: Node) {
        for id in app.children {
            guard let c = nodes[id], c.kind == "Confirm", c.shown == nil else { continue }
            let a = UIAlertController(title: c.props["title"] as? String, message: nil, preferredStyle: .alert)
            for b in c.children.compactMap({ nodes[$0] }) {
                let style: UIAlertAction.Style = switch (b.props["style"] as? Tok)?.name {
                case "destructive": .destructive
                case "cancel": .cancel
                default: .default
                }
                let bid = b.id
                a.addAction(UIAlertAction(title: b.props["label"] as? String ?? "", style: style) { [weak self, weak c] _ in
                    c?.shown = nil
                    self?.send { TwilaNative.tap(bid) }
                })
            }
            c.shown = a
            present(a, from: host)
        }
    }

    /// The edge a pushed screen casts on the one below while it moves.
    private func shadow(_ v: UIView, _ on: Bool) {
        v.layer.shadowColor = UIColor.black.cgColor
        v.layer.shadowOpacity = on ? 0.12 : 0
        v.layer.shadowRadius = 10
        v.layer.shadowOffset = CGSize(width: -3, height: 0)
    }

    /// The back swipe from the leading edge, for a pushed screen: it follows
    /// the finger, showing the one below; let go past halfway (or flicked)
    /// and it goes back, else it settles back in place.
    func edgeSwipe(_ g: UIScreenEdgePanGestureRecognizer) {
        guard stack.count > 1, let top = nodes[stack[stack.count - 1]],
              style(top).present == "push",
              let under = nodes[stack[stack.count - 2]], let slot = nodes[rootId]?.slot
        else { return }
        // Back is a swipe from the leading edge: the right one in a
        // right-to-left language.
        guard g.edges.contains(.right) == rtl else { return }
        // Inside a tab: the tab's content shows under it, not the whole
        // first screen with its bar.
        let below = (id: under.id, view: backdrop(under, under: top))
        let w = max(slot.bounds.width, 1)
        let x = max(0, min(w, lead * g.translation(in: slot).x))
        let fling = lead * g.velocity(in: slot).x > 500
        switch g.state {
        case .began, .changed:
            below.view.isHidden = false
            shadow(top.view, true)
            top.view.transform = CGAffineTransform(translationX: lead * x, y: 0)
            below.view.transform = CGAffineTransform(translationX: -lead * w * 0.3 * (1 - x / w), y: 0)
        case .ended where (x > w / 2 || fling) && guarded(top):
            UIView.animate(withDuration: 0.25, delay: 0, options: .curveEaseOut) {
                top.view.transform = .identity
                below.view.transform = CGAffineTransform(translationX: -lead * w * 0.3, y: 0)
            } completion: { _ in
                below.view.transform = .identity
                below.view.isHidden = self.stack.last != below.id
                self.shadow(top.view, false)
            }
            goBack()
        case .ended where x > w / 2 || fling:
            UIView.animate(withDuration: 0.25, delay: 0, options: .curveEaseOut) {
                top.view.transform = CGAffineTransform(translationX: lead * w, y: 0)
                below.view.transform = .identity
            } completion: { _ in
                self.swiped = true
                self.goBack()
            }
        default:
            UIView.animate(withDuration: 0.25, delay: 0, options: .curveEaseOut) {
                top.view.transform = .identity
                below.view.transform = CGAffineTransform(translationX: -lead * w * 0.3, y: 0)
            } completion: { _ in
                below.view.transform = .identity
                below.view.isHidden = self.stack.last != below.id
                self.shadow(top.view, false)
            }
        }
    }

    func goBack() {
        if let ops = TwilaNative.back() {
            send { ops }
        } else {
            swiped = false
        }
    }

    /// Forget every view: the runtime is about to send a whole new tree.
    func reset() {
        for n in nodes.values { if let vc = n.shown { n.shown = nil; vc.dismiss(animated: false) } }
        for n in nodes.values { if let tc = n.tabs { tc.willMove(toParent: nil); tc.removeFromParent() } }
        nodes.removeAll()
        scrolls.removeAll()
        rootId = 0
        stack = []
        leaving = nil
        scrim = nil
        host.subviews.forEach { $0.removeFromSuperview() }
    }

    /// Layout that depends on a view's own size (tab bar, screen toolbar).
    func layoutChrome() {
        for n in nodes.values where n.kind == "Tabs" { layoutTabs(n) }
        bleedOut()
        for id in scrolls { if let n = nodes[id] { fitScroll(n) } }
    }
}

/// A native screen: the system's navigation bar over scrolling content.
/// The content runs on under the bar and the status bar.
final class ScreenView: UIView, UINavigationBarDelegate {
    enum Leave { case none, back, close }

    var title = "" { didSet { if title != oldValue { named() } } }
    var subtitle: String? { didSet { if subtitle != oldValue { named() } } }
    /// How its bar leaves it: a back chevron when it was pushed, a close
    /// mark when it was presented.
    var leaves = Leave.none { didSet { if leaves != oldValue { leading() } } }
    var back: () -> Void = {}
    /// A modal or a sheet: its bar starts as far below the card's top as
    /// its buttons are from the sides (`twila-layout`'s CARD_BAR).
    var card = false { didSet { if card != oldValue { setNeedsLayout() } } }
    /// Its content went under the status bar, or out from under it.
    var scrolls: () -> Void = {}
    private var told: CGFloat = 0
    /// What `leading:` and `trailing:` last put in the bar.
    var barShows = ""
    /// `Screen(bar:)`: standard, large, hidden or transparent.
    var barStyle = "standard" { didSet { if barStyle != oldValue { named(); setNeedsLayout() } } }
    /// `search:`; the layout leaves room for it under the title.
    var search: UISearchBar?
    var searchDelegate: SearchDelegate?
    weak var scroll: UIScrollView?

    let bar = UINavigationBar()
    private let item = UINavigationItem()
    private var items: [UIBarButtonItem] = []
    /// `bar: .large`: the big title, which scrolls away with the content.
    private let big = UILabel()
    private let bigSub = UILabel()
    /// The screen's color under the status bar, which is outside its frame.
    private let backdrop = UIView()
    /// Before iOS 26: behind the bar once content scrolls under it. Since,
    /// the system's own scroll edge effect does this.
    private let shade = CAGradientLayer()
    private var scrolled: NSKeyValueObservation?
    /// How far it runs on up, under the status bar.
    private var over: CGFloat = 0
    private var under: CGFloat = 0
    /// Where the edge effect is when there's no bar: the status bar.
    private let strip = UIView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        insertSubview(backdrop, at: 0)
        backdrop.isUserInteractionEnabled = false
        strip.isUserInteractionEnabled = false
        let look = UINavigationBarAppearance()
        look.configureWithTransparentBackground()
        look.titleTextAttributes = [.foregroundColor: Palette.ink]
        bar.standardAppearance = look
        bar.scrollEdgeAppearance = look
        bar.compactAppearance = look
        bar.tintColor = Palette.primary
        bar.delegate = self
        bar.items = [item]
        addSubview(strip)
        addSubview(bar)
        for (l, size, weight, c) in [(big, 34.0, UIFont.Weight.bold, Palette.ink), (bigSub, 16.0, .regular, Palette.muted)] {
            l.font = kfont(size, weight: weight)
            l.textColor = c
            l.adjustsFontSizeToFitWidth = true
            l.minimumScaleFactor = 0.7
        }
        big.accessibilityTraits = .header
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override var backgroundColor: UIColor? { didSet { backdrop.backgroundColor = backgroundColor } }

    func position(for bar: UIBarPositioning) -> UIBarPosition { .topAttached }

    private func named() {
        let large = barStyle == "large"
        big.text = title
        bigSub.text = subtitle
        item.title = title
        if #available(iOS 26.0, *) { item.subtitle = large ? nil : subtitle }
        setNeedsLayout()
    }

    private func leading() {
        var all = items
        if leaves != .none {
            let action = UIAction { [weak self] _ in self?.back() }
            let b = leaves == .close
                ? UIBarButtonItem(systemItem: .close, primaryAction: action)
                : UIBarButtonItem(image: UIImage(systemName: "chevron.backward"), primaryAction: action)
            if leaves == .back { b.image = UIImage(systemName: "chevron.backward") }
            b.accessibilityLabel = leaves == .back ? "Back" : "Close"
            b.tintColor = Palette.ink
            all.insert(b, at: 0)
        }
        item.leftBarButtonItems = all
    }

    func fill(leading: [UIBarButtonItem], trailing: [UIBarButtonItem], middle: UIView?) {
        items = leading
        self.leading()
        item.rightBarButtonItems = trailing
        if item.titleView !== middle { item.titleView = middle }
        setNeedsLayout()
    }

    /// The scroll view, on up under the status bar; what's in it starts and
    /// ends clear.
    func placeScroll() {
        guard let s = scroll else { return }
        var top: CGFloat = 0, bottom: CGFloat = 0
        if let w = window {
            // At the top of the app's area, not in a card lower down.
            let y = convert(CGPoint.zero, to: w).y
            if abs(y - w.safeAreaInsets.top) < 1 { top = w.safeAreaInsets.top }
            // And on down past the home indicator, unless the keyboard or a
            // tab bar ends it higher.
            let end = convert(CGPoint(x: 0, y: bounds.maxY), to: w).y
            let safe = w.safeAreaInsets.bottom
            if abs(end - (w.bounds.maxY - safe)) < 1 { bottom = safe }
        } else {
            (top, bottom) = (over, under)
        }
        let all = CGRect(x: 0, y: -top, width: bounds.width, height: bounds.height + top + bottom)
        if s.frame != all { s.frame = all }
        if bottom != under {
            s.contentInset.bottom += bottom - under
            s.verticalScrollIndicatorInsets.bottom = bottom
            under = bottom
        }
        if top != over {
            let atTop = s.contentOffset.y <= -s.contentInset.top + 1
            s.contentInset.top = top
            s.verticalScrollIndicatorInsets.top = top
            if atTop { s.contentOffset.y = -top }
            over = top
        }
        backdrop.frame = all
        // What holds it lets it out, as for `bleed:`.
        if top > 0 {
            clipsToBounds = false
            var up = superview
            while let v = up, !(v is UIWindow) { v.clipsToBounds = false; up = v.superview }
        }
    }

    /// A finger on the status bar's strip or the bar's still reaches it.
    override func point(inside p: CGPoint, with e: UIEvent?) -> Bool {
        super.point(inside: CGPoint(x: p.x, y: p.y < 0 && p.y >= -over ? 0 : p.y), with: e)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        placeScroll()
        let large = barStyle == "large"
        let shown = barStyle != "hidden"
        let clear = barStyle == "transparent"
        bar.isHidden = !shown
        let down: CGFloat = card && shown ? 12 : 0
        bar.frame = CGRect(x: 0, y: 2 + down, width: bounds.width, height: 50)
        if large, let s = scroll {
            if big.superview !== s { s.addSubview(big); s.addSubview(bigSub) }
            big.frame = CGRect(x: 16, y: 52 + down, width: bounds.width - 32, height: 42)
            bigSub.frame = CGRect(x: 16, y: 96 + down, width: bounds.width - 32, height: 22)
        } else {
            big.removeFromSuperview()
            bigSub.removeFromSuperview()
        }
        var bottom: CGFloat = shown ? bar.frame.maxY : 0
        if let s = search {
            // Where the layout left room for it (`twila-layout`'s Screen).
            let sub = subtitle != nil
            let y: CGFloat = !shown || clear ? 0 : large ? (sub ? 124 : 100) : (sub ? 66 : 50)
            s.frame = CGRect(x: 8, y: y + (clear ? 0 : down), width: bounds.width - 16, height: 48)
            bottom = s.frame.maxY
        }
        strip.frame = CGRect(x: 0, y: -over, width: bounds.width, height: max(1, over))
        edge(bottom: bottom, clear: clear)
        if scrolled == nil, let s = scroll {
            scrolled = s.observe(\.contentOffset, options: [.initial, .new]) { [weak self] s, _ in
                self?.moved(s)
            }
        }
        if let s = scroll { moved(s) }
        sendSubviewToBack(backdrop)
        bringSubviewToFront(strip)
        bringSubviewToFront(bar)
        if let s = search { bringSubviewToFront(s) }
    }

    private var edged = false
    private var effects: [UIInteraction] = []
    private weak var filling: UIScrollView?
    private var filled: NSKeyValueObservation?

    private func tell(_ s: UIScrollView) {
        guard abs(s.contentOffset.y - told) > 8 else { return }
        told = s.contentOffset.y
        scrolls()
    }

    /// A `bleed:` list or scroll view fills it: that one goes under the bar.
    func follow(_ s: UIScrollView) {
        if #available(iOS 26.0, *) {
            for case let i as UIScrollEdgeElementContainerInteraction in effects where i.scrollView !== s { i.scrollView = s }
        }
        guard filling !== s else { return }
        filling = s
        filled = s.observe(\.contentOffset) { [weak self] s, _ in self?.tell(s) }
    }

    /// What's behind the bar and the status bar as content goes under them.
    private func edge(bottom: CGFloat, clear: Bool) {
        if #available(iOS 26.0, *) {
            guard !edged, let s = scroll else { return }
            edged = true
            for v in [strip, bar] as [UIView] {
                let i = UIScrollEdgeElementContainerInteraction()
                i.scrollView = s
                i.edge = .top
                v.addInteraction(i)
                effects.append(i)
            }
            return
        }
        shade.isHidden = clear || bottom == 0
        if shade.superlayer == nil { layer.addSublayer(shade) }
        if let s = scroll { layer.insertSublayer(shade, above: s.layer) }
        let fade: CGFloat = 16
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        shade.frame = CGRect(x: 0, y: -over, width: bounds.width, height: over + bottom + 6 + fade)
        let c = (backgroundColor ?? .systemBackground).resolvedColor(with: traitCollection)
        shade.colors = [c.cgColor, c.cgColor, c.withAlphaComponent(0).cgColor]
        shade.locations = [0, NSNumber(value: Double((shade.frame.height - fade) / shade.frame.height)), 1]
        CATransaction.commit()
    }

    /// The shade shows as content reaches the bar, and a large title's
    /// small one as the big one goes under it.
    private func moved(_ s: UIScrollView) {
        tell(s)
        let y = s.contentOffset.y + s.adjustedContentInset.top
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        shade.opacity = Float(min(1, max(0, y / 12)))
        CATransaction.commit()
        let small = barStyle != "large" || y > 44
        let want = small ? title : ""
        if item.title != want { item.title = want }
    }
}

/// Sends what's typed in a screen's search field.
final class SearchDelegate: NSObject, UISearchBarDelegate {
    let changed: (String) -> Void
    init(_ changed: @escaping (String) -> Void) { self.changed = changed }
    func searchBar(_ bar: UISearchBar, textDidChange text: String) { changed(text) }
    func searchBarSearchButtonClicked(_ bar: UISearchBar) { bar.resignFirstResponder() }
}

/// A tappable field showing one line of text (a picker, a menu), inset as
/// the layout measured it.
final class LabelButton: UIControl {
    let label = UILabel()

    init(centered: Bool) {
        super.init(frame: .zero)
        label.font = kfont(16)
        label.textColor = Palette.ink
        label.textAlignment = centered ? .center : .natural
        addSubview(label)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        label.frame = bounds.insetBy(dx: 12, dy: 0)
    }
}

/// A text field with the inner padding the layout measured (12 by 10).
/// A field's error under it: this size and gap (twila-layout's
/// `FIELD_ERROR_FONT` and `FIELD_ERROR_GAP`).
enum FieldError {
    static let font: CGFloat = 13
    static let gap: CGFloat = 4
}

/// `TextField`: its box, and its `error:` under it.
final class TwilaField: UIView, UITextFieldDelegate {
    let field = PaddedField()
    let message = UILabel()
    /// The return key was pressed.
    var returned: (() -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        message.numberOfLines = 0
        message.isHidden = true
        message.isAccessibilityElement = false
        field.delegate = self
        addSubview(field)
        addSubview(message)
    }

    required init?(coder: NSCoder) { fatalError() }

    convenience init() { self.init(frame: .zero) }

    override func layoutSubviews() {
        super.layoutSubviews()
        var h: CGFloat = 0
        if !message.isHidden {
            h = ceil(message.sizeThatFits(CGSize(width: bounds.width, height: .greatestFiniteMagnitude)).height)
        }
        let box = bounds.height - (h > 0 ? h + FieldError.gap : 0)
        field.frame = CGRect(x: 0, y: 0, width: bounds.width, height: max(0, box))
        message.frame = CGRect(x: 0, y: box + FieldError.gap, width: bounds.width, height: h)
    }

    func textFieldShouldReturn(_: UITextField) -> Bool {
        returned?()
        return false
    }

    /// Whether another field follows: the return key says Next, else Done.
    /// Number pads have no return key: a bar above them does its job.
    func textFieldDidBeginEditing(_ f: UITextField) {
        let more = next() != nil
        f.returnKeyType = more ? .next : .done
        if [.numberPad, .decimalPad, .phonePad].contains(f.keyboardType) {
            let bar = UIToolbar(frame: CGRect(x: 0, y: 0, width: 320, height: 44))
            let go = UIBarButtonItem(
                title: more ? "Next" : "Done", style: more ? .plain : .done, target: self,
                action: #selector(pressedReturn))
            bar.items = [UIBarButtonItem(systemItem: .flexibleSpace), go]
            bar.sizeToFit()
            f.inputAccessoryView = bar
        } else {
            f.inputAccessoryView = nil
        }
        f.reloadInputViews()
    }

    @objc private func pressedReturn() { returned?() }

    /// The next field on this screen, in the order they're written.
    func next() -> TwilaField? {
        var screen: UIView? = superview
        while let s = screen, !(s is ScreenView), s.superview != nil { screen = s.superview }
        guard let root = screen else { return nil }
        var all: [TwilaField] = []
        func walk(_ v: UIView) {
            if let f = v as? TwilaField {
                if !f.isHidden { all.append(f) }
                return
            }
            for c in v.subviews where !c.isHidden { walk(c) }
        }
        walk(root)
        guard let i = all.firstIndex(where: { $0 === self }), i + 1 < all.count else { return nil }
        return all[i + 1]
    }
}

final class PaddedField: UITextField {
    override func textRect(forBounds b: CGRect) -> CGRect { b.insetBy(dx: 12, dy: 0) }
    override func editingRect(forBounds b: CGRect) -> CGRect { b.insetBy(dx: 12, dy: 0) }
    override func placeholderRect(forBounds b: CGRect) -> CGRect { b.insetBy(dx: 12, dy: 0) }
}

final class InsetLabel: UILabel {
    var inset: CGFloat = 0 { didSet { setNeedsDisplay() } }
    override func drawText(in rect: CGRect) {
        super.drawText(in: rect.insetBy(dx: inset, dy: inset))
    }
}

/// A game's canvas: black where the game's area doesn't reach. A whole
/// screen's (`fill`) runs that black on under the status bar and the home
/// indicator, so the game sits edge to edge rather than in a frame of the
/// app's background. Its area stays in the safe area, clear of both.
final class TwilaCanvasBox: TwilaBox {
    private let bleed = UIView()
    var bleeds = false {
        didSet {
            bleed.isHidden = !bleeds
            setNeedsLayout()
        }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        bleed.backgroundColor = .black
        bleed.isHidden = true
        bleed.isUserInteractionEnabled = false
        addSubview(bleed)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        sendSubviewToBack(bleed)
        let safe = window?.safeAreaInsets ?? .zero
        bleed.frame = bounds.inset(by: UIEdgeInsets(
            top: -safe.top, left: -safe.left, bottom: -safe.bottom, right: -safe.right))
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        setNeedsLayout()
    }
}

/// A multi-line field that reports each change.
final class TwilaTextArea: UITextView, UITextViewDelegate {
    var changed: ((String) -> Void)?
    private let hint = UILabel()
    var placeholder = "" {
        didSet { hint.text = placeholder }
    }

    override var text: String! {
        didSet { hint.isHidden = !(text ?? "").isEmpty }
    }

    init() {
        super.init(frame: .zero, textContainer: nil)
        delegate = self
        hint.textColor = Palette.muted
        hint.font = kfont(16)
        addSubview(hint)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        let inset = textContainerInset
        let pad = textContainer.lineFragmentPadding
        hint.frame = CGRect(
            x: inset.left + pad, y: inset.top,
            width: max(0, bounds.width - inset.left - inset.right - 2 * pad), height: 20)
    }

    func textViewDidChange(_ t: UITextView) {
        hint.isHidden = !t.text.isEmpty
        changed?(t.text)
    }
}

/// A checkbox (a square that fills when on) or a switch, with its label.
final class TwilaCheck: UIControl {
    let label = UILabel()
    private let box = UIImageView()
    private let toggle: UISwitch?
    var changed: ((Bool) -> Void)?
    var on = false {
        didSet {
            toggle?.isOn = on
            recolour()
            box.image = UIImage(systemName: on ? "checkmark.square.fill" : "square")
        }
    }

    init(toggle isToggle: Bool) {
        toggle = isToggle ? UISwitch() : nil
        super.init(frame: .zero)
        label.font = kfont(16)
        label.textColor = Palette.ink
        addSubview(label)
        if let t = toggle {
            t.onTintColor = Palette.primary
            recolour()
            addSubview(t)
            t.addAction(UIAction { [weak self] _ in
                guard let self else { return }
                self.on = t.isOn
                self.changed?(t.isOn)
            }, for: .valueChanged)
        } else {
            box.tintColor = Palette.primary
            box.contentMode = .scaleAspectFit
            addSubview(box)
            on = false
            addAction(UIAction { [weak self] _ in self?.flip() }, for: .touchUpInside)
        }
    }

    required init?(coder: NSCoder) { fatalError() }

    /// The white knob would vanish on a track as light: there it takes the
    /// colour of words on the primary.
    private func recolour() {
        var white: CGFloat = 0
        Palette.primary.resolvedColor(with: traitCollection).getWhite(&white, alpha: nil)
        toggle?.thumbTintColor = on && white > 0.8 ? Palette.onPrimary : nil
    }

    /// What a tap does: the control changes and says so.
    func flip() {
        on.toggle()
        changed?(on)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if let t = toggle {
            recolour()
            // A switch: the label, then the switch at the far end.
            // The size the switch draws at: since iOS 26 its intrinsic
            // size is a little narrower than what it draws, and the switch
            // ran past the right edge.
            let size = t.sizeThatFits(.zero)
            t.frame = CGRect(
                x: bounds.width - size.width, y: (bounds.height - size.height) / 2,
                width: size.width, height: size.height)
            label.frame = CGRect(x: 0, y: 0, width: max(0, bounds.width - size.width - 12), height: bounds.height)
        } else {
            // A checkbox: the box, then its label.
            box.frame = CGRect(x: 4, y: (bounds.height - 24) / 2, width: 24, height: 24)
            label.frame = CGRect(x: 40, y: 0, width: max(0, bounds.width - 40), height: bounds.height)
        }
    }
}

/// `Skeleton(lines:)`: grey bars where text will be, the last one shorter,
/// pulsing (still, with Reduce Motion on). VoiceOver says "Loading".
final class TwilaSkeleton: UIView {
    var lines = 1 { didSet { setNeedsLayout() } }
    private var bars: [UIView] = []

    override init(frame: CGRect) {
        super.init(frame: frame)
        isAccessibilityElement = true
        accessibilityLabel = "Loading"
        accessibilityTraits = .updatesFrequently
    }

    required init?(coder: NSCoder) { fatalError() }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        layer.removeAllAnimations()
        guard window != nil, !UIAccessibility.isReduceMotionEnabled else { return }
        let a = CABasicAnimation(keyPath: "opacity")
        a.fromValue = 1
        a.toValue = 0.45
        a.duration = 0.8
        a.autoreverses = true
        a.repeatCount = .infinity
        a.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        layer.add(a, forKey: "pulse")
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        while bars.count < lines {
            let b = UIView()
            b.backgroundColor = Palette.line
            b.layer.cornerRadius = 6
            addSubview(b)
            bars.append(b)
        }
        while bars.count > lines { bars.removeLast().removeFromSuperview() }
        let line: CGFloat = 16, gap: CGFloat = 8
        for (i, b) in bars.enumerated() {
            let last = i == lines - 1 && lines > 1
            b.frame = CGRect(x: 0, y: CGFloat(i) * (line + gap), width: bounds.width * (last ? 0.6 : 1), height: line)
        }
    }
}

/// `Stepper`: its label, then the system's − and + at the far end.
final class TwilaStepper: UIView {
    let label = UILabel()
    let stepper = UIStepper()

    override init(frame: CGRect) {
        super.init(frame: frame)
        label.font = kfont(16)
        label.textColor = Palette.ink
        label.numberOfLines = 0
        stepper.maximumValue = 100
        addSubview(label)
        addSubview(stepper)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        let size = stepper.intrinsicContentSize
        stepper.frame = CGRect(
            x: bounds.width - size.width, y: (bounds.height - size.height) / 2,
            width: size.width, height: size.height)
        label.frame = CGRect(x: 0, y: 0, width: max(0, bounds.width - size.width - 8), height: bounds.height)
    }
}

/// A drag down from a presented screen's top bar, to close it: it starts
/// only in the top 64 points and only moving down, so it doesn't fight the
/// screen's own scrolling.
final class DismissPan: UIPanGestureRecognizer, UIGestureRecognizerDelegate {
    private let action: (UIPanGestureRecognizer) -> Void
    /// An expandable sheet: dragging up starts it too.
    var rises = false

    init(_ action: @escaping (UIPanGestureRecognizer) -> Void) {
        self.action = action
        super.init(target: nil, action: nil)
        addTarget(self, action: #selector(fire))
        delegate = self
    }

    @objc private func fire() { action(self) }

    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let v = view else { return false }
        let v0 = velocity(in: v)
        let vertical = rises ? abs(v0.y) > abs(v0.x) : v0.y > abs(v0.x)
        return location(in: v).y < 64 && vertical
    }

    /// The screen's scroll view sees the same touches; this drag still runs.
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
        true
    }
}

/// A tap that runs a closure.
/// A view's `menu:`: hands the system its items when it opens.
final class ContextMenu: NSObject, UIContextMenuInteractionDelegate {
    let items: () -> UIMenu?
    init(_ items: @escaping () -> UIMenu?) { self.items = items }

    func contextMenuInteraction(_ interaction: UIContextMenuInteraction,
                                configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
        guard items() != nil else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self] _ in self?.items() }
    }
}

/// A recognizer of any kind that calls back with itself.
func recognize<G: UIGestureRecognizer>(_ type: G.Type, _ action: @escaping (UIGestureRecognizer) -> Void) -> G {
    let g = G(target: nil, action: nil)
    let target = RecognizerTarget(action)
    g.addTarget(target, action: #selector(RecognizerTarget.fire(_:)))
    objc_setAssociatedObject(g, &RecognizerTarget.key, target, .OBJC_ASSOCIATION_RETAIN)
    return g
}

final class RecognizerTarget: NSObject {
    nonisolated(unsafe) static var key = 0
    let action: (UIGestureRecognizer) -> Void
    init(_ action: @escaping (UIGestureRecognizer) -> Void) { self.action = action }
    @objc func fire(_ g: UIGestureRecognizer) { action(g) }
}

final class TapRecognizer: UITapGestureRecognizer, UIGestureRecognizerDelegate {
    private let action: () -> Void

    init(_ action: @escaping () -> Void) {
        self.action = action
        super.init(target: nil, action: nil)
        addTarget(self, action: #selector(fire))
        cancelsTouchesInView = false
        delegate = self
    }

    @objc private func fire() { action() }

    /// A component tapped as a whole gives under the finger (ADR-062).
    var presses = false
    private var down = false
    private var waiting: DispatchWorkItem?

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        super.touchesBegan(touches, with: event)
        guard presses, waiting == nil, !down else { return }
        // A moment first: a scroll that starts here isn't a press.
        let work = DispatchWorkItem { [weak self] in self?.press(true) }
        waiting = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05, execute: work)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        // Quicker than that moment is still a press.
        if presses, !down, state != .failed, waiting != nil { press(true) }
        super.touchesEnded(touches, with: event)
    }

    override func reset() {
        super.reset()
        waiting?.cancel()
        waiting = nil
        if down { press(false) }
    }

    /// Added to what the view's own `scale:` and `opacity:` say, on the
    /// layer, so neither has to know about the other.
    private func press(_ on: Bool) {
        guard let v = view, down != on else { return }
        down = on
        let small = min(0.08, 8 / max(v.bounds.width, v.bounds.height, 1))
        func play(_ path: String, _ depth: CGFloat) {
            let a: CABasicAnimation
            if on {
                a = CABasicAnimation(keyPath: path)
                a.duration = 0.09
                a.fromValue = 0
                a.toValue = -depth
                a.timingFunction = CAMediaTimingFunction(name: .easeOut)
                a.fillMode = .forwards
                a.isRemovedOnCompletion = false
            } else {
                let spring = CASpringAnimation(keyPath: path)
                spring.stiffness = 420
                spring.damping = 18
                spring.duration = spring.settlingDuration
                spring.fromValue = -depth
                spring.toValue = 0
                a = spring
            }
            a.isAdditive = true
            v.layer.add(a, forKey: "twila.press.\(path)")
        }
        if !UIAccessibility.isReduceMotionEnabled { play("transform.scale", small) }
        play("opacity", 0.12)
    }

    /// The innermost thing tapped wins: a touch on a button, a field, or a
    /// view with its own `on tap` inside this one isn't this view's tap too
    /// (else a Button in a tappable card runs both).
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        var v = touch.view
        while let at = v, at !== view {
            if at is UIControl || at is UITextView { return false }
            if at.gestureRecognizers?.contains(where: { $0 is TapRecognizer }) == true { return false }
            v = at.superview
        }
        return true
    }
}

/// A sheet's content, presented with the system sheet.
final class SheetController: UIViewController, UIAdaptivePresentationControllerDelegate {
    private let content: UIView
    private let closed: () -> Void

    init(content: UIView, closed: @escaping () -> Void) {
        self.content = content
        self.closed = closed
        super.init(nibName: nil, bundle: nil)
        sheetPresentationController?.detents = [.medium(), .large()]
        presentationController?.delegate = self
    }

    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Palette.bg
        let scroll = UIScrollView(frame: view.bounds)
        scroll.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        content.removeFromSuperview()
        scroll.addSubview(content)
        scroll.contentSize = content.bounds.size
        view.addSubview(scroll)
    }

    func presentationControllerDidDismiss(_: UIPresentationController) { closed() }
}

/// Images by URL, cached in memory and on disk by `URLCache`.
/// `Image(source)`: a URL or an asset's name. Loaded off the main thread,
/// kept in memory and (from the web) on disk, and decoded no bigger than
/// the view needs.
enum ImageLoader {
    private static let memory: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.totalCostLimit = 64 << 20
        return c
    }()
    private static let work = DispatchQueue(label: "twila.images", qos: .userInitiated, attributes: .concurrent)
    private static let disk: URL = {
        let d = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("twila-images")
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }()

    static func cached(_ source: String) -> UIImage? { memory.object(forKey: source as NSString) }

    static func load(_ source: String, maxPixels: CGFloat, done: @escaping (UIImage?) -> Void) {
        func finish(_ data: Data?) {
            let image = data.flatMap { decode($0, maxPixels: maxPixels) }
            if let image {
                let cost = Int(image.size.width * image.size.height * image.scale * image.scale * 4)
                memory.setObject(image, forKey: source as NSString, cost: cost)
            }
            DispatchQueue.main.async { done(image) }
        }
        work.async {
            // A file the phone gave: a photo taken or picked.
            if source.hasPrefix("/") {
                return finish(try? Data(contentsOf: TwilaBridge.file(source)))
            }
            guard source.hasPrefix("http://") || source.hasPrefix("https://") else {
                // An asset, shipped with the app.
                let path = TwilaBridge.assetsDir.map { URL(fileURLWithPath: $0).appendingPathComponent(source) }
                return finish(path.flatMap { try? Data(contentsOf: $0) })
            }
            let file = disk.appendingPathComponent(hash(source))
            if let data = try? Data(contentsOf: file) { return finish(data) }
            guard let url = URL(string: source) else { return finish(nil) }
            var request = URLRequest(url: url)
            request.timeoutInterval = 15
            URLSession.shared.dataTask(with: request) { data, response, _ in
                let ok = (response as? HTTPURLResponse).map { (200..<300).contains($0.statusCode) } ?? false
                guard ok, let data else { return finish(nil) }
                // Written whole: a half-written picture is never read back.
                try? data.write(to: file, options: .atomic)
                work.async { finish(data) }
            }.resume()
        }
    }

    /// Decoded at most `maxPixels` on its longer side.
    private static func decode(_ data: Data, maxPixels: CGFloat) -> UIImage? {
        guard let src = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: max(64, maxPixels),
        ]
        guard let cg = CGImageSourceCreateThumbnailAtIndex(src, 0, options as CFDictionary) else { return nil }
        return UIImage(cgImage: cg, scale: UIScreen.main.scale, orientation: .up)
    }

    private static func hash(_ s: String) -> String {
        SHA256.hash(data: Data(s.utf8)).map { String(format: "%02x", $0) }.joined()
    }
}

/// `WebView`: links open inside it, other schemes (`tel:`, `mailto:`) in
/// their apps. `headers:` go with every page it opens on the site of its
/// `url` (same scheme, host and port), not only the first, and never to
/// another site (ADR-050).
final class TwilaWebView: WKWebView, WKNavigationDelegate {
    var headers: [(String, String)] = []
    /// The `url`'s origin: "https://www.youtube.com:443".
    var site: String?

    override init(frame: CGRect, configuration: WKWebViewConfiguration) {
        super.init(frame: frame, configuration: configuration)
        navigationDelegate = self
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    static func headers(_ text: String?) -> [(String, String)] {
        (text ?? "").split(separator: "\n").compactMap { line in
            guard let colon = line.firstIndex(of: ":") else { return nil }
            let name = line[..<colon].trimmingCharacters(in: .whitespaces)
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            return name.isEmpty ? nil : (name, value)
        }
    }

    static func origin(_ url: URL) -> String? {
        guard let scheme = url.scheme?.lowercased(), let host = url.host?.lowercased() else { return nil }
        let port = url.port ?? (scheme == "https" ? 443 : 80)
        return "\(scheme)://\(host):\(port)"
    }

    func withHeaders(_ r: URLRequest) -> URLRequest {
        var r = r
        for (name, value) in headers { r.setValue(value, forHTTPHeaderField: name) }
        return r
    }

    /// A page of its own site loaded without them: load it again with them.
    /// Only a GET: a form's POST would lose its body.
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        let r = action.request
        let main = action.targetFrame?.isMainFrame ?? true
        guard main, let url = r.url, let scheme = url.scheme?.lowercased() else { return decisionHandler(.allow) }
        // Other schemes go to their apps, but only when the person tapped
        // a link: a page can't open other apps (or their deep links) by itself.
        if !["http", "https", "about", "blob", "data"].contains(scheme) {
            if action.navigationType == .linkActivated, scheme != "file" { UIApplication.shared.open(url) }
            return decisionHandler(.cancel)
        }
        if !headers.isEmpty, site != nil, TwilaWebView.origin(url) == site,
           (r.httpMethod ?? "GET") == "GET",
           headers.contains(where: { r.value(forHTTPHeaderField: $0.0) != $0.1 }) {
            decisionHandler(.cancel)
            load(withHeaders(r))
            return
        }
        decisionHandler(.allow)
    }
}

/// `Map`: Apple's map around the app's center, with its pins (ADR-021).
/// The center and zoom come one at a time, so they're applied together at
/// the next layout. It reports where the person panned to (`moved`) and
/// which pin they tapped (`picked`); never a move the app made.
final class TwilaMap: UIView, MKMapViewDelegate {
    private let map = MKMapView()
    var moved: ((CLLocationCoordinate2D) -> Void)?
    var picked: ((Int) -> Void)?
    var picks = false
    var latitude = 0.0 { didSet { if latitude != oldValue { stale = true } } }
    var longitude = 0.0 { didSet { if longitude != oldValue { stale = true } } }
    var zoom = 14.0 { didSet { if zoom != oldValue { stale = true } } }
    var pins = "" { didSet { if pins != oldValue { placePins() } } }
    /// Places in order, with a line through them, under the pins.
    var route = "" { didSet { if route != oldValue { drawRoute() } } }
    /// The app's center or zoom changed since the map last moved there.
    private var stale = true { didSet { if stale { setNeedsLayout() } } }
    private var shown = false
    /// The person is dragging or pinching the map.
    private var touched = false

    /// A pin, and where it is in the app's list.
    final class Pin: MKPointAnnotation {
        var index = 0
        var color: UIColor?
    }

    init() {
        super.init(frame: .zero)
        map.delegate = self
        map.frame = bounds
        map.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        clipsToBounds = true
        addSubview(map)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard stale, bounds.width > 0, bounds.height > 0 else { return }
        stale = false
        // Twila's zoom counts 256-point tiles across the world, as Apple's
        // and Google's maps do: zoom 0 shows all of it in 256 points.
        let lngSpan = min(360, 360 * Double(bounds.width) / (256 * pow(2, zoom)))
        let latSpan = min(170, lngSpan * Double(bounds.height / bounds.width) * cos(latitude * .pi / 180))
        let center = CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
        guard CLLocationCoordinate2DIsValid(center) else { return }
        let region = MKCoordinateRegion(center: center, span: MKCoordinateSpan(latitudeDelta: latSpan, longitudeDelta: lngSpan))
        map.setRegion(map.regionThatFits(region), animated: shown)
        shown = true
    }

    private func drawRoute() {
        map.removeOverlays(map.overlays)
        let points: [CLLocationCoordinate2D] = route.split(separator: "\n").compactMap { line in
            let f = line.split(separator: "\t").compactMap { Double($0) }
            return f.count == 2 ? CLLocationCoordinate2D(latitude: f[0], longitude: f[1]) : nil
        }
        if points.count > 1 { map.addOverlay(MKPolyline(coordinates: points, count: points.count), level: .aboveRoads) }
    }

    func mapView(_: MKMapView, rendererFor overlay: MKOverlay) -> MKOverlayRenderer {
        guard let line = overlay as? MKPolyline else { return MKOverlayRenderer(overlay: overlay) }
        let r = MKPolylineRenderer(polyline: line)
        r.strokeColor = Palette.primary
        r.lineWidth = 4
        r.lineCap = .round
        r.lineJoin = .round
        return r
    }

    /// `Pin(color:)`: `#RRGGBB`, or the name of a color the theme doesn't set.
    private static func color(_ word: String) -> UIColor? {
        switch word {
        case "success": Palette.success
        case "danger", "error": Palette.danger
        case "warning": Palette.warn
        case "muted", "secondary": Palette.muted
        case "text", "ink": Palette.ink
        default: UIColor(hex: word) ?? Palette.named[word]
        }
    }

    private func placePins() {
        map.removeAnnotations(map.annotations.filter { $0 is Pin })
        let all: [Pin] = pins.split(separator: "\n").enumerated().compactMap { i, line in
            let f = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            guard f.count >= 3, let lat = Double(f[0]), let lng = Double(f[1]) else { return nil }
            let p = Pin()
            p.index = i
            p.coordinate = CLLocationCoordinate2D(latitude: lat, longitude: lng)
            p.title = f[2]
            if f.count > 3, !f[3].isEmpty { p.subtitle = f[3] }
            if f.count > 4 { p.color = Self.color(f[4]) }
            return p
        }
        map.addAnnotations(all)
    }

    func mapView(_ mapView: MKMapView, viewFor annotation: MKAnnotation) -> MKAnnotationView? {
        guard let pin = annotation as? Pin else { return nil }
        let v = mapView.dequeueReusableAnnotationView(withIdentifier: "pin") as? MKMarkerAnnotationView
            ?? MKMarkerAnnotationView(annotation: annotation, reuseIdentifier: "pin")
        v.annotation = annotation
        v.markerTintColor = pin.color ?? Palette.primary
        v.canShowCallout = true
        v.accessibilityTraits = picks ? .button : .none
        return v
    }

    func mapView(_ mapView: MKMapView, didSelect view: MKAnnotationView) {
        guard picks, let p = view.annotation as? Pin else { return }
        picked?(p.index)
    }

    func mapView(_ mapView: MKMapView, regionWillChangeAnimated animated: Bool) {
        // A move the person makes runs through the map's own gestures.
        let gestures = mapView.subviews.first?.gestureRecognizers ?? []
        if gestures.contains(where: { $0.state == .began || $0.state == .ended || $0.state == .changed }) {
            touched = true
        }
    }

    func mapView(_ mapView: MKMapView, regionDidChangeAnimated animated: Bool) {
        guard touched else { return }
        touched = false
        let c = mapView.centerCoordinate
        // Where the app thinks it is now, so the answer doesn't move it again.
        latitude = c.latitude
        longitude = c.longitude
        stale = false
        moved?(c)
    }
}

/// `Video`: the system player, with its controls, in the layout's frame.
/// It pauses when it leaves the screen.
final class TwilaVideo: UIView {
    private let player = AVQueuePlayer()
    private let vc = AVPlayerViewController()
    private var looper: AVPlayerLooper?
    private weak var owner: UIViewController?
    private var item: AVPlayerItem?

    var source: String? { didSet { if source != oldValue { load() } } }
    var autoplay = false { didSet { if autoplay != oldValue { load() } } }
    var loops = false { didSet { if loops != oldValue { load() } } }

    init(owner: UIViewController?) {
        self.owner = owner
        super.init(frame: .zero)
        vc.player = player
        vc.view.frame = bounds
        vc.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        vc.view.backgroundColor = .black
        clipsToBounds = true
        addSubview(vc.view)
    }

    required init?(coder: NSCoder) { fatalError() }

    /// Its address: a web one, a file the phone gave, or an asset.
    private var url: URL? {
        guard let s = source, !s.isEmpty else { return nil }
        if let u = URL(string: s), ["http", "https"].contains(u.scheme?.lowercased() ?? "") { return u }
        // A file the phone gave: a video filmed or picked.
        if s.hasPrefix("/") { return TwilaBridge.file(s) }
        guard let dir = TwilaBridge.assetsDir else { return nil }
        return URL(fileURLWithPath: dir).appendingPathComponent(s)
    }

    private func load() {
        looper = nil
        player.removeAllItems()
        guard let url else { return }
        let item = AVPlayerItem(url: url)
        self.item = item
        if loops {
            looper = AVPlayerLooper(player: player, templateItem: item)
        } else {
            player.insert(item, after: nil)
        }
        // Playing by itself, it starts muted: sound only when asked for.
        player.isMuted = autoplay
        if autoplay, window != nil { player.play() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            player.pause()
            vc.willMove(toParent: nil)
            vc.removeFromParent()
        } else {
            if let owner, vc.parent == nil {
                owner.addChild(vc)
                vc.didMove(toParent: owner)
            }
            if autoplay { player.play() }
        }
    }
}

/// `Image`: a soft pulse while it loads, the picture faded in, or a
/// picture glyph if it couldn't load.
final class TwilaImage: UIImageView {
    var source: String?
    private lazy var glyph: UIImageView = {
        let g = UIImageView(image: UIImage(systemName: "photo"))
        g.tintColor = Palette.muted
        g.contentMode = .scaleAspectFit
        g.isHidden = true
        addSubview(g)
        return g
    }()

    override init(frame: CGRect) {
        super.init(frame: frame)
        contentMode = .scaleAspectFill
        clipsToBounds = true
        accessibilityTraits = .image
    }

    required init?(coder: NSCoder) { fatalError() }

    private var sized: ((CGFloat) -> Void)?

    /// No `background:` of its own: the surface shows only while there's
    /// no picture.
    var placeholder = true

    override var image: UIImage? {
        didSet {
            if placeholder { backgroundColor = image == nil ? Palette.surface : nil }
        }
    }

    /// Runs `f` with the view's longer side in pixels, once it has a size.
    func whenSized(_ f: @escaping (CGFloat) -> Void) {
        sized = f
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if let f = sized, bounds.width > 0, bounds.height > 0 {
            sized = nil
            f(max(bounds.width, bounds.height) * (window?.screen.scale ?? 3))
        }
        let s = min(28, bounds.width / 2, bounds.height / 2)
        glyph.frame = CGRect(x: (bounds.width - s) / 2, y: (bounds.height - s) / 2, width: s, height: s)
    }

    /// Its picture is on the way.
    private(set) var waiting = false

    func loading() {
        waiting = true
        image = nil
        glyph.isHidden = true
        guard !UIAccessibility.isReduceMotionEnabled else { return }
        let a = CABasicAnimation(keyPath: "opacity")
        a.fromValue = 1
        a.toValue = 0.55
        a.duration = 0.8
        a.autoreverses = true
        a.repeatCount = .infinity
        layer.add(a, forKey: "pulse")
    }

    func show(_ picture: UIImage, fade: Bool) {
        waiting = false
        layer.removeAnimation(forKey: "pulse")
        glyph.isHidden = true
        image = picture
        if fade, !UIAccessibility.isReduceMotionEnabled {
            let t = CATransition()
            t.duration = 0.2
            layer.add(t, forKey: "fade")
        }
    }

    func failed() {
        waiting = false
        layer.removeAnimation(forKey: "pulse")
        image = nil
        glyph.isHidden = false
    }
}

extension UIColor {
    /// `#RRGGBB` or `#AARRGGBB`.
    convenience init?(hex: String) {
        var s = hex.trimmingCharacters(in: .whitespaces)
        if s.hasPrefix("#") { s.removeFirst() }
        guard let v = UInt64(s, radix: 16), s.count == 6 || s.count == 8 else { return nil }
        let a = s.count == 8 ? CGFloat((v >> 24) & 0xFF) / 255 : 1
        self.init(
            red: CGFloat((v >> 16) & 0xFF) / 255, green: CGFloat((v >> 8) & 0xFF) / 255,
            blue: CGFloat(v & 0xFF) / 255, alpha: a)
    }
}

/// The built-in colors for light or dark mode, then the app theme's.
enum Palette {
    static var ink = UIColor.black
    static var muted = UIColor.gray
    static var line = UIColor.lightGray
    static var surface = UIColor.white
    static var bg = UIColor.white
    static var field = UIColor.white
    static var primary = UIColor.systemGreen
    static var onPrimary = UIColor.white
    static var danger = UIColor.systemRed
    static var success = UIColor.systemGreen
    static var warn = UIColor.systemOrange
    static var infoBg = UIColor.white
    static var errorBg = UIColor.white
    static var successBg = UIColor.white
    static var warnBg = UIColor.white
    /// Theme colors by name (`.mine`), for backgrounds and text.
    static var named: [String: UIColor] = [:]
    /// The phone's text size setting: 1 as designed (dynamic type).
    static var textScale: CGFloat = 1

    static func apply(dark: Bool, theme: String) {
        func c(_ light: String, _ d: String) -> UIColor { UIColor(hex: dark ? d : light)! }
        ink = c("#1D1D1B", "#ECEAE4")
        muted = c("#6B6A66", "#A8A6A0")
        line = c("#E4E2DC", "#3A3936")
        surface = c("#F7F6F3", "#232322")
        bg = c("#FFFFFF", "#121212")
        field = c("#FFFFFF", "#1C1C1B")
        primary = c("#0B6E4F", "#3DDC97")
        onPrimary = c("#FFFFFF", "#00311B")
        danger = c("#B3261E", "#F2B8B5")
        success = c("#1E7A46", "#7DD3A0")
        warn = c("#8A5A00", "#F5C26B")
        infoBg = c("#EEF4FF", "#1E2A3D")
        errorBg = c("#FDECEA", "#3B1F1D")
        successBg = c("#E6F4EA", "#1C3326")
        warnBg = c("#FFF4E0", "#3A2E14")
        named = [:]
        for line in theme.split(separator: "\n") {
            let parts = line.trimmingCharacters(in: .whitespaces).split(separator: " ")
            guard parts.count == 2, let col = UIColor(hex: String(parts[1])) else { continue }
            named[String(parts[0])] = col
            switch parts[0] {
            case "primary": primary = col
            case "danger", "error": danger = col
            case "success": success = col
            case "warning": warn = col
            case "muted", "secondary": muted = col
            case "text", "ink": ink = col
            case "background": bg = col; field = col
            case "surface": surface = col
            case "line", "border": self.line = col
            case "onPrimary": onPrimary = col
            default: break
            }
        }
    }
}

/// A `Tabs` controller's delegate: reports the picked tab's index.
final class TabBarHandler: NSObject, UITabBarControllerDelegate {
    let picked: (Int) -> Void
    /// The tab showing, tapped again: true when that went back to the
    /// tab's first screen (`Tabs(stacks: true)`).
    let again: () -> Bool
    init(_ picked: @escaping (Int) -> Void, again: @escaping () -> Bool) {
        self.picked = picked
        self.again = again
    }
    func tabBarController(_ tc: UITabBarController, didSelect vc: UIViewController) {
        guard let i = tc.viewControllers?.firstIndex(of: vc) else { return }
        if !reselected { picked(i) }
        reselected = false
    }
    private var reselected = false

    /// The tab showing, tapped again: back to its first screen, or its
    /// content scrolls back to the top.
    func tabBarController(_ tc: UITabBarController, shouldSelect vc: UIViewController) -> Bool {
        if vc === tc.selectedViewController {
            reselected = true
            if !again(), let s = firstScroll(in: vc.view) {
                s.setContentOffset(CGPoint(x: 0, y: -s.adjustedContentInset.top), animated: true)
            }
        }
        return true
    }

    private func firstScroll(in v: UIView) -> UIScrollView? {
        var queue = [v]
        while !queue.isEmpty {
            let x = queue.removeFirst()
            if let s = x as? UIScrollView, !x.isHidden { return s }
            queue.append(contentsOf: x.subviews)
        }
        return nil
    }
}

/// A system font at `size` points, scaled by the phone's text size setting
/// (dynamic type), as layout measured it.
func kfont(_ size: CGFloat, weight: UIFont.Weight = .regular) -> UIFont {
    .systemFont(ofSize: size * Palette.textScale, weight: weight)
}

/// A `gradient(...)` background: under a view's children, as big as it.
/// `border:` with `dashed: true`: round the box it's in.
final class DashView: UIView {
    override class var layerClass: AnyClass { CAShapeLayer.self }
    var line: CAShapeLayer { layer as! CAShapeLayer }
    var corner: CGFloat = 0 { didSet { setNeedsLayout() } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        accessibilityIdentifier = "twila.dashes"
        isUserInteractionEnabled = false
        autoresizingMask = [.flexibleWidth, .flexibleHeight]
        line.fillColor = nil
        line.lineWidth = 1
        line.lineDashPattern = [5, 4]
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func layoutSubviews() {
        super.layoutSubviews()
        let box = bounds.insetBy(dx: 0.5, dy: 0.5)
        guard box.width > 0, box.height > 0 else { return }
        line.path = UIBezierPath(roundedRect: box, cornerRadius: corner).cgPath
    }
}

final class GradientView: UIView {
    override class var layerClass: AnyClass { CAGradientLayer.self }
    override init(frame: CGRect) {
        super.init(frame: frame)
        accessibilityIdentifier = "twila.gradient"
        isUserInteractionEnabled = false
        autoresizingMask = [.flexibleWidth, .flexibleHeight]
    }
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }
}
