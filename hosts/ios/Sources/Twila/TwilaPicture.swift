import UIKit
import Vision

/// `Picture` (core.twl, ADR-058): a view drawn as a PNG, a piece cut from a
/// picture, and a subject cut out of its background. Each new picture is a
/// file of its own in the app's `pictures` folder.
enum Pictures {
    static func register() {
        // `Picture.of { ... }`: the runtime has laid the view out off the
        // screen as node `node` (as for `Share.image`).
        TwilaBridge.register("picture", "view") { args, reply in
            let node = args["node"] as? Int ?? 0
            // A moment for this batch of ops, and for pictures inside.
            whenDrawn(node) { view in
                guard let view, view.bounds.width > 0, view.bounds.height > 0 else {
                    return reply(nil)
                }
                view.layoutIfNeeded()
                let format = UIGraphicsImageRendererFormat.preferred()
                format.opaque = false
                let image = UIGraphicsImageRenderer(bounds: view.bounds, format: format).image { ctx in
                    view.layer.render(in: ctx.cgContext)
                }
                reply(save(image))
            }
            return .later
        }
        TwilaBridge.register("picture", "crop") { args, reply in
            let n = { (k: String, or: Double) in args[k] as? Double ?? or }
            let path = args["path"] as? String ?? ""
            DispatchQueue.global(qos: .userInitiated).async {
                let out = load(path).flatMap {
                    crop($0, x: n("x", 0), y: n("y", 0), width: n("width", 1), height: n("height", 1), radius: n("radius", 0))
                }.flatMap(save)
                DispatchQueue.main.async { reply(out) }
            }
            return .later
        }
        TwilaBridge.register("picture", "cutout") { args, reply in
            let path = args["path"] as? String ?? ""
            let border = args["border"] as? Double ?? 0
            DispatchQueue.global(qos: .userInitiated).async {
                let out = load(path).flatMap(cutout).map { border > 0 ? edged($0, border) : $0 }.flatMap(save)
                DispatchQueue.main.async { reply(out) }
            }
            return .later
        }
    }

    /// Upright, and no bigger than a screen needs.
    static func load(_ path: String) -> UIImage? {
        let image: UIImage? = if path.hasPrefix("/") {
            UIImage(contentsOfFile: TwilaBridge.file(path).path)
        } else {
            TwilaBridge.assetsDir.flatMap { UIImage(contentsOfFile: $0 + "/" + path) }
        }
        return image.map { upright($0, most: 1600) }
    }

    static func upright(_ i: UIImage, most: CGFloat) -> UIImage {
        let px = CGSize(width: i.size.width * i.scale, height: i.size.height * i.scale)
        let k = min(1, most / max(px.width, px.height, 1))
        let size = CGSize(width: (px.width * k).rounded(), height: (px.height * k).rounded())
        return draw(size) { _ in i.draw(in: CGRect(origin: .zero, size: size)) }
    }

