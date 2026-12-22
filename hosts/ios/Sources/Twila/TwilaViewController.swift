import Darwin
import UIKit

/// Boots the Twila runtime and owns the root view (docs/03 §3). A release
/// app runs the program built into its library; the dev host gives
/// `source()`, which it gets from `twila dev`.
open class TwilaViewController: UIViewController {
    /// Where the app's views go: the safe area, above the keyboard.
    let root = TwilaBox()
    private var tabRoom: Float?
    private(set) var renderer: UIKitRenderer!
    private(set) var started = false
    private var dark = false
    private var palette = ""
    private var keyboard: CGFloat = 0
    private var size = CGSize.zero
    /// Made when there's first an error to show: a text view is slow to create.
    private lazy var errorBox = ErrorBox()
    private var hasError = false
    /// The app started. An error before then leaves nothing to go back to,
    /// so its box can't be dismissed.
    private var showing = false
    private var timer: Timer?
    private var link: CADisplayLink?
    private var lastTick = CACurrentMediaTime()

    /// The program, as Twila source (dev builds); nil runs the built-in one.
    open func source() -> String? { nil }
    /// Canned HTTP responses as JSON (dev builds).
    open func mocks() -> String { "[]" }
    /// API origins sent elsewhere, "from to" per line (dev builds).
    open func rewrites() -> String { "" }
    /// Where a game's images and sounds are: the app's `assets` folder.
    open func assetsDir() -> String? { Bundle.main.path(forResource: "assets", ofType: nil) }
    /// First frame applied; `ms` spent in the runtime and renderer.
    open func onStarted(ms: Double) {}

