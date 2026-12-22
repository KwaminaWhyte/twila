import UIKit

// Charts, rings and QR codes (ADR-042). The runtime works out what to draw
// (a chart's heights from 0 to 1, a QR code's modules); these views only
// draw it, in the view's `color:`.

/// Grows from 0 to 1 over 0.6 seconds the first time it's asked, unless
/// Reduce Motion is on; then calls `step` each frame.
final class GrowIn {
    private(set) var value: CGFloat = 0
    private var link: CADisplayLink?
    private var start: CFTimeInterval = 0
    private var started = false
    var step: (() -> Void)?

    func run() {
        guard !started else { return }
        started = true
        if UIAccessibility.isReduceMotionEnabled {
            value = 1
            step?()
            return
        }
        start = CACurrentMediaTime()
        link = CADisplayLink(target: self, selector: #selector(tick))
        link?.add(to: .main, forMode: .common)
    }

    @objc private func tick() {
        let t = min(1, (CACurrentMediaTime() - start) / 0.6)
        // Ease out: fast, then settling.
        value = CGFloat(1 - pow(1 - t, 3))
        step?()
        if t >= 1 {
            link?.invalidate()
            link = nil
        }
    }

    deinit { link?.invalidate() }
}

/// One of a chart's values for VoiceOver: "M", "120"; double tap picks it.
final class ChartPoint: UIAccessibilityElement {
    var activate: (() -> Bool)?
    override func accessibilityActivate() -> Bool { activate?() ?? false }
}

/// `Chart(values, labels:, style:, selection:)`: bars, a line or an area,
/// each value over its label. Tapping a bar or point sends its index (or
/// -1 to clear a pick) through `picked`. VoiceOver reads a summary, then
/// each value in turn.
final class TwilaChart: UIView {
    var values: [Double] = [] { didSet { changed() } }
    var heights: [Double] = [] { didSet { changed() } }
    var labels: [String] = [] { didSet { changed() } }
    var style = "bar" { didSet { changed() } }
    var selection = -1 { didSet { changed() } }
    var selects = false { didSet { changed() } }
    var tint: UIColor = Palette.primary { didSet { setNeedsDisplay() } }
    var says: String? { didSet { speak() } }
    var hint: String? { didSet { speak() } }
    var picked: ((Int) -> Void)?
    private let grow = GrowIn()

    static let labelRow: CGFloat = 20

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        contentMode = .redraw
        grow.step = { [weak self] in self?.setNeedsDisplay() }
        addGestureRecognizer(TapRecognizer { [weak self] in self?.tapped() })
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil, !values.isEmpty { grow.run() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        speak()
    }

    private func changed() {
        if window != nil, !values.isEmpty { grow.run() }
        setNeedsDisplay()
        speak()
    }

    private var plot: CGRect {
        var r = bounds
        if !labels.isEmpty { r.size.height -= Self.labelRow }
        // Room above the top value, and for a point's dot.
        return r.inset(by: UIEdgeInsets(top: 6, left: 0, bottom: style == "bar" ? 0 : 6, right: 0))
    }

    private var slot: CGFloat { bounds.width / CGFloat(max(1, values.count)) }

    /// Where value `i` is drawn: its bar, or a box round its point.
    private func mark(_ i: Int) -> CGRect {
        let p = plot
        let h = CGFloat(i < heights.count ? heights[i] : 0) * p.height
        if style == "bar" {
            return CGRect(x: slot * (CGFloat(i) + 0.2), y: p.maxY - h, width: slot * 0.6, height: h)
        }
        let c = CGPoint(x: slot * (CGFloat(i) + 0.5), y: p.maxY - h)
        return CGRect(x: c.x - slot / 2, y: c.y - 22, width: slot, height: 44)
    }

