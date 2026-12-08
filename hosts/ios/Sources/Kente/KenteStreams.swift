import Foundation
import KenteFFI
import Network

/// `http.socket` over `URLSessionWebSocketTask`, `http.events` over a
/// `URLSession` data task read as it comes, and the phone's connection
/// (`NWPathMonitor`) for `device.online()`. Rust calls these on the main
/// thread; what each connection says goes back on the main thread. Each
/// one is one try: the runtime connects again after a drop.
enum KenteStreams {
    nonisolated(unsafe) fileprivate static var live: [UInt64: KenteConnection] = [:]
    nonisolated(unsafe) private static var monitor: NWPathMonitor?

    static func setUp() {
        kente_set_streams(openStream, sendStream, closeStream)
        let m = NWPathMonitor()
        m.pathUpdateHandler = { path in
            let online = path.status == .satisfied
            DispatchQueue.main.async { KenteBridge.send { KenteNative.setOnline(online) } }
        }
        m.start(queue: DispatchQueue(label: "dev.kente.connection"))
        monitor = m
    }

    /// What stream `id` said, unless it was closed meanwhile.
    fileprivate static func say(_ id: UInt64, _ kind: Int32, event: String? = nil, text: String = "", eventId: String? = nil) {
        DispatchQueue.main.async {
            guard live[id] != nil else { return }
            if kind == 2 { live.removeValue(forKey: id)?.stop() }
            KenteBridge.send { KenteNative.streamEvent(id, kind, event: event, text: text, eventId: eventId) }
        }
    }
}

private let openStream: KenteStreamOpenFn = { id, socket, url, headers in
    guard let url, let u = URL(string: String(cString: url)) else {
        KenteStreams.live[id] = KenteConnection(id: id)
        KenteStreams.say(id, 2, text: "not a web address")
        return
    }
    var req = URLRequest(url: u)
    if let headers {
        for line in String(cString: headers).split(separator: "\n") {
            guard let colon = line.firstIndex(of: ":") else { continue }
            let name = line[..<colon].trimmingCharacters(in: .whitespaces)
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            req.setValue(value, forHTTPHeaderField: name)
        }
    }
    let s = KenteConnection(id: id)
    KenteStreams.live[id] = s
    s.start(req, socket: socket)
}

private let sendStream: KenteStreamSendFn = { id, text in
    guard let text, let s = KenteStreams.live[id] else { return }
    s.socket?.send(.string(String(cString: text))) { error in
        if let error { KenteStreams.say(id, 2, text: error.localizedDescription) }
    }
}

private let closeStream: KenteStreamCloseFn = { id in
    KenteStreams.live.removeValue(forKey: id)?.stop()
}

/// One connection: a socket, or an event stream parsed line by line.
private final class KenteConnection: NSObject, URLSessionDataDelegate, URLSessionWebSocketDelegate, @unchecked Sendable {
    let id: UInt64
    var session: URLSession?
    var socket: URLSessionWebSocketTask?
    var task: URLSessionDataTask?
    /// An event stream's bytes not yet a whole line, and the event so far.
    var pending = Data()
    var event = ""
    var data: [String] = []
    var eventId: String?

    init(id: UInt64) {
        self.id = id
    }

    func start(_ req: URLRequest, socket isSocket: Bool) {
        let config = URLSessionConfiguration.default
        // Quiet streams wait long; the runtime connects again if one drops.
        config.timeoutIntervalForRequest = 300
        let session = URLSession(configuration: config, delegate: self, delegateQueue: .main)
        self.session = session
        if isSocket {
            let t = session.webSocketTask(with: req)
            socket = t
            t.resume()
            receive()
        } else {
            let t = session.dataTask(with: req)
            task = t
            t.resume()
        }
    }

    func stop() {
        socket?.cancel(with: .goingAway, reason: nil)
        task?.cancel()
        session?.invalidateAndCancel()
    }

    private func receive() {
        socket?.receive { [weak self] result in
            guard let self else { return }
            switch result {
            case .success(.string(let s)):
                KenteStreams.say(self.id, 1, text: s)
                self.receive()
            case .success(.data(let d)):
                KenteStreams.say(self.id, 1, text: String(decoding: d, as: UTF8.self))
                self.receive()
            case .success:
                self.receive()
            case .failure(let e):
                KenteStreams.say(self.id, 2, text: e.localizedDescription)
            }
        }
    }

    // Sockets

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask, didOpenWithProtocol protocol: String?) {
        KenteStreams.say(id, 0)
    }

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask, didCloseWith closeCode: URLSessionWebSocketTask.CloseCode, reason: Data?) {
        KenteStreams.say(id, 2, text: "closed by the server (\(closeCode.rawValue))")
    }

    // Event streams

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse, completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if status == 200 {
            KenteStreams.say(id, 0)
            completionHandler(.allow)
        } else {
            KenteStreams.say(id, 2, text: "HTTP \(status)")
            completionHandler(.cancel)
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive chunk: Data) {
        pending.append(chunk)
        while let nl = pending.firstIndex(of: 0x0A) {
            var line = String(decoding: pending[pending.startIndex..<nl], as: UTF8.self)
            pending.removeSubrange(pending.startIndex...nl)
            if line.hasSuffix("\r") { line.removeLast() }
            take(line)
        }
    }

    /// One line of `text/event-stream`: a blank one ends the event.
    private func take(_ line: String) {
        if line.isEmpty {
            if !data.isEmpty {
                KenteStreams.say(id, 1, event: event.isEmpty ? "message" : event, text: data.joined(separator: "\n"), eventId: eventId)
            }
            event = ""
            data = []
            return
        }
        if line.hasPrefix(":") { return }
        let parts = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        let field = String(parts[0])
        var value = parts.count > 1 ? String(parts[1]) : ""
        if value.hasPrefix(" ") { value.removeFirst() }
        switch field {
        case "event": event = value
        case "data": data.append(value)
        case "id": eventId = value
        default: break
        }
    }

    // Both

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        KenteStreams.say(id, 2, text: error?.localizedDescription ?? "the server ended it")
    }
}