    override open func viewDidLoad() {
        super.viewDidLoad()
        Self.mark("viewDidLoad")
        TwilaNative.setUp()
        let files = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: files, withIntermediateDirectories: true)
        TwilaNative.setFilesDir(files.path)
        TwilaBridge.filesDir = files
        TwilaBridge.controller = self
        // A release app may run an update downloaded earlier, with its own
        // assets (ADR-035); nil in dev builds and apps that take none.
        let updated = TwilaUpdates.launch()
        if let assets = updated ?? assetsDir() { TwilaNative.setAssetsDir(assets) }
        TwilaNative.setUtcOffset(TimeZone.current.secondsFromGMT())
        TwilaNative.setDeviceModel()
        dark = traitCollection.userInterfaceStyle == .dark
        _ = TwilaNative.setDark(dark)
        _ = TwilaNative.setLocale(Self.phoneLocale())
        Palette.textScale = textScale()
        _ = TwilaNative.setTextScale(Palette.textScale)
        Palette.apply(dark: dark, theme: "")
        view.backgroundColor = Palette.bg
        view.addSubview(root)
        renderer = UIKitRenderer(host: root, controller: self)
        renderer.send = { [weak self] call in self?.event(call) }
        TwilaBridge.send = { [weak self] call in self?.event(call) }
        // Back is a swipe from the left, or the right in a right-to-left
        // language: the renderer takes the one that fits.
        for side in [UIRectEdge.left, .right] {
            let edge = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(edgeSwipe(_:)))
            edge.edges = side
            view.addGestureRecognizer(edge)
        }
        NotificationCenter.default.addObserver(
            self, selector: #selector(keyboardChanged(_:)),
            name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        // `on resume` and `on background`: back from Settings, say.
        NotificationCenter.default.addObserver(
            self, selector: #selector(cameBack), name: UIApplication.willEnterForegroundNotification, object: nil)
        NotificationCenter.default.addObserver(
            self, selector: #selector(wentBehind), name: UIApplication.didEnterBackgroundNotification, object: nil)
        NotificationCenter.default.addObserver(
            self, selector: #selector(localeChanged),
            name: NSLocale.currentLocaleDidChangeNotification, object: nil)
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.styleChanged() }
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) { (self: Self, _) in self.textSizeChanged() }
    }

    @objc private func cameBack() {
        if started { event { TwilaNative.lifecycle("resume") } }
        TwilaUpdates.check()
    }

    @objc private func wentBehind() {
        if started { event { TwilaNative.lifecycle("background") } }
    }

    /// The phone's text size setting as a scale of the designed sizes, up
    /// to 2.5 for the largest accessibility sizes.
    private func textScale() -> CGFloat {
        let m = UIFontMetrics(forTextStyle: .body)
        let s = m.scaledValue(for: 17, compatibleWith: traitCollection) / 17
        return min(max(s, 0.8), 2.5)
    }

    /// Bigger or smaller text: everything again at the new size.
    private func textSizeChanged() {
        let s = textScale()
        guard s != Palette.textScale else { return }
        Palette.textScale = s
        _ = TwilaNative.setTextScale(s)
        if started {
            renderer.reset()
            call(TwilaNative.remount())
        }
    }

    override open func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let safe = view.bounds.inset(by: view.safeAreaInsets)
        let bottom = max(view.safeAreaInsets.bottom, keyboard)
        root.frame = CGRect(x: safe.minX, y: safe.minY, width: safe.width, height: view.bounds.height - safe.minY - bottom)
        // The system tab bar floats over tab content (Liquid Glass): the
        // content runs down past the app's area to the screen's edge.
        let room = -Float(view.bounds.height - root.frame.maxY)
        if room != tabRoom {
            tabRoom = room
            call(TwilaNative.tabBar(room: room))
        }
        if root.bounds.size != size {
            size = root.bounds.size
            sized()
        }
        renderer.layoutChrome()
        if hasError, errorBox.superview != nil { errorBox.place(in: view) }
    }

    private func sized() {
        let w = Float(size.width), h = Float(size.height)
        guard !started else {
            call(TwilaNative.resize(width: w, height: h))
            return
        }
        started = true
        let t = CACurrentMediaTime()
        let src = source()
        // Before start, so the first requests go to the dev server too.
        let r = rewrites()
        if !r.isEmpty { TwilaNative.setRewrites(r) }
        let ops = src.map { TwilaNative.start($0, mocks: mocks(), width: w, height: h) }
            ?? TwilaNative.startEmbedded(width: w, height: h)
        Self.mark("native start")
        guard let ops else {
            showError(TwilaNative.error() ?? "the app didn't start")
            return
        }
        showing = true
        // The theme is known now: colors first, then the views.
        if let d = TwilaLook.dark { dark = d }
        usePalette()
        overrideStyle()
        call(ops)
        Self.mark("views applied")
        onStarted(ms: (CACurrentMediaTime() - t) * 1000)
        reportContent()
        TwilaUpdates.check()
        let bench = ProcessInfo.processInfo.environment["TWILA_BENCH"]
        if bench == "1" { benchmark() }
        if bench == "fling" || bench == "scroll" {
            // After launch has settled, on the first list.
            DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in
                guard let self, let list = Self.lists(in: self.root).first else { return }
                ScrollBench.start(bench!, list: list)
            }
        }
    }

    // ---------------------------------------------------------- measuring

    /// Logs when the first screen's content is on screen: the first frame
    /// after start in which every list shows rows (docs/06 §4, "time to
    /// content"), counted from when the process started.
    private func reportContent(tries: Int = 0) {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            let lists = Self.lists(in: self.root)
            let ready = lists.allSatisfy { $0.numberOfItems(inSection: 0) == 0 || !$0.visibleCells.isEmpty }
            if !ready, tries < 120 {
                self.reportContent(tries: tries + 1)
                return
            }
            // After this frame is committed: content is drawn.
            CATransaction.setCompletionBlock {
                print(String(format: "Twila: content in %.1f ms (rows filled in %.1f ms)", Self.sinceProcessStart() * 1000, TwilaList.bindTime * 1000))
            }
            self.view.setNeedsDisplay()
        }
    }

    /// `TWILA_BENCH=1`: when a launch step ends, in ms since the process started.
    static let benching = ProcessInfo.processInfo.environment["TWILA_BENCH"] == "1"
    /// A link opened the app (a URL scheme or a universal link): the
    /// app's `on open(link)`. One that launched the app waits for it.
    public static func open(_ url: URL) {
        let s = url.absoluteString
        TwilaBridge.send { TwilaNative.open(s) }
    }

    public static func mark(_ step: String) {
        if benching { print(String(format: "Twila: %@ at %.1f ms", step, sinceProcessStart() * 1000)) }
    }

    private static func lists(in v: UIView) -> [TwilaList] {
        (v as? TwilaList).map { [$0] } ?? v.subviews.flatMap { lists(in: $0) }
    }

    /// Seconds since this process started.
    static func sinceProcessStart() -> Double {
        var info = kinfo_proc()
        var size = MemoryLayout<kinfo_proc>.size
        var mib: [Int32] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
        guard sysctl(&mib, 4, &info, &size, nil, 0) == 0 else { return -1 }
        let start = info.kp_proc.p_un.__p_starttime
        let started = Double(start.tv_sec) + Double(start.tv_usec) / 1e6
        return Date().timeIntervalSince1970 - started
    }

    /// `TWILA_BENCH=1`: the memory footprint 5 s after launch; then CPU over the next 60 s and the
    /// memory footprint at the end (what Xcode's memory gauge shows).
    private func benchmark() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
            print(String(format: "Twila: memory after load %.1f MB", Self.footprintMB()))
            let cpu0 = Self.cpuSeconds()
            let t0 = CACurrentMediaTime()
            DispatchQueue.main.asyncAfter(deadline: .now() + 60) {
                let cpu = (Self.cpuSeconds() - cpu0) / (CACurrentMediaTime() - t0) * 100
                print(String(format: "Twila: bench cpu %.2f %% of one core, memory %.1f MB", cpu, Self.footprintMB()))
            }
        }
    }

    private static func cpuSeconds() -> Double {
        var u = rusage()
        getrusage(RUSAGE_SELF, &u)
        let t = { (v: timeval) in Double(v.tv_sec) + Double(v.tv_usec) / 1e6 }
        return t(u.ru_utime) + t(u.ru_stime)
    }

    private static func footprintMB() -> Double {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let r = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return r == KERN_SUCCESS ? Double(info.phys_footprint) / 1_048_576 : -1
    }

    /// Swap in new code, keeping state.
    public func reload(_ source: String) {
        guard started else { return }
        let ops = TwilaNative.reload(source)
        if let e = TwilaNative.error() {
            showError(e)
            return
        }
        hideError()
        call(ops)
        // An edited theme: rebuild every view in its colors.
        if usePalette() {
            renderer.reset()
            call(TwilaNative.remount())
        }
    }

    /// Take the theme's colors for this mode; true if they changed.
    @discardableResult
    private func usePalette() -> Bool {
        let p = TwilaNative.palette()
        let changed = p != palette
        palette = p
        Palette.apply(dark: dark, theme: p)
        view.backgroundColor = Palette.bg
        return changed
    }

    /// The language the person reads, as "fr-FR".
    static func phoneLocale() -> String {
        Locale.preferredLanguages.first ?? Locale.current.identifier
    }

    /// The person changed the phone's language or region: the app shows
    /// itself in the new one, its tree sent fresh.
    @objc private func localeChanged() {
        let ops = TwilaNative.setLocale(Self.phoneLocale())
        if started, let ops {
            renderer.reset()
            call(ops)
        }
    }

    /// The person picked other colors (`Appearance`): the ops that come
    /// next are the whole app in them, so the views start over.
    func lookChanged() {
        guard showing else { return }
        renderer.beforeNext = { [weak self] in
            guard let self else { return }
            if let d = TwilaLook.dark { self.dark = d }
            self.usePalette()
            self.renderer.reset()
            // The phone's own views (the keyboard, menus, maps) follow. iOS
            // tells us its style changed; `dark` is that already, so
            // `styleChanged` has nothing to do.
            self.overrideStyle()
            self.setNeedsStatusBarAppearanceUpdate()
        }
    }

    private func overrideStyle() {
        let style: UIUserInterfaceStyle = switch TwilaLook.mode {
        case "light": .light
        case "dark": .dark
        default: .unspecified
        }
        if overrideUserInterfaceStyle != style { overrideUserInterfaceStyle = style }
        if let w = view.window, w.overrideUserInterfaceStyle != style { w.overrideUserInterfaceStyle = style }
    }

    private func styleChanged() {
        let d = traitCollection.userInterfaceStyle == .dark
        guard d != dark else { return }
        dark = d
        let ops = TwilaNative.setDark(d)
        usePalette()
        if started {
            renderer.reset()
            call(ops)
        }
    }

    override open var preferredStatusBarStyle: UIStatusBarStyle {
        dark || renderer?.gameShowing == true ? .lightContent : .darkContent
    }

    func call(_ ops: TwilaNative.Ops?) {
        run { ops }
    }

    /// Ops being applied. Applying them can make another runtime call (the
    /// tab bar reports how much it covers as it's laid out, a map selects a
    /// pin as its pins change): that call waits in `waiting` until these
    /// are done, so updates reach the views in the order they were made.
    private var applying = false
    private var waiting: [(call: () -> TwilaNative.Ops?, settle: Bool)] = []

    /// One event from a view.
    private func event(_ call: @escaping () -> TwilaNative.Ops?) {
        run(call)
    }

    /// The one way runtime calls reach the views: run `call` and apply its
    /// ops, then whatever came in meanwhile. `settle` checks for logs,
    /// errors and work left to tick for after each.
    private func run(settle: Bool = true, _ call: @escaping () -> TwilaNative.Ops?) {
        waiting.append((call, settle))
        guard !applying else { return }
        applying = true
        defer { applying = false }
        while !waiting.isEmpty {
            let next = waiting.removeFirst()
            renderer.apply(next.call())
            if next.settle { afterCall() }
        }
    }

    private func afterCall() {
        TwilaNative.logs()?.split(separator: "\n").forEach { print("Twila: \($0)") }
        if let c = TwilaNative.crashReports() { print("TwilaCrash: \(c)") }
        if let e = TwilaNative.error() { showError(e) }
        if TwilaNative.busy() { ticking() } else if isTicking { rest() }
    }

    // ----------------------------------------------------------------- time

    private var isTicking = false

    private func ticking() {
        if !isTicking {
            isTicking = true
            lastTick = CACurrentMediaTime()
            schedule(0)
            return
        }
        // What just ran may be due sooner than the wake already set (a
        // request while a long sleep waits): wake for that instead. The
        // runtime's clock stopped at the last tick; time since counts.
        let wait = TwilaNative.wakeIn()
        if wait >= 0 {
            schedule(max(0, wait - (CACurrentMediaTime() - lastTick)))
        } else {
            rest()
        }
    }

    /// The next tick: every frame while a request or background work is
    /// out, at the end of a sleep otherwise.
    private func schedule(_ wait: Double) {
        timer?.invalidate()
        timer = nil
        if wait < 0.008 {
            if link == nil {
                let l = CADisplayLink(target: self, selector: #selector(frame))
                l.add(to: .main, forMode: .common)
                link = l
            }
        } else {
            link?.invalidate()
            link = nil
            timer = Timer.scheduledTimer(withTimeInterval: wait, repeats: false) { [weak self] _ in self?.frame() }
        }
    }

    /// A tick now: the app is in the background, where the display link
    /// doesn't run, and a refresh needs time to pass (ADR-034).
    func tickNow() { frame() }

    @objc private func frame() {
        let now = CACurrentMediaTime()
        let dt = max(0, now - lastTick)
        lastTick = now
        run(settle: false) { TwilaNative.tick(dt) }
        if let c = TwilaNative.crashReports() { print("TwilaCrash: \(c)") }
        if let e = TwilaNative.error() { showError(e) }
        TwilaNative.logs()?.split(separator: "\n").forEach { print("Twila: \($0)") }
        let wait = TwilaNative.wakeIn()
        if wait < 0 {
            rest()
        } else {
            schedule(wait)
        }
    }

    /// Nothing waits on time: no more ticks until something does.
    private func rest() {
        timer?.invalidate()
        timer = nil
        link?.invalidate()
        link = nil
        isTicking = false
    }

    // ---------------------------------------------------------------- input

    @objc private func edgeSwipe(_ g: UIScreenEdgePanGestureRecognizer) {
        renderer.edgeSwipe(g)
    }

    @objc private func keyboardChanged(_ n: Notification) {
        guard let end = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let local = view.convert(end, from: nil)
        keyboard = max(0, view.bounds.maxY - local.minY)
        view.setNeedsLayout()
        view.layoutIfNeeded()
    }

    // ---------------------------------------------------------------- drive

    /// One `twila drive` command (dev builds), on the main thread: the answer,
    /// `ok\n<text>` or `err\n<text>`. Typing goes into the real field, as a
    /// person's would.
    public func drive(_ command: String) -> String {
        drive(command, scrolled: false)
    }

    private func drive(_ command: String, scrolled: Bool) -> String {
        guard started else { return "err\nthe app hasn't started yet" }
        call(TwilaNative.drive(command))
        let reply = TwilaNative.driveReply()
        if reply.hasPrefix("scroll\n"), !scrolled {
            // A row not drawn yet: scroll the real list to it, as a finger
            // would, then do the same again.
            let parts = reply.split(separator: "\n")
            if parts.count == 3, let id = Int(parts[1]), let i = Int(parts[2]),
               let list = renderer.view(of: id) as? TwilaList {
                list.reveal(i)
                return drive(command, scrolled: true)
            }
        }
        if reply == "relaunch" {
            // `twila test`'s `launch(...)`: the app starts over in new views.
            renderer.reset()
            call(TwilaNative.relaunch())
            return "ok\nlaunched\n"
        }
        if reply.hasPrefix("tab\n") {
            // Switch the real tab bar, as a finger would.
            let parts = reply.split(separator: "\n")
            if parts.count == 3, let id = Int(parts[1]), let i = Int(parts[2]) {
                renderer.selectTab(id, i)
                call(TwilaNative.drive("[\"describe\",\"\(id)\"]"))
                return "ok\nshowed tab \(i + 1) of " + TwilaNative.driveReply().replacingOccurrences(of: "ok\n", with: "") + "\n"
            }
        }
        if reply.hasPrefix("toggle\n"), let id = Int(reply.dropFirst(7)) {
            // Flip the real control, as a finger would.
            if let c = renderer.view(of: id) as? TwilaCheck {
                c.flip()
            } else {
                call(TwilaNative.changeBool(id, true))
            }
            call(TwilaNative.drive("[\"describe\",\"\(id)\"]"))
            return "ok\ntapped " + TwilaNative.driveReply().replacingOccurrences(of: "ok\n", with: "") + "\n"
        }
        guard reply.hasPrefix("type\n") else { return reply }
        let rest = reply.dropFirst(5)
        let id = Int(rest.prefix { $0 != "\n" }) ?? -1
        let text = String(rest.drop { $0 != "\n" }.dropFirst())
        if let f = (renderer.view(of: id) as? TwilaField)?.field {
            f.text = text
            f.sendActions(for: .editingChanged)
        } else if let t = renderer.view(of: id) as? TwilaTextArea {
            t.text = text
            t.textViewDidChange(t)
        } else {
            call(TwilaNative.changeText(id, text))
        }
        call(TwilaNative.drive("[\"describe\",\"\(id)\"]"))
        return "ok\ntyped into " + TwilaNative.driveReply().replacingOccurrences(of: "ok\n", with: "") + "\n"
    }

    // --------------------------------------------------------------- errors

    func showError(_ msg: String) {
        hasError = true
        if errorBox.superview == nil { view.addSubview(errorBox) }
        errorBox.show(msg, fatal: !showing)
        view.bringSubviewToFront(errorBox)
        errorBox.place(in: view)
    }

    private func hideError() {
        guard hasError else { return }
        errorBox.clear()
    }
}