    override func draw(_ rect: CGRect) {
        guard let g = UIGraphicsGetCurrentContext() else { return }
        let p = plot
        // The line the values stand on, so a chart of zeros still reads as one.
        Palette.line.setFill()
        UIRectFill(CGRect(x: 0, y: p.maxY - 1, width: bounds.width, height: 1))
        if values.isEmpty {
            let style = NSMutableParagraphStyle()
            style.alignment = .center
            let words = "No data yet" as NSString
            let attrs: [NSAttributedString.Key: Any] = [.font: kfont(14), .foregroundColor: Palette.muted, .paragraphStyle: style]
            let h = words.size(withAttributes: attrs).height
            words.draw(in: CGRect(x: 0, y: p.midY - h / 2, width: bounds.width, height: h), withAttributes: attrs)
            return
        }
        let k = grow.value
        // A pick past the end (the values changed) is no pick.
        let dim = values.indices.contains(selection) && style == "bar"
        if style == "bar" {
            for i in values.indices {
                var r = mark(i)
                r.size.height *= k
                r.origin.y = p.maxY - r.height
                guard r.height > 0 else { continue }
                let radius = min(6, r.width / 2, r.height)
                let path = UIBezierPath(roundedRect: r, byRoundingCorners: [.topLeft, .topRight],
                                        cornerRadii: CGSize(width: radius, height: radius))
                (dim && i != selection ? tint.withAlphaComponent(0.35) : tint).setFill()
                path.fill()
            }
        } else {
            let pts = values.indices.map { i -> CGPoint in
                let r = mark(i)
                return CGPoint(x: r.midX, y: r.midY)
            }
            // The line draws from left to right as it grows in.
            g.saveGState()
            g.clip(to: CGRect(x: 0, y: 0, width: bounds.width * k, height: bounds.height))
            let line = UIBezierPath()
            for (i, q) in pts.enumerated() {
                if i == 0 { line.move(to: q) } else { line.addLine(to: q) }
            }
            if style == "area", let first = pts.first, let last = pts.last {
                let fill = line.copy() as! UIBezierPath
                fill.addLine(to: CGPoint(x: last.x, y: p.maxY))
                fill.addLine(to: CGPoint(x: first.x, y: p.maxY))
                fill.close()
                tint.withAlphaComponent(0.18).setFill()
                fill.fill()
            }
            tint.setStroke()
            line.lineWidth = 2.5
            line.lineJoinStyle = .round
            line.lineCapStyle = .round
            line.stroke()
            if selection >= 0, selection < pts.count {
                let q = pts[selection]
                let dot = UIBezierPath(arcCenter: q, radius: 5, startAngle: 0, endAngle: .pi * 2, clockwise: true)
                Palette.bg.setStroke()
                dot.lineWidth = 4
                dot.stroke()
                tint.setFill()
                dot.fill()
            }
            g.restoreGState()
        }
        guard !labels.isEmpty else { return }
        let style = NSMutableParagraphStyle()
        style.alignment = .center
        style.lineBreakMode = .byClipping
        let attrs: [NSAttributedString.Key: Any] = [.font: kfont(12), .foregroundColor: Palette.muted, .paragraphStyle: style]
        for i in values.indices where i < labels.count {
            let r = CGRect(x: slot * CGFloat(i), y: bounds.height - Self.labelRow + 4, width: slot, height: Self.labelRow - 4)
            (labels[i] as NSString).draw(in: r, withAttributes: attrs)
        }
    }

    private func tapped() {
        guard selects, !values.isEmpty, let t = gestureRecognizers?.first else { return }
        let x = t.location(in: self).x
        let i = min(values.count - 1, max(0, Int(x / slot)))
        picked?(i == selection ? -1 : i)
    }

    private static func number(_ v: Double) -> String {
        let r = (v * 100).rounded() / 100
        return r == r.rounded() ? String(Int(r)) : String(r)
    }

