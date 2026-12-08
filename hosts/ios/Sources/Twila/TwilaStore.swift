import StoreKit
import UIKit

/// In-app purchases with StoreKit 2 (core.twl `Store`, ADR-036):
/// `products`, `buy`, `entitlements` and `restore`, and purchases that
/// complete outside `buy` (Ask to Buy approved, a renewal, a purchase on
/// another phone) for the app's `on purchase(t)`.
///
/// A transaction goes to the app with its signed form (the JWS) as
/// `receipt`, for the app's server to check with Apple. Twila finishes a
/// transaction once it has handed it to the app.
enum Purchases {
    /// Products the App Store gave, by id, for `buy`.
    nonisolated(unsafe) static var known: [String: Product] = [:]
    nonisolated(unsafe) static var listening: Task<Void, Never>?

    static func register() {
        TwilaBridge.register("store", "products") { args, reply in
            let ids = args["ids"] as? [String] ?? []
            Task { @MainActor in
                do {
                    let found = try await Product.products(for: ids)
                    for p in found { known[p.id] = p }
                    // In the order asked for.
                    let order = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($1, $0) })
                    reply(found.sorted { (order[$0.id] ?? 0) < (order[$1.id] ?? 0) }.map(json))
                } catch {
                    NSLog("Twila: the App Store gave no products: %@", "\(error)")
                    reply([])
                }
            }
            return .later
        }
        TwilaBridge.register("store", "buy") { args, reply in
            let id = (args["product"] as? [String: Any])?["id"] as? String ?? ""
            Task { @MainActor in reply(await buy(id)) }
            return .later
        }
        TwilaBridge.register("store", "entitlements") { _, reply in
            Task { @MainActor in reply(await entitlements()) }
            return .later
        }
        TwilaBridge.register("store", "restore") { _, reply in
            Task { @MainActor in
                // Asks the person to sign in to the App Store if needed.
                do { try await AppStore.sync() } catch { NSLog("Twila: restore: %@", "\(error)") }
                reply(await entitlements())
            }
            return .later
        }
        listen()
    }

    @MainActor
    static func buy(_ id: String) async -> [String: Any] {
        var product = known[id]
        if product == nil {
            product = try? await Product.products(for: [id]).first
        }
        guard let product else { return failed("The App Store doesn't sell \(id)") }
        do {
            let result: Product.PurchaseResult
            if let scene = TwilaBridge.controller?.view.window?.windowScene {
                result = try await product.purchase(confirmIn: scene)
            } else {
                result = try await product.purchase()
            }
            switch result {
            case .success(let check):
                guard case .verified(let t) = check else {
                    return failed("The App Store couldn't confirm the purchase")
                }
                let out = json(t, check.jwsRepresentation)
                await t.finish()
                return ["status": "purchased", "transaction": out, "error": NSNull()]
            case .pending:
                return ["status": "pending", "transaction": NSNull(), "error": NSNull()]
            case .userCancelled:
                return ["status": "cancelled", "transaction": NSNull(), "error": NSNull()]
            @unknown default:
                return failed("The App Store gave an answer Twila doesn't know")
            }
        } catch {
            return failed(error.localizedDescription)
        }
    }

    static func failed(_ why: String) -> [String: Any] {
        ["status": "failed", "transaction": NSNull(), "error": why]
    }

    /// Products bought once and subscriptions that haven't run out.
    static func entitlements() async -> [[String: Any]] {
        var out: [[String: Any]] = []
        for await check in Transaction.currentEntitlements {
            if case .verified(let t) = check, t.revocationDate == nil {
                out.append(json(t, check.jwsRepresentation))
            }
        }
        return out
    }

    /// Transactions that complete outside `buy` come here, unfinished ones
    /// from before too, as soon as the app starts.
    static func listen() {
        guard listening == nil else { return }
        listening = Task.detached {
            for await check in Transaction.updates {
                guard case .verified(let t) = check else { continue }
                let event = TwilaBridge.json(json(t, check.jwsRepresentation))
                let refunded = t.revocationDate != nil
                await t.finish()
                if refunded { continue }
                await MainActor.run {
                    TwilaBridge.send { TwilaNative.deviceEvent("purchase", event) }
                }
            }
        }
    }

    static func json(_ p: Product) -> [String: Any] {
        var period: Any = NSNull()
        if let s = p.subscription?.subscriptionPeriod {
            let unit = switch s.unit {
            case .day: "day"
            case .week: "week"
            case .month: "month"
            case .year: "year"
            @unknown default: "month"
            }
            period = s.value == 1 ? unit : "\(s.value) \(unit)s"
        }
        return [
            "id": p.id,
            "title": p.displayName,
            "description": p.description,
            "price": p.displayPrice,
            "period": period,
        ]
    }

    static func json(_ t: Transaction, _ jws: String) -> [String: Any] {
        [
            "id": String(t.id),
            "product": t.productID,
            "at": t.purchaseDate.timeIntervalSince1970,
            "expires": t.expirationDate.map { $0.timeIntervalSince1970 as Any } ?? NSNull(),
            "receipt": jws,
            "store": "appStore",
        ]
    }
}