/// A dev build's error, at the bottom of the screen: one line by default,
/// the whole message when expanded, and dismissed until a different error
/// comes. An error that stopped the app starting can't be dismissed: there's
/// nothing behind it.
final class ErrorBox: UIView {
    private let summary = UILabel()
    private let toggle = UIButton(type: .system)
    private let dismiss = UIButton(type: .system)
    private let full = UITextView()
    private var message: String?
    private var dismissed: String?
    private var expanded = false

    init() {
        super.init(frame: .zero)
        backgroundColor = UIColor(hex: "#1D1D1B")
        summary.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        summary.textColor = UIColor(hex: "#FFD7D2")
        summary.lineBreakMode = .byTruncatingTail
        summary.isUserInteractionEnabled = true
        summary.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(flip)))
        for (b, words) in [(toggle, "Show"), (dismiss, "Dismiss")] {
            // A Mac's own button would draw its words black on this.
            b.preferredBehavioralStyle = .pad
            b.setTitle(words, for: .normal)
            b.setTitleColor(.white, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 14, weight: .semibold)
            addSubview(b)
        }
        toggle.addTarget(self, action: #selector(flip), for: .touchUpInside)
        dismiss.addTarget(self, action: #selector(close), for: .touchUpInside)
        dismiss.accessibilityLabel = "Dismiss the error"
        full.isEditable = false
        full.backgroundColor = .clear
        full.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        full.textColor = UIColor(hex: "#FFD7D2")
        full.textContainerInset = UIEdgeInsets(top: 0, left: 12, bottom: 12, right: 12)
        addSubview(summary)
        addSubview(full)
        expand(false)
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    /// Shows `msg`; one dismissed stays hidden while it's the same error.
    func show(_ msg: String, fatal: Bool) {
        if !fatal && msg == dismissed { return }
        if msg != message {
            message = msg
            let first = msg.split(separator: "\n").first { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
            summary.text = first.map { $0.trimmingCharacters(in: .whitespaces) } ?? msg
            full.text = msg
        }
        dismiss.isHidden = fatal
        isHidden = false
        setNeedsLayout()
    }

    /// The error is fixed: gone, and the next one shows again.
    func clear() {
        message = nil
        dismissed = nil
        isHidden = true
        expand(false)
    }

    @objc private func flip() {
        expand(!expanded)
        if let s = superview { place(in: s) }
    }

    @objc private func close() {
        dismissed = message
        isHidden = true
    }

    private func expand(_ on: Bool) {
        expanded = on
        full.isHidden = !on
        toggle.setTitle(on ? "Hide" : "Show", for: .normal)
        toggle.accessibilityLabel = on ? "Show less of the error" : "Show the whole error"
    }

    /// At the bottom of `s`, clear of the home indicator; expanded, at most
    /// half the screen (and 320 points), so the app stays in sight.
    func place(in s: UIView) {
        let bottom = s.safeAreaInsets.bottom
        let bar: CGFloat = 44
        let body: CGFloat = expanded ? min(s.bounds.height / 2, 320) - bar : 0
        let h = bar + body + bottom
        frame = CGRect(x: 0, y: s.bounds.height - h, width: s.bounds.width, height: h)
        var right = bounds.width - 8
        for b in [dismiss, toggle] where !b.isHidden {
            let w = b.intrinsicContentSize.width + 20
            right -= w
            b.frame = CGRect(x: right, y: 0, width: w, height: bar)
        }
        summary.frame = CGRect(x: 12, y: 0, width: max(0, right - 16), height: bar)
        full.frame = CGRect(x: 0, y: bar, width: bounds.width, height: body)
    }
}
