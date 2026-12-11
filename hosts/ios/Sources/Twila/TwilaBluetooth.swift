import Foundation
// Apple turns an app away for CoreBluetooth code without a reason in
// Info.plist: `twila build` leaves it out unless twila.toml's
// `[permissions]` names `bluetooth` (ADR-056).
#if !TWILA_NO_BLUETOOTH
import CoreBluetooth
#endif

/// `bluetooth` (core.twl, ADR-056): Bluetooth Low Energy devices nearby,
/// with CoreBluetooth.
///
/// The runtime sends UUIDs in Twila's form (short "180D" for the Bluetooth
/// SIG's own, else the full one), which `CBUUID` reads and writes as is.
/// A failure answers `{"error": case}` with a `BluetoothError` case. iOS
/// asks the person the first time the app makes its central manager, so
/// that waits for the first call. A device's id is the UUID iOS gives it,
/// the same for this app on this phone.
enum TwilaBluetooth {
    static func register() {
        TwilaBridge.register("bluetooth", "scan") { args, reply in
            Central.shared.scan(args["services"] as? [String] ?? []) { reply($0) }
            return .later
        }
        TwilaBridge.register("bluetooth", "stopScan") { _, _ in
            Central.shared.stopScan()
            return .now(nil)
        }
        TwilaBridge.register("bluetooth", "connect") { args, reply in
            Central.shared.connect(args["device"] as? String ?? "", timeout: args["timeout"] as? Double ?? 10) { reply($0) }
            return .later
        }
        TwilaBridge.register("bluetooth", "disconnect") { args, _ in
            Central.shared.disconnect(args["device"] as? String ?? "")
            return .now(nil)
        }
        for kind in ["read", "write", "subscribe"] {
            TwilaBridge.register("bluetooth", kind) { args, reply in
                Central.shared.operate(
                    kind,
                    device: args["device"] as? String ?? "",
                    service: args["service"] as? String ?? "",
                    characteristic: args["characteristic"] as? String ?? "",
                    bytes: (args["bytes"] as? [Any] ?? []).compactMap { ($0 as? NSNumber)?.uint8Value }
                ) { reply($0) }
                return .later
            }
        }
    }

    static func error(_ c: String) -> [String: Any] { ["error": c] }

    /// `Permissions.status(.bluetooth)`.
    static func status(_ done: @escaping (PermissionStatus) -> Void) {
        #if TWILA_NO_BLUETOOTH
        done(Permissions.leftOut("bluetooth"))
        #else
        switch CBManager.authorization {
        case .allowedAlways: done(.granted)
        case .denied: done(.denied)
        case .restricted: done(.restricted)
        case .notDetermined: done(.notAsked)
        @unknown default: done(.denied)
        }
        #endif
    }

    /// `Permissions.ask(.bluetooth)`: iOS asks when the app first makes a
    /// central manager.
    static func ask(_ done: @escaping (Bool) -> Void) {
        #if TWILA_NO_BLUETOOTH
        _ = Permissions.leftOut("bluetooth")
        done(false)
        #else
        Central.shared.whenKnown { _ in done(CBManager.authorization == .allowedAlways) }
        #endif
    }
}

#if TWILA_NO_BLUETOOTH
/// This build has no CoreBluetooth: every call is `.denied`, and the log
/// says what to add.
private final class Central {
    static let shared = Central()
    private func no(_ reply: @escaping (Any?) -> Void) {
        _ = Permissions.leftOut("bluetooth")
        reply(TwilaBluetooth.error("denied"))
    }
    func scan(_ services: [String], _ reply: @escaping (Any?) -> Void) { no(reply) }
    func stopScan() {}
    func connect(_ id: String, timeout: Double, _ reply: @escaping (Any?) -> Void) { no(reply) }
    func disconnect(_ id: String) {}
    func operate(_ kind: String, device: String, service: String, characteristic: String, bytes: [UInt8], _ reply: @escaping (Any?) -> Void) { no(reply) }
}
#else
/// The app's one central manager and what's going on with it.
private final class Central: NSObject, CBCentralManagerDelegate, CBPeripheralDelegate {
    static let shared = Central()

