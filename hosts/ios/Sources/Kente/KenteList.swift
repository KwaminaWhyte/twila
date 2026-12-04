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
        backgroundColor = .clear
        dataSource = self
        keyboardDismissMode = .interactive
        register(Cell.self, forCellWithReuseIdentifier: "cell")
    }

    required init?(coder: NSCoder) { fatalError() }

    private var atEnd: Bool {
        contentOffset.y + bounds.height >= contentSize.height - 8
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
        } else if added > 0, old > 0, oldHead != nil {
            // Older items loaded above: what's on screen stays where it is.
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
