import UIKit

/// A Twila `List` as a `UICollectionView` (docs/03 §3). Showing a row calls
/// Rust synchronously, so the cell is filled before the frame is drawn: rows
/// never show up blank. A reused cell is patched, not rebuilt.
final class TwilaList: UICollectionView, UICollectionViewDataSource, UICollectionViewDelegate {
    final class Cell: UICollectionViewCell {
        /// The Twila cell this shows, or -1.
        var twila = -1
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
    /// `sections:`: where each section starts, and its title. Empty: one
    /// section with no header.
    private var starts: [Int] = []
    private var titles: [String] = []
    private var sectionsText = ""
    /// `columns:` and `gap:`: a grid of rows, `gap` points apart.
    private var columns = 1
    private var gap: CGFloat = 0
    /// `padding:`: round the rows, which scroll through it to the edge.
    private var pad: CGFloat = 0

    /// Row `path` as the item's index in the whole list.
    private func flat(_ path: IndexPath) -> Int {
        starts.isEmpty ? path.item : starts[path.section] + path.item
    }

    /// Scroll so row `i` shows, and draw it now (a driven tap reaching it).
    func reveal(_ i: Int) {
        guard i >= 0, i < count else { return }
        scrollToItem(at: path(of: i), at: .centeredVertically, animated: false)
        layoutIfNeeded()
    }

    /// The item at index `i` as a row in its section.
    private func path(of i: Int) -> IndexPath {
        guard let s = starts.lastIndex(where: { $0 <= i }) else { return IndexPath(item: i, section: 0) }
        return IndexPath(item: i - starts[s], section: s)
    }

    init(list: Int, renderer: UIKitRenderer) {
        self.list = list
        self.renderer = renderer
        super.init(frame: .zero, collectionViewLayout: UICollectionViewFlowLayout())
        collectionViewLayout = layout(headers: false)
        backgroundColor = .clear
        dataSource = self
        delegate = self
        keyboardDismissMode = .interactive
        register(Cell.self, forCellWithReuseIdentifier: "cell")
        // UIKit won't take a registration made while it asks for a view.
        _ = header
    }

    required init?(coder: NSCoder) { fatalError() }

    /// A plain list, with titles that stay at the top while their section
    /// scrolls under them.
    private func layout(headers: Bool) -> UICollectionViewLayout {
        if columns > 1 { return grid(headers: headers) }
        var config = UICollectionLayoutListConfiguration(appearance: .plain)
        config.showsSeparators = false
        config.backgroundColor = .clear
        config.headerMode = headers ? .supplementary : .none
        config.headerTopPadding = 0
        // Swiping a row shows its `swipeActions` (and Delete).
        config.trailingSwipeActionsConfigurationProvider = { [weak self] path in
            guard let self else { return nil }
            return self.swipeActions(self.flat(path))
        }
        let pad = self.pad
        guard pad > 0 else { return UICollectionViewCompositionalLayout.list(using: config) }
        return UICollectionViewCompositionalLayout { _, around in
            let section = NSCollectionLayoutSection.list(using: config, layoutEnvironment: around)
            section.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: pad, bottom: 0, trailing: pad)
            return section
        }
    }