    private var manager: CBCentralManager?
    /// Waiting for iOS to say whether Bluetooth can be used.
    private var waiting: [(CBManagerState) -> Void] = []
    /// Peripherals seen or connected, by id: iOS drops any it isn't given.
    private var peripherals: [String: CBPeripheral] = [:]
    /// A connect waiting, by id.
    private var connecting: [String: (Any?) -> Void] = [:]
    /// Services left to discover characteristics for, by id.
    private var discovering: [String: Int] = [:]
    /// Reads, writes and subscriptions waiting, by characteristic.
    private var ops: [ObjectIdentifier: [(Any?) -> Void]] = [:]

    /// `then` once iOS says how Bluetooth stands (it asks the person the
    /// first time).
    func whenKnown(_ then: @escaping (CBManagerState) -> Void) {
        if let m = manager, m.state != .unknown, m.state != .resetting {
            return then(m.state)
        }
        waiting.append(then)
        if manager == nil {
            manager = CBCentralManager(delegate: self, queue: .main, options: [CBCentralManagerOptionShowPowerAlertKey: false])
        }
    }

    /// Bluetooth can be used: `then`, else the reply is the case.
    private func usable(_ reply: @escaping (Any?) -> Void, _ then: @escaping (CBCentralManager) -> Void) {
        whenKnown { state in
            switch state {
            case .poweredOn: if let m = self.manager { then(m) } else { reply(TwilaBluetooth.error("failed")) }
            case .poweredOff: reply(TwilaBluetooth.error("off"))
            case .unauthorized: reply(TwilaBluetooth.error("denied"))
            case .unsupported: reply(TwilaBluetooth.error("unsupported"))
            default: reply(TwilaBluetooth.error("failed"))
            }
        }
    }

    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        guard central.state != .unknown, central.state != .resetting else { return }
        let all = waiting
        waiting = []
        all.forEach { $0(central.state) }
        if central.state != .poweredOn {
            // Off or taken away: what was connected has gone.
            for id in Array(peripherals.keys) { fail(id) }
        }
    }

    func scan(_ services: [String], _ reply: @escaping (Any?) -> Void) {
        usable(reply) { m in
            let uuids = services.isEmpty ? nil : services.map { CBUUID(string: $0) }
            m.scanForPeripherals(withServices: uuids, options: [CBCentralManagerScanOptionAllowDuplicatesKey: false])
            reply(nil)
        }
    }

    func stopScan() {
        manager?.stopScan()
    }

    func centralManager(_ central: CBCentralManager, didDiscover p: CBPeripheral, advertisementData ad: [String: Any], rssi RSSI: NSNumber) {
        let id = p.identifier.uuidString
        peripherals[id] = p
        let services = (ad[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID] ?? []).map { $0.uuidString }
        let found: [String: Any] = [
            "id": id,
            "name": ((ad[CBAdvertisementDataLocalNameKey] as? String) ?? p.name).map { $0 as Any } ?? NSNull(),
            // 127 is iOS's "no reading".
            "rssi": RSSI.intValue == 127 ? -100 : RSSI.intValue,
            "services": services,
        ]
        let json = TwilaBridge.json(found)
        TwilaBridge.send { TwilaNative.deviceEvent("bluetooth.found", json) }
    }

    func connect(_ id: String, timeout: Double, _ reply: @escaping (Any?) -> Void) {
        usable(reply) { m in
            var p = self.peripherals[id]
            if p == nil, let uuid = UUID(uuidString: id) {
                p = m.retrievePeripherals(withIdentifiers: [uuid]).first
            }
            guard let p else { return reply(TwilaBluetooth.error("notFound")) }
            if p.state == .connected, self.connecting[id] == nil {
                return reply(nil)
            }
            self.peripherals[id] = p
            p.delegate = self
            self.connecting[id]?(TwilaBluetooth.error("failed"))
            self.connecting[id] = reply
            m.connect(p)
            // iOS waits for ever for a device that's away: say so in time.
            DispatchQueue.main.asyncAfter(deadline: .now() + max(1, timeout)) {
                guard let waiting = self.connecting.removeValue(forKey: id) else { return }
                m.cancelPeripheralConnection(p)
                waiting(TwilaBluetooth.error("notFound"))
            }
        }
    }

    func centralManager(_ central: CBCentralManager, didConnect p: CBPeripheral) {
        p.discoverServices(nil)
    }

    func centralManager(_ central: CBCentralManager, didFailToConnect p: CBPeripheral, error: Error?) {
        connecting.removeValue(forKey: p.identifier.uuidString)?(TwilaBluetooth.error("failed"))
    }

    func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
        let id = p.identifier.uuidString
        let services = p.services ?? []
        if error != nil || services.isEmpty {
            connecting.removeValue(forKey: id)?(error == nil ? nil : TwilaBluetooth.error("failed"))
            return
        }
        discovering[id] = services.count
        for s in services { p.discoverCharacteristics(nil, for: s) }
    }

    func peripheral(_ p: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?) {
        let id = p.identifier.uuidString
        let left = (discovering[id] ?? 1) - 1
        discovering[id] = left
        if left <= 0 {
            discovering[id] = nil
            connecting.removeValue(forKey: id)?(nil)
        }
    }

    func disconnect(_ id: String) {
        guard let p = peripherals[id] else { return }
        manager?.cancelPeripheralConnection(p)
    }

    func centralManager(_ central: CBCentralManager, didDisconnectPeripheral p: CBPeripheral, error: Error?) {
        fail(p.identifier.uuidString)
    }

    /// The device `id` dropped: what waits on it fails.
    private func fail(_ id: String) {
        connecting.removeValue(forKey: id)?(TwilaBluetooth.error("disconnected"))
        discovering[id] = nil
        guard let p = peripherals[id] else { return }
        for s in p.services ?? [] {
            for c in s.characteristics ?? [] {
                ops.removeValue(forKey: ObjectIdentifier(c))?.forEach { $0(TwilaBluetooth.error("disconnected")) }
            }
        }
    }

    func operate(_ kind: String, device: String, service: String, characteristic: String, bytes: [UInt8], _ reply: @escaping (Any?) -> Void) {
        guard let p = peripherals[device], p.state == .connected else {
            return reply(TwilaBluetooth.error("disconnected"))
        }
        let s = CBUUID(string: service)
        let u = CBUUID(string: characteristic)
        guard let c = p.services?.first(where: { $0.uuid == s })?.characteristics?.first(where: { $0.uuid == u }) else {
            return reply(TwilaBluetooth.error("notFound"))
        }
        switch kind {
        case "read":
            ops[ObjectIdentifier(c), default: []].append(reply)
            p.readValue(for: c)
        case "write":
            // With a response when the characteristic gives one.
            if c.properties.contains(.write) {
                ops[ObjectIdentifier(c), default: []].append(reply)
                p.writeValue(Data(bytes), for: c, type: .withResponse)
            } else {
                p.writeValue(Data(bytes), for: c, type: .withoutResponse)
                reply(nil)
            }
        default:
            ops[ObjectIdentifier(c), default: []].append(reply)
            p.setNotifyValue(true, for: c)
        }
    }

    /// The first call waiting on `c` gets `answer`.
    private func answer(_ c: CBCharacteristic, _ answer: Any?) -> Bool {
        let key = ObjectIdentifier(c)
        guard var waiting = ops[key], !waiting.isEmpty else { return false }
        let first = waiting.removeFirst()
        ops[key] = waiting.isEmpty ? nil : waiting
        first(answer)
        return true
    }

    func peripheral(_ p: CBPeripheral, didUpdateValueFor c: CBCharacteristic, error: Error?) {
        let bytes = [UInt8](c.value ?? Data()).map { Int($0) }
        // A read waiting takes it; otherwise it's a notification.
        if !c.isNotifying || ops[ObjectIdentifier(c)] != nil {
            if answer(c, error == nil ? bytes : TwilaBluetooth.error("failed")) { return }
        }
        guard error == nil, c.isNotifying, let service = c.service else { return }
        let reading: [String: Any] = [
            "device": p.identifier.uuidString,
            "service": service.uuid.uuidString,
            "characteristic": c.uuid.uuidString,
            "bytes": bytes,
        ]
        let json = TwilaBridge.json(reading)
        TwilaBridge.send { TwilaNative.deviceEvent("bluetooth.reading", json) }
    }

    func peripheral(_ p: CBPeripheral, didWriteValueFor c: CBCharacteristic, error: Error?) {
        _ = answer(c, error == nil ? nil : TwilaBluetooth.error("failed"))
    }

    func peripheral(_ p: CBPeripheral, didUpdateNotificationStateFor c: CBCharacteristic, error: Error?) {
        _ = answer(c, error == nil ? nil : TwilaBluetooth.error("failed"))
    }
}
#endif
