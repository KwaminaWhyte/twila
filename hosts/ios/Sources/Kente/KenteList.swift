import UIKit

/// A Kente `List` as a `UICollectionView` (docs/03 §3). Showing a row calls
/// Rust synchronously, so the cell is filled before the frame is drawn: rows
/// never show up blank. A reused cell is patched, not rebuilt.
final class KenteList: UICollectionView, UICollectionViewDataSource {
    final class Cell: UICollectionViewCell {
        /// The Kente cell this shows, or -1.
        var kente = -1
        /// Its height, from the layout.
        var height: CGFloat = 44

        override func preferredLayoutAttributesFitting(
            _ attributes: UICollectionViewLayoutAttributes
        ) -> UICollectionViewLayoutAttributes {
            let a = super.preferredLayoutAttributesFitting(attributes)
            a.frame.size.height = height
            return a
        }
    }

    private let list: Int
    private unowned let renderer: UIKitRenderer
    private(set) var count = 0
    /// The first item's key, to tell items added at the end from older ones
    /// loaded above.
    private var head: String?
    /// `anchor: .bottom`: opens at the last item and follows new ones while
    /// the user is at the end.
    var bottom = false

    init(list: Int, renderer: UIKitRenderer) {
        self.list = list
        self.renderer = renderer
        var config = UICollectionLayoutListConfiguration(appearance: .plain)
        config.showsSeparators = false
        config.backgroundColor = .clear
        super.init(frame: .zero, collectionViewLayout: UICollectionViewCompositionalLayout.list(using: config))
        // Swiping a row shows its `swipeActions` (and Delete).
        config.trailingSwipeActionsConfigurationProvider = { [weak self] path in
            self?.swipeActions(path.item)
        }
        collectionViewLayout = UICollectionViewCompositionalLayout.list(using: config)
        backgroundColor = .clear
        dataSource = self
        keyboardDismissMode = .interactive
        register(Cell.self, forCellWithReuseIdentifier: "cell")
    }

    required init?(coder: NSCoder) { fatalError() }

    /// `swipeToDelete` or `swipeActions`: rows swipe.
    var swipeable = false

    /// `refresh:`: pulling down runs it; the spinner stops when it's done.
    var refreshable = false {
        didSet {
            guard refreshable != oldValue else { return }
            if refreshable {
                let r = UIRefreshControl()
                let list = self.list
                r.addAction(UIAction { [weak self] _ in
                    self?.renderer.send { KenteNative.refresh(list) }
                }, for: .valueChanged)
                refreshControl = r
            } else {
                refreshControl = nil
            }
        }
    }

    func refreshed() { refreshControl?.endRefreshing() }

    private func swipeActions(_ index: Int) -> UISwipeActionsConfiguration? {
        guard swipeable else { return nil }
        let list = self.list
        let actions = KenteNative.rowActions(list, index).enumerated().map { k, a in
            let action = UIContextualAction(style: a.1 == "destructive" ? .destructive : .normal, title: a.0) {
                [weak self] _, _, done in
                self?.renderer.send { KenteNative.rowAction(list, index, k) }
                done(true)
            }
            if a.1 == "primary" { action.backgroundColor = Palette.primary }
            return action
        }
        guard !actions.isEmpty else { return nil }
        // Buttons read left to right as written; UIKit lists them from the edge.
        let c = UISwipeActionsConfiguration(actions: actions.reversed())
        c.performsFirstActionWithFullSwipe = false
        return c
    }

    private var atEnd: Bool {
        contentOffset.y + bounds.height >= contentSize.height - 8
    }

    /// At the top, or pulled past it to refresh.
    private var atTop: Bool {
        contentOffset.y <= -adjustedContentInset.top + 8
    }

    func update(_ n: UIKitRenderer.Node) {
        let new = Int((n.props["count"] as? Double) ?? 0)
        let newHead = n.props["head"] as? String
        let old = count
        guard new != old || newHead != head else { return }
        let wasAtEnd = old == 0 || atEnd
        let oldHead = head
        count = new
        head = newHead
        let added = new - old
        if added > 0, old > 0, newHead == oldHead {
            // Added at the end: the rows on screen stay as they are.
            UIView.performWithoutAnimation {
                insertItems(at: (old..<new).map { IndexPath(item: $0, section: 0) })
            }
        } else if added > 0, old > 0, oldHead != nil, bottom || !atTop {
            // Items loaded above while the person reads further down (or
            // older messages above a chat): what's on screen stays put. At
            // the top, as after pulling to refresh, the new ones show.
            let before = contentSize.height
            reloadData()
            layoutIfNeeded()
            contentOffset.y += contentSize.height - before
        } else {
            reloadData()
        }
        if bottom, wasAtEnd, new > 0 {
            // Opening at the end: lay out from beyond it, so the first pass
            // doesn't fill rows at the top that are never shown.
            if old == 0 { contentOffset.y = 10_000_000 }
            layoutIfNeeded()
            scrollToItem(at: IndexPath(item: new - 1, section: 0), at: .bottom, animated: false)
        }
    }

    /// `KENTE_BENCH` scroll runs: called after each layout pass, which is
    /// what the next frame shows.
    var afterLayout: (() -> Void)?
    override func layoutSubviews() {
        super.layoutSubviews()
        afterLayout?()
    }

    func collectionView(_: UICollectionView, numberOfItemsInSection _: Int) -> Int { count }