    /// `List(columns:)`: rows side by side, each as tall as it lays out.
    private func grid(headers: Bool) -> UICollectionViewLayout {
        let columns = self.columns, gap = self.gap, pad = self.pad
        return UICollectionViewCompositionalLayout { _, _ in
            let item = NSCollectionLayoutItem(layoutSize: NSCollectionLayoutSize(
                widthDimension: .fractionalWidth(1 / CGFloat(columns)), heightDimension: .estimated(120)))
            let group = NSCollectionLayoutGroup.horizontal(
                layoutSize: NSCollectionLayoutSize(widthDimension: .fractionalWidth(1), heightDimension: .estimated(120)),
                repeatingSubitem: item, count: columns)
            group.interItemSpacing = .fixed(gap)
            let section = NSCollectionLayoutSection(group: group)
            section.interGroupSpacing = gap
            section.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: pad, bottom: 0, trailing: pad)
            if headers {
                let h = NSCollectionLayoutBoundarySupplementaryItem(
                    layoutSize: NSCollectionLayoutSize(widthDimension: .fractionalWidth(1), heightDimension: .estimated(30)),
                    elementKind: UICollectionView.elementKindSectionHeader, alignment: .top)
                h.pinToVisibleBounds = true
                section.boundarySupplementaryItems = [h]
            }
            return section
        }
    }

    private lazy var header = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
        elementKind: UICollectionView.elementKindSectionHeader
    ) { [weak self] cell, _, path in
        var c = UIListContentConfiguration.plainHeader()
        let titles = self?.titles ?? []
        c.text = path.section < titles.count ? titles[path.section] : ""
        c.textProperties.font = UIFontMetrics(forTextStyle: .footnote)
            .scaledFont(for: .systemFont(ofSize: 13, weight: .semibold))
        c.textProperties.color = Palette.muted
        // Beside the rows: 16 points in, or the list's own `padding:`.
        let side: CGFloat = (self?.pad ?? 0) > 0 ? (self?.pad ?? 0) : 16
        c.axesPreservingSuperviewLayoutMargins = []
        c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 6, leading: side, bottom: 6, trailing: side)
        cell.contentConfiguration = c
        cell.accessibilityTraits = .header
        var b = UIBackgroundConfiguration.clear()
        b.backgroundColor = Palette.bg
        cell.backgroundConfiguration = b
    }

    func collectionView(
        _ cv: UICollectionView, viewForSupplementaryElementOfKind _: String, at path: IndexPath
    ) -> UICollectionReusableView {
        cv.dequeueConfiguredReusableSupplementary(using: header, for: path)
    }

    func numberOfSections(in _: UICollectionView) -> Int { max(1, starts.count) }

    /// `sections`: one `index<TAB>title` a line.
    private func setSections(_ text: String) {
        sectionsText = text
        let had = !starts.isEmpty
        let parts = text.split(separator: "\n").map { $0.split(separator: "\t", maxSplits: 1) }
        starts = parts.compactMap { $0.first.flatMap { Int($0) } }
        titles = parts.map { $0.count > 1 ? String($0[1]) : "" }
        if had != !starts.isEmpty { collectionViewLayout = layout(headers: !starts.isEmpty) }
    }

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
                    self?.renderer.send { TwilaNative.refresh(list) }
                }, for: .valueChanged)
                refreshControl = r
            } else {
                refreshControl = nil
            }
        }
    }

    func refreshed() { refreshControl?.endRefreshing() }

    /// `at: $row`: the first row showing. Set by the app it scrolls there;
    /// the person scrolling tells the app.
    var at: Int? {
        didSet {
            guard let at, at != told else { return }
            told = at
            goal = at
            settle = 0
            setNeedsLayout()
        }
    }
    /// The row the app knows is first.
    private var told = -1
    /// A row to scroll to once it's laid out. Rows above it are guesses
    /// until they show, so it takes a few passes to land.
    private var goal: Int?
    private var settle = 0

    private func seek() {
        guard let i = goal, count > 0, bounds.height > 0 else { return }
        let path = path(of: min(max(i, 0), count - 1))
        guard let a = layoutAttributesForItem(at: path) else { return }
        let most = max(-adjustedContentInset.top, contentSize.height - bounds.height + adjustedContentInset.bottom)
        let y = min(a.frame.minY - adjustedContentInset.top, most)
        settle += 1
        if abs(contentOffset.y - y) < 1 || settle > 12 {
            goal = nil
            return
        }
        // Near enough to see where it's going, it slides there.
        if settle == 1, window != nil, layoutPasses > 2, abs(contentOffset.y - y) < bounds.height * 3,
           !UIAccessibility.isReduceMotionEnabled {
            goal = nil
            sliding = true
            setContentOffset(CGPoint(x: 0, y: y), animated: true)
        } else {
            contentOffset.y = y
            setNeedsLayout()
        }
    }
    private var layoutPasses = 0
    /// Scrolling by itself to where the app said: rows on the way aren't told.
    private var sliding = false

    func scrollViewDidEndScrollingAnimation(_: UIScrollView) {
        sliding = false
        // Rows measured on the way moved it: land on it.
        goal = told
        settle = 1
        setNeedsLayout()
    }

    private func tellFirst() {
        guard at != nil, goal == nil, !sliding, isTracking || isDecelerating || isDragging else { return }
        let top = contentOffset.y + adjustedContentInset.top + 1
        guard let first = indexPathsForVisibleItems.filter({
            (layoutAttributesForItem(at: $0)?.frame.maxY ?? 0) > top
        }).min() else { return }
        let i = flat(first)
        guard i != told else { return }
        told = i
        let list = self.list
        // Not while UIKit lays out: the rows may change.
        DispatchQueue.main.async { [weak self] in
            // Only the newest row is told, so an old one can't pull it back.
            guard let self, self.told == i else { return }
            self.renderer.send { TwilaNative.changeNumber(list, Double(i)) }
        }
    }

    /// `more:` (ADR-041): showing one of the last rows asks Rust for the
    /// next page; Rust runs it once at a time.
    var loadsMore = false
    /// How near the end a row shows before the next page is asked for.
    private static let ahead = 3
    private lazy var spinner: UIActivityIndicatorView = {
        let s = UIActivityIndicatorView(style: .medium)
        s.accessibilityLabel = "Loading more"
        addSubview(s)
        return s
    }()
    private static let spinnerRoom: CGFloat = 56

    /// `more:` is running: a spinner under the last row.
    var loadingMore = false {
        didSet {
            guard loadingMore != oldValue else { return }
            contentInset.bottom += loadingMore ? Self.spinnerRoom : -Self.spinnerRoom
            loadingMore ? spinner.startAnimating() : spinner.stopAnimating()
            setNeedsLayout()
        }
    }

    private func nearEnd(_ index: Int) {
        guard loadsMore, index >= count - Self.ahead else { return }
        // Not while UIKit asks for a cell: the rows may change.
        let list = self.list
        DispatchQueue.main.async { [weak self] in
            self?.renderer.send { TwilaNative.more(list) }
        }
    }

    private func swipeActions(_ index: Int) -> UISwipeActionsConfiguration? {
        guard swipeable else { return nil }
        let list = self.list
        let actions = TwilaNative.rowActions(list, index).enumerated().map { k, a in
            let action = UIContextualAction(style: a.1 == "destructive" ? .destructive : .normal, title: a.0) {
                [weak self] _, _, done in
                self?.renderer.send { TwilaNative.rowAction(list, index, k) }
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
        let newSections = n.props["sections"] as? String ?? ""
        let newColumns = max(1, Int((n.props["columns"] as? Double) ?? 1))
        let newGap = CGFloat((n.props["gap"] as? Double) ?? 0)
        let newPad = CGFloat((n.props["padding"] as? Double) ?? 0)
        if newColumns != columns || newGap != gap || newPad != pad {
            let top = contentOffset.y <= -adjustedContentInset.top + 1
            contentInset.top += newPad - pad
            contentInset.bottom += newPad - pad
            if top { contentOffset.y = -adjustedContentInset.top }
            columns = newColumns
            gap = newGap
            pad = newPad
            collectionViewLayout = layout(headers: !starts.isEmpty)
            reloadData()
        }
        let old = count
        guard new != old || newHead != head || newSections != sectionsText else { return }
        let sectioned = newSections != sectionsText || !newSections.isEmpty
        setSections(newSections)
        let wasAtEnd = old == 0 || atEnd
        let oldHead = head
        // What the collection view itself holds now (asked before `count`
        // changes): a list that changed while off screen, in a tab not
        // showing, can hold a count from before. Inserting on top of that
        // is an invalid batch update, which UIKit stops the app for.
        let held = numberOfSections > 0 ? numberOfItems(inSection: 0) : -1
        count = new
        head = newHead
        let added = new - old
        if added > 0, old > 0, newHead == oldHead, !sectioned, held == old {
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
            scrollToItem(at: path(of: new - 1), at: .bottom, animated: false)
        }
    }

    /// `TWILA_BENCH` scroll runs: called after each layout pass, which is
    /// what the next frame shows.
    var afterLayout: (() -> Void)?
    override func layoutSubviews() {
        super.layoutSubviews()
        if loadingMore {
            spinner.center = CGPoint(x: bounds.midX, y: contentSize.height + Self.spinnerRoom / 2)
        }
        layoutPasses += 1
        seek()
        tellFirst()
        afterLayout?()
    }

    func collectionView(_: UICollectionView, numberOfItemsInSection s: Int) -> Int {
        guard !starts.isEmpty else { return count }
        let end = s + 1 < starts.count ? starts[s + 1] : count
        return max(0, end - starts[s])
    }

    /// Time spent filling rows, for `TWILA_BENCH` launch reports.
    static var bindTime = 0.0
    func collectionView(_ cv: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
        let t0 = CACurrentMediaTime()
        defer { Self.bindTime += CACurrentMediaTime() - t0 }
        let cell = cv.dequeueReusableCell(withReuseIdentifier: "cell", for: path) as! Cell
        nearEnd(flat(path))
        guard let ops = TwilaNative.bindRow(list: list, index: flat(path), recycled: cell.twila),
              ops.count >= 4
        else { return cell }
        let id = Int(UInt32(ops[0]) | UInt32(ops[1]) << 8 | UInt32(ops[2]) << 16 | UInt32(ops[3]) << 24)
        renderer.apply(ops, from: 4)
        cell.twila = id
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
/// `TWILA_BENCH=fling` or `TWILA_BENCH=scroll`. Every frame it checks for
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
    private let list: TwilaList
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

    private init(list: TwilaList, robot: Bool) {
        self.list = list
        self.robot = robot
    }

    static func start(_ mode: String, list: TwilaList) {
        let b = ScrollBench(list: list, robot: mode == "fling")
        running = b
        list.afterLayout = { [weak b] in
            guard let b, b.link != nil, !b.covered() else { return }
            b.gap = true
        }
        if b.robot {
            b.begin()
        } else {
            print("Twila: scroll bench: fling to the first message")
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
        for case let c as TwilaList.Cell in list.visibleCells {
            guard c.twila >= 0, !c.contentView.subviews.isEmpty, !c.isHidden else { continue }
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
            format: "Twila: %@ run %d: first message in %.2f s %@; %d frames, %d late (%.2f %%), %d with blank rows; bench work per frame %.2f ms avg, %.2f ms max",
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
                    print("Twila: scroll bench: again, fling to the first message")
                }
            }
        }
    }
}