    /// The view showing `node`, once this batch of ops is in and the
    /// pictures inside it have loaded (or five seconds have gone).
    static func whenDrawn(_ node: Int, tries: Int = 100, _ then: @escaping (UIView?) -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
            let view = (TwilaBridge.controller as? TwilaViewController)?.renderer.view(of: node)
            view?.layoutIfNeeded()
            if let view, tries > 0, waits(view) { return whenDrawn(node, tries: tries - 1, then) }
            then(view)
        }
    }

    private static func waits(_ v: UIView) -> Bool {
        (v as? TwilaImage)?.waiting == true || v.subviews.contains(where: waits)
    }

    static func draw(_ size: CGSize, _ body: (CGContext) -> Void) -> UIImage {
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.opaque = false
        return UIGraphicsImageRenderer(size: size, format: f).image { body($0.cgContext) }
    }

    static func save(_ image: UIImage) -> String? {
        guard let dir = TwilaBridge.filesDir?.appendingPathComponent("pictures"), let data = image.pngData() else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent(UUID().uuidString + ".png")
        return (try? data.write(to: url)) == nil ? nil : url.path
    }

    /// A photo as a JPEG beside the ones `Camera.takePhoto` gives.
    static func photo(_ image: UIImage) -> String? {
        guard let dir = TwilaBridge.filesDir?.appendingPathComponent("photos"),
              let data = image.jpegData(compressionQuality: 0.88) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent(UUID().uuidString + ".jpg")
        return (try? data.write(to: url)) == nil ? nil : url.path
    }

    /// `x`, `y`, `width` and `height` are shares of the picture, 0 to 1;
    /// `radius` is a share of the piece's shorter side.
    static func crop(_ i: UIImage, x: Double, y: Double, width: Double, height: Double, radius: Double) -> UIImage? {
        let whole = CGRect(origin: .zero, size: i.size)
        let r = CGRect(x: x * i.size.width, y: y * i.size.height, width: width * i.size.width, height: height * i.size.height)
            .intersection(whole).integral
        guard !r.isNull, r.width >= 1, r.height >= 1 else { return nil }
        return draw(r.size) { _ in
            if radius > 0 {
                UIBezierPath(roundedRect: CGRect(origin: .zero, size: r.size),
                             cornerRadius: min(radius, 0.5) * min(r.width, r.height)).addClip()
            }
            i.draw(at: CGPoint(x: -r.minX, y: -r.minY))
        }
    }

    /// The subject alone, as iOS's own "lift subject" finds it (iOS 17),
    /// or what stands out from a plain background.
    static func cutout(_ i: UIImage) -> UIImage? {
        if #available(iOS 17, *), let cg = i.cgImage {
            let request = VNGenerateForegroundInstanceMaskRequest()
            let handler = VNImageRequestHandler(cgImage: cg)
            if (try? handler.perform([request])) != nil, let found = request.results?.first, !found.allInstances.isEmpty,
               let buffer = try? found.generateMaskedImage(
                   ofInstances: found.allInstances, from: handler, croppedToInstancesExtent: true
               ) {
                let ci = CIImage(cvPixelBuffer: buffer)
                if let out = CIContext().createCGImage(ci, from: ci.extent) { return UIImage(cgImage: out) }
            }
        }
        return plainCutout(i)
    }

    /// Away from the edges, whatever differs from the colors around them.
    private static func plainCutout(_ i: UIImage) -> UIImage? {
        let side = 256
        let k = CGFloat(side) / max(i.size.width, i.size.height)
        let w = max(1, Int(i.size.width * k)), h = max(1, Int(i.size.height * k))
        var px = [UInt8](repeating: 0, count: w * h * 4)
        guard let space = CGColorSpace(name: CGColorSpace.sRGB), let cg = i.cgImage,
              let c = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        c.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let (mask, box) = twilaPlainMask(px, w, h) else { return nil }
        var alpha = [UInt8](repeating: 0, count: w * h * 4)
        for p in 0 ..< w * h where mask[p] > 0 {
            for b in 0 ..< 4 { alpha[p * 4 + b] = mask[p] }
        }
        let shape: CGImage? = alpha.withUnsafeMutableBytes { raw in
            CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)?.makeImage()
        }
        guard let shape else { return nil }
        let full = CGRect(origin: .zero, size: i.size)
        let cut = draw(i.size) { ctx in
            i.draw(in: full)
            ctx.setBlendMode(.destinationIn)
            ctx.interpolationQuality = .high
            UIImage(cgImage: shape).draw(in: full, blendMode: .destinationIn, alpha: 1)
        }
        return crop(cut, x: Double(box.0) / Double(w), y: Double(box.1) / Double(h),
                    width: Double(box.2 - box.0 + 1) / Double(w), height: Double(box.3 - box.1 + 1) / Double(h), radius: 0)
    }

    /// A white edge all round, `border` of the longer side wide: a die-cut
    /// sticker.
    static func edged(_ i: UIImage, _ border: Double) -> UIImage {
        let b = (CGFloat(min(border, 0.25)) * max(i.size.width, i.size.height)).rounded()
        let size = CGSize(width: i.size.width + b * 2, height: i.size.height + b * 2)
        let white = draw(i.size) { ctx in
            i.draw(at: .zero)
            ctx.setBlendMode(.sourceIn)
            ctx.setFillColor(UIColor.white.cgColor)
            ctx.fill(CGRect(origin: .zero, size: i.size))
        }
        return draw(size) { _ in
            for ring in [b, b * 0.5] {
                for n in 0 ..< 48 {
                    let a = CGFloat(n) / 48 * 2 * .pi
                    white.draw(at: CGPoint(x: b + cos(a) * ring, y: b + sin(a) * ring))
                }
            }
            i.draw(at: CGPoint(x: b, y: b))
        }
    }
}