    /// VoiceOver: the chart as a whole, then each value.
    private func speak() {
        isAccessibilityElement = false
        let n = values.count
        let what = style == "bar" ? (n == 1 ? "bar" : "bars") : (n == 1 ? "point" : "points")
        let whole = UIAccessibilityElement(accessibilityContainer: self)
        whole.accessibilityLabel = says ?? "Chart"
        whole.accessibilityValue = n == 0 ? "no values"
            : "\(n) \(what), lowest \(Self.number(values.min() ?? 0)), highest \(Self.number(values.max() ?? 0))"
        whole.accessibilityHint = hint
        whole.accessibilityFrameInContainerSpace = CGRect(x: 0, y: 0, width: bounds.width, height: min(bounds.height, 1))
        var items: [Any] = [whole]
        for i in values.indices {
            let e = ChartPoint(accessibilityContainer: self)
            e.accessibilityLabel = i < labels.count ? labels[i] : String(i + 1)
            e.accessibilityValue = Self.number(values[i])
            var traits: UIAccessibilityTraits = selects ? .button : .staticText
            if i == selection { traits.insert(.selected) }
            e.accessibilityTraits = traits
            var r = mark(i)
            if style == "bar" { r = CGRect(x: slot * CGFloat(i), y: 0, width: slot, height: bounds.height) }
            e.accessibilityFrameInContainerSpace = r
            if selects {
                e.activate = { [weak self] in
                    guard let self else { return false }
                    self.picked?(i == self.selection ? -1 : i)
                    return true
                }
            }
            items.append(e)
        }
        accessibilityElements = items
    }
}

/// `Progress(value, style:, label:)`: the platform's bar, or a ring that
/// fills clockwise from the top with its label in the middle.
final class TwilaProgress: UIView {
    var value: Double = 0 { didSet { update() } }
    var ring = false { didSet { if ring != oldValue { restyle() } } }
    var label: String? { didSet { update() } }
    var says: String? { didSet { update() } }
    var tint: UIColor = Palette.primary { didSet { update() } }

    private let bar = UIProgressView(progressViewStyle: .default)
    private let track = CAShapeLayer()
    private let arc = CAShapeLayer()
    private let words = UILabel()
    private let grow = GrowIn()
    /// The Mac's own bar takes no color, so there the layers draw it.
    #if targetEnvironment(macCatalyst)
    private let drawn = true
    #else
    private let drawn = false
    #endif

    override init(frame: CGRect) {
        super.init(frame: frame)
        bar.frame = bounds
        bar.autoresizingMask = [.flexibleWidth, .flexibleTopMargin, .flexibleBottomMargin]
        bar.isAccessibilityElement = false
        addSubview(bar)
        for l in [track, arc] {
            l.fillColor = nil
            l.lineCap = .round
            layer.addSublayer(l)
        }
        words.textAlignment = .center
        words.numberOfLines = 2
        words.adjustsFontSizeToFitWidth = true
        words.minimumScaleFactor = 0.6
        words.isAccessibilityElement = false
        addSubview(words)
        isAccessibilityElement = true
        grow.step = { [weak self] in self?.update() }
        restyle()
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil, ring { grow.run() }
    }

    private func restyle() {
        bar.isHidden = ring || drawn
        track.isHidden = !ring && !drawn
        words.isHidden = !ring
        if ring, window != nil { grow.run() }
        setNeedsLayout()
        update()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        bar.frame = CGRect(x: 0, y: (bounds.height - 4) / 2, width: bounds.width, height: 4)
        let side = min(bounds.width, bounds.height)
        let thick = ring ? max(4, side * 0.08) : 4
        let r = (side - thick) / 2
        let c = CGPoint(x: bounds.midX, y: bounds.midY)
        let path: CGPath
        if ring {
            path = UIBezierPath(arcCenter: c, radius: r, startAngle: -.pi / 2, endAngle: .pi * 1.5, clockwise: true).cgPath
        } else {
            let line = CGMutablePath()
            line.move(to: CGPoint(x: thick / 2, y: c.y))
            line.addLine(to: CGPoint(x: max(thick / 2, bounds.width - thick / 2), y: c.y))
            path = line
        }
        for l in [track, arc] {
            l.frame = bounds
            l.path = path
            l.lineWidth = thick
        }
        words.frame = bounds.insetBy(dx: thick + side * 0.12, dy: thick + side * 0.12)
        words.font = kfont(max(11, side * 0.12), weight: .semibold)
    }

