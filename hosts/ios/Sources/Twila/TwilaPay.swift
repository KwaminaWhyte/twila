import UIKit
// Apps that never call `Pay` leave this code out (`twila build ios` sets
// TWILA_NO_PAY from what the app calls, ADR-043).
#if !TWILA_NO_PAY
import PassKit
#endif

/// `Pay.available` and `Pay.request` (core.twl, ADR-043): Apple Pay's sheet.
/// The runtime gives what twila.toml's `[pay]` says (the merchant id, the
/// country, the cards taken) with the amount and its label. A payment
/// answers `{token, card, network, wallet}`, where `token` is the payment
/// data as JSON text for the app's server and its payment provider; nil
/// when the person closed the sheet; `{error}` when it couldn't show. The
/// sheet says it's done once the token is here: the server charges it after.
/// The app needs the Apple Pay capability with the merchant id, which
/// `twila build ios` adds for apps that call `Pay.request`.
enum TwilaPay {
    static func register() {
        TwilaBridge.register("pay", "available") { args, _ in
            #if TWILA_NO_PAY
            return .now(false)
            #else
            let merchant = args["merchant"] as? String ?? ""
            let networks = PaySheet.networks(args["networks"])
            return .now(!merchant.isEmpty && PKPaymentAuthorizationController.canMakePayments(usingNetworks: networks))
            #endif
        }
        TwilaBridge.register("pay", "request") { args, reply in
            #if TWILA_NO_PAY
            return .now(["error": "this build has no Apple Pay"])
            #else
            return PaySheet.show(args, reply)
            #endif
        }
    }
}

#if !TWILA_NO_PAY
private final class PaySheet: NSObject, PKPaymentAuthorizationControllerDelegate {
    nonisolated(unsafe) static var showing: PaySheet?
    let reply: (Any?) -> Void
    var paid: [String: Any]?

    init(_ reply: @escaping (Any?) -> Void) { self.reply = reply }

    #if targetEnvironment(macCatalyst)
    /// On a Mac the sheet hangs from the app's window.
    func presentationWindow(for controller: PKPaymentAuthorizationController) -> UIWindow? {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
    }
    #endif

    static func networks(_ names: Any?) -> [PKPaymentNetwork] {
        ((names as? [String]) ?? []).compactMap {
            switch $0 {
            case "visa": .visa
            case "mastercard": .masterCard
            case "amex": .amex
            case "discover": .discover
            case "jcb": .JCB
            case "maestro": .maestro
            case "interac": .interac
            default: nil
            }
        }
    }

    static func show(_ args: [String: Any], _ reply: @escaping (Any?) -> Void) -> TwilaBridge.Answer {
        let merchant = args["merchant"] as? String ?? ""
        if merchant.isEmpty {
            return .now(["error": "twila.toml's `[pay]` has no `merchant`: Apple Pay needs the app's merchant id"])
        }
        let request = PKPaymentRequest()
        request.merchantIdentifier = merchant
        request.countryCode = args["country"] as? String ?? "US"
        request.currencyCode = args["currency"] as? String ?? "USD"
        request.supportedNetworks = networks(args["networks"])
        request.merchantCapabilities = .threeDSecure
        let amount = NSDecimalNumber(string: args["amount"] as? String ?? "0")
        let label = args["label"] as? String ?? ""
        let name = args["name"] as? String ?? ""
        // Apple's sheet: what it's for, then who's paid with the total.
        var items = [PKPaymentSummaryItem(label: label, amount: amount)]
        if !name.isEmpty { items.append(PKPaymentSummaryItem(label: name, amount: amount)) }
        request.paymentSummaryItems = items
        let sheet = PaySheet(reply)
        let c = PKPaymentAuthorizationController(paymentRequest: request)
        c.delegate = sheet
        showing = sheet
        c.present { shown in
            if !shown {
                PaySheet.showing = nil
                reply(["error": "Apple Pay couldn't show: check the merchant id and that a card is set up"])
            }
        }
        return .later
    }

    func paymentAuthorizationController(
        _ controller: PKPaymentAuthorizationController,
        didAuthorizePayment payment: PKPayment,
        handler completion: @escaping (PKPaymentAuthorizationResult) -> Void
    ) {
        let t = payment.token
        paid = [
            "token": String(decoding: t.paymentData, as: UTF8.self),
            "card": t.paymentMethod.displayName ?? "",
            "network": t.paymentMethod.network?.rawValue ?? "",
            "wallet": "applePay",
        ]
        completion(PKPaymentAuthorizationResult(status: .success, errors: nil))
    }

    func paymentAuthorizationControllerDidFinish(_ controller: PKPaymentAuthorizationController) {
        controller.dismiss {
            PaySheet.showing = nil
            // No payment: the person closed the sheet.
            self.reply(self.paid)
        }
    }
}
#endif