/// Which pixels of a small RGBA picture aren't the background the edges
/// show: a mask with soft edges and the box around it, or nil when nothing
/// stands out. Android's `Pictures.plainMask` is the same.
func twilaPlainMask(_ px: [UInt8], _ w: Int, _ h: Int) -> ([UInt8], (Int, Int, Int, Int))? {
    // The background is what can be walked to from the edge in small steps
    // of color.
    var back = [Bool](repeating: false, count: w * h)
    var queue: [Int] = []
    var mean = [0, 0, 0], count = 0
    func edge(_ p: Int) {
        if back[p] { return }
        back[p] = true
        queue.append(p)
        for c in 0 ..< 3 { mean[c] += Int(px[p * 4 + c]) }
        count += 1
    }
    for x in 0 ..< w { edge(x); edge((h - 1) * w + x) }
    for y in 0 ..< h { edge(y * w); edge(y * w + w - 1) }
    let m = mean.map { $0 / max(count, 1) }
    func far(_ a: Int, _ b: [Int]) -> Int {
        (0 ..< 3).reduce(0) { $0 + abs(Int(px[a * 4 + $1]) - b[$1]) }
    }
    var at = 0
    while at < queue.count {
        let p = queue[at]
        at += 1
        let here = (0 ..< 3).map { Int(px[p * 4 + $0]) }
        let x = p % w, y = p / w
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] where nx >= 0 && ny >= 0 && nx < w && ny < h {
            let q = ny * w + nx
            if !back[q], far(q, here) < 26, far(q, m) < 130 {
                back[q] = true
                queue.append(q)
            }
        }
    }
    // The biggest piece left is the subject.
    var piece = [Int](repeating: 0, count: w * h)
    var best = 0, most = 0, next = 0
    for s in 0 ..< w * h where !back[s] && piece[s] == 0 {
        next += 1
        piece[s] = next
        var walk = [s], i = 0
        while i < walk.count {
            let p = walk[i], x = p % w, y = p / w
            i += 1
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] where nx >= 0 && ny >= 0 && nx < w && ny < h {
                let q = ny * w + nx
                if !back[q], piece[q] == 0 { piece[q] = next; walk.append(q) }
            }
        }
        if walk.count > most { most = walk.count; best = next }
    }
    guard most > w * h / 50, most < w * h * 9 / 10 else { return nil }
    var out = [UInt8](repeating: 0, count: w * h)
    var box = (w, h, 0, 0)
    for y in 0 ..< h {
        for x in 0 ..< w {
            // A 3 by 3 average: no stairs along the edge.
            var sum = 0, n = 0
            for dy in -1 ... 1 {
                for dx in -1 ... 1 where x + dx >= 0 && y + dy >= 0 && x + dx < w && y + dy < h {
                    n += 1
                    if piece[(y + dy) * w + x + dx] == best { sum += 1 }
                }
            }
            if sum == 0 { continue }
            out[y * w + x] = UInt8(sum * 255 / n)
            box = (min(box.0, x), min(box.1, y), max(box.2, x), max(box.3, y))
        }
    }
    return (out, box)
}