    /// Time spent filling rows, for `KENTE_BENCH` launch reports.
    static var bindTime = 0.0
    func collectionView(_ cv: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
        let t0 = CACurrentMediaTime()
        defer { Self.bindTime += CACurrentMediaTime() - t0 }
        let cell = cv.dequeueReusableCell(withReuseIdentifier: "cell", for: path) as! Cell
        guard let ops = KenteNative.bindRow(list: list, index: path.item, recycled: cell.kente),
              ops.count >= 4
        else { return cell }
        let id = Int(UInt32(ops[0]) | UInt32(ops[1]) << 8 | UInt32(ops[2]) << 16 | UInt32(ops[3]) << 24)
        renderer.apply(ops, from: 4)
        cell.kente = id
        if let v = renderer.view(of: id) {
            if v.superview !== cell.contentView {
                v.removeFromSuperview()
                cell.contentView.subviews.forEach { $0.removeFromSuperview() }
                cell.contentView.addSubview(v)
            }
            cell.height = v.frame.height
        }
        return cell
    }
}

/// Scrolling measurements for the chat benchmark (docs/06 §2), with
/// `KENTE_BENCH=fling` or `KENTE_BENCH=scroll`. Every frame it checks for
/// frames that came late, and after each of the list's layout passes for
/// blank rows (any part of the list's window not covered by a filled
/// cell).
///
/// - `fling`: a robot flings toward the top 8 times a second, 3 runs from
///   the newest message to the first. Between flings the list slows as
///   UIKit's own fling does (`DecelerationRate.normal`); only the finger is
///   missing.
/// - `scroll`: a person flings to the first message; timed from the first
///   touch.
final class ScrollBench: NSObject {
    private let list: KenteList
    private let robot: Bool
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var started: CFTimeInterval = 0
    private var velocity: CGFloat = 0
    private var lastFling: CFTimeInterval = 0
    private var flings = 0
    private var frames = 0
    private var late = 0
    private var blank = 0
    private var run = 0
    private var busy: CFTimeInterval = 0
    private var worst: CFTimeInterval = 0
    /// A layout pass this frame left part of the window without rows.
    private var gap = false
    /// A run starts only from the newest message (`scroll`).
    private var armed = true
    private static var running: ScrollBench?

    private init(list: KenteList, robot: Bool) {
        self.list = list
        self.robot = robot
    }

    static func start(_ mode: String, list: KenteList) {
        let b = ScrollBench(list: list, robot: mode == "fling")
        running = b
        list.afterLayout = { [weak b] in
            guard let b, b.link != nil, !b.covered() else { return }
            b.gap = true
        }
        if b.robot {
            b.begin()
        } else {
            print("Kente: scroll bench: fling to the first message")
            list.panGestureRecognizer.addTarget(b, action: #selector(touched))
        }
    }

    @objc private func touched() {
        if link == nil, armed { begin() }
    }

    private func begin() {
        armed = false
        gap = false
        frames = 0; late = 0; blank = 0; flings = 0; busy = 0; worst = 0
        velocity = 0
        started = CACurrentMediaTime()
        last = 0
        let l = CADisplayLink(target: self, selector: #selector(frame(_:)))
        l.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        l.add(to: .main, forMode: .common)
        link = l
    }

    private var top: CGFloat { -list.adjustedContentInset.top }

    @objc private func frame(_ l: CADisplayLink) {
        let t0 = CACurrentMediaTime()
        if last > 0 {
            frames += 1
            let gap = l.timestamp - last
            if gap > (l.targetTimestamp - l.timestamp) * 1.5 { late += 1 }
        }
        let dt = last > 0 ? l.timestamp - last : 0
        last = l.timestamp
        if robot {
            if l.timestamp - lastFling >= 0.125 {
                velocity = -8000
                lastFling = l.timestamp
                flings += 1
            }
            var y = list.contentOffset.y + velocity * dt
            velocity *= pow(UIScrollView.DecelerationRate.normal.rawValue, dt * 1000)
            y = max(y, top)
            list.contentOffset.y = y
            list.layoutIfNeeded()
        }
        // What the last layout pass left for the frame now showing.
        if gap { blank += 1 }
        gap = false
        let took = CACurrentMediaTime() - t0
        busy += took
        worst = max(worst, took)
        if list.contentOffset.y <= top + 1 { finish() }
    }

    /// Every point of the list's window that has rows shows a filled cell.
    private func covered() -> Bool {
        let y0 = max(list.contentOffset.y, 0)
        let y1 = min(list.contentOffset.y + list.bounds.height, list.contentSize.height)
        var spans: [(CGFloat, CGFloat)] = []
        for case let c as KenteList.Cell in list.visibleCells {
            guard c.kente >= 0, !c.contentView.subviews.isEmpty, !c.isHidden else { continue }
            spans.append((c.frame.minY, c.frame.maxY))
        }
        spans.sort { $0.0 < $1.0 }
        var at = y0
        for (a, b) in spans where b > at {
            if a > at + 0.5 { return false }
            at = b
            if at >= y1 { return true }
        }
        return at >= y1 - 0.5
    }

    private func finish() {
        link?.invalidate()
        link = nil
        run += 1
        let secs = CACurrentMediaTime() - started
        let how = robot ? String(format: "after %d flings", flings) : "after the first touch"
        print(String(
            format: "Kente: %@ run %d: first message in %.2f s %@; %d frames, %d late (%.2f %%), %d with blank rows; bench work per frame %.2f ms avg, %.2f ms max",
            robot ? "fling" : "scroll", run, secs, how, frames, late,
            frames > 0 ? Double(late) / Double(frames) * 100 : 0, blank,
            frames > 0 ? busy / Double(frames) * 1000 : 0, worst * 1000))
        guard run < 3 else { return }
        // Back to the newest message for the next run.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [self] in
            list.scrollToItem(at: IndexPath(item: list.count - 1, section: 0), at: .bottom, animated: false)
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [self] in
                if robot {
                    begin()
                } else {
                    armed = true
                    print("Kente: scroll bench: again, fling to the first message")
                }
            }
        }
    }
}