    private func update() {
        let x = min(1, max(0, value))
        bar.progressTintColor = tint
        bar.progress = Float(x)
        track.strokeColor = Palette.line.cgColor
        arc.strokeColor = tint.cgColor
        CATransaction.begin()
        // Its first fill follows the grow; later ones ease there.
        CATransaction.setDisableActions(grow.value < 1)
        arc.strokeEnd = CGFloat(x) * (ring ? grow.value : 1)
        arc.isHidden = ring ? false : !drawn || x == 0
        CATransaction.commit()
        let pct = "\(Int((x * 100).rounded()))%"
        words.text = label ?? pct
        words.textColor = Palette.ink
        accessibilityLabel = says ?? label
        accessibilityValue = pct
        accessibilityTraits = .updatesFrequently
    }
}

/// `Path(points)`: the line the runtime worked out, as SVG commands
/// (`M`, `L`, `Q` and `Z`, between spaces). Touches go through it.
final class TwilaPath: UIView {
    override class var layerClass: AnyClass { CAShapeLayer.self }
    var shape: CAShapeLayer { layer as! CAShapeLayer }
    var d = "" { didSet { if d != oldValue { shape.path = Self.read(d) } } }
    var tint: UIColor = Palette.ink { didSet { colors() } }
    var inside: UIColor? { didSet { colors() } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        shape.lineWidth = 2
        shape.lineCap = .round
        shape.lineJoin = .round
        colors()
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (p: TwilaPath, _) in p.colors() }
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    private func colors() {
        shape.strokeColor = tint.resolvedColor(with: traitCollection).cgColor
        shape.fillColor = inside?.resolvedColor(with: traitCollection).cgColor
    }

    static func read(_ d: String) -> CGPath {
        let p = CGMutablePath()
        let w = d.split(separator: " ")
        var i = 0
        func point() -> CGPoint {
            defer { i += 2 }
            guard i + 1 < w.count, let x = Double(w[i]), let y = Double(w[i + 1]) else { return .zero }
            return CGPoint(x: x, y: y)
        }
        while i < w.count {
            let c = w[i]
            i += 1
            switch c {
            case "M": p.move(to: point())
            case "L": p.addLine(to: point())
            case "Q":
                let control = point()
                p.addQuadCurve(to: point(), control: control)
            case "Z": p.closeSubpath()
            default: break
            }
        }
        return p
    }
}

/// `QRCode(value)`: the runtime's modules (a line per row, `1` dark, the
/// quiet zone included), each a whole number of pixels so scanners read
/// crisp edges. The view's background shows round it.
final class TwilaQR: UIView {
    var modules = "" { didSet { if modules != oldValue { rows = modules.split(separator: "\n").map { Array($0.utf8) }; setNeedsDisplay() } } }
    var tint: UIColor = .black { didSet { setNeedsDisplay() } }
    private var rows: [[UInt8]] = []

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        contentMode = .redraw
        isAccessibilityElement = true
        accessibilityLabel = "QR code"
        accessibilityTraits = .image
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func draw(_ rect: CGRect) {
        let n = rows.count
        guard n > 0, let g = UIGraphicsGetCurrentContext() else { return }
        let scale = window?.screen.scale ?? UIScreen.main.scale
        let side = min(bounds.width, bounds.height)
        let cell = max(1 / scale, floor(side * scale / CGFloat(n)) / scale)
        let ox = ((bounds.width - cell * CGFloat(n)) * scale / 2).rounded() / scale
        let oy = ((bounds.height - cell * CGFloat(n)) * scale / 2).rounded() / scale
        g.setShouldAntialias(false)
        g.setFillColor(tint.cgColor)
        for (y, row) in rows.enumerated() {
            for (x, m) in row.enumerated() where m == UInt8(ascii: "1") {
                g.fill(CGRect(x: ox + CGFloat(x) * cell, y: oy + CGFloat(y) * cell, width: cell, height: cell))
            }
        }
    }
}
