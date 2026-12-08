import CoreTelephony
import UIKit

/// `esim` (core.twl, ADR-044): installing an eSIM the person bought in the
/// app, and the phone's mobile data settings.
///
/// - With Apple's carrier eSIM entitlement (Apple grants it to carriers
///   and their partners on request), `CTCellularPlanProvisioning` installs
///   in the app and says how it went: `.installed`, `.cancelled`,
///   `.failed`. Without it, `supportsCellularPlan()` is false.
/// - Without it, iOS 17.4 and later take the code through Apple's own
///   install link (esimsetup.apple.com), which needs no entitlement; iOS's
///   setup then shows and the app can't tell how it ends: `.handedOff`.
/// - Before iOS 17.4 with no entitlement there is no way: `.unsupported`.
enum ESims {
    static func register() {
        TwilaBridge.register("esim", "available") { _, _ in .now(available()) }
        TwilaBridge.register("esim", "install") { args, reply in
            install(args["code"] as? String ?? "") { reply($0) }
            return .later
        }
        // There is no public address for Settings' mobile data page; this
        // one is what iOS opens from its own links. Where it doesn't open,
        // the app's page in Settings does.
        TwilaBridge.register("esim", "openSettings") { _, _ in
            DispatchQueue.main.async {
                let app = UIApplication.shared
                let mine = URL(string: UIApplication.openSettingsURLString)
                guard let url = URL(string: "App-Prefs:MOBILE_DATA_SETTINGS_ID") else {
                    if let mine { app.open(mine) }
                    return
                }
                app.open(url) { ok in
                    if !ok, let mine { app.open(mine) }
                }
            }
            return .now(nil)
        }
    }

    /// The app holds Apple's carrier eSIM entitlement.
    private static var entitled: Bool { CTCellularPlanProvisioning().supportsCellularPlan() }

    /// The phone has an eSIM and the app can start installing one.
    static func available() -> Bool {
        #if targetEnvironment(simulator)
        return false
        #else
        if entitled { return true }
        guard #available(iOS 17.4, *) else { return false }
        return CTCellularPlanProvisioning().supportsEmbeddedSIM || hasESim(model())
        #endif
    }

    static func install(_ raw: String, _ done: @escaping (String) -> Void) {
        let code = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !code.isEmpty else { return done("failed") }
        guard available() else { return done("unsupported") }
        if entitled, let request = request(code) {
            CTCellularPlanProvisioning().addPlan(with: request) { result in
                switch result {
                case .success: done("installed")
                case .cancel: done("cancelled")
                case .fail: done("failed")
                // iOS couldn't say: the person finishes in Settings.
                default: done("handedOff")
                }
            }
            return
        }
        guard #available(iOS 17.4, *) else { return done("unsupported") }
        // Apple's link wants the code as the QR code reads, "LPA:1$...".
        let full = code.uppercased().hasPrefix("LPA:") ? code : "LPA:" + code
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "$&+=?#")
        let data = full.addingPercentEncoding(withAllowedCharacters: allowed) ?? full
        guard let url = URL(string: "https://esimsetup.apple.com/esim_qrcode_provisioning?carddata=\(data)") else {
            return done("failed")
        }
        DispatchQueue.main.async {
            UIApplication.shared.open(url) { ok in done(ok ? "handedOff" : "failed") }
        }
    }

    /// "LPA:1$smdp.example.com$MATCHING-ID" (and an optional OID and
    /// "confirmation code needed" flag after) as a request.
    private static func request(_ code: String) -> CTCellularPlanProvisioningRequest? {
        var text = code
        if text.uppercased().hasPrefix("LPA:") { text = String(text.dropFirst(4)) }
        let parts = text.split(separator: "$", omittingEmptySubsequences: false).map(String.init)
        guard parts.count >= 2, parts[0] == "1", !parts[1].isEmpty else { return nil }
        let r = CTCellularPlanProvisioningRequest()
        r.address = parts[1]
        if parts.count > 2, !parts[2].isEmpty { r.matchingID = parts[2] }
        if parts.count > 3, !parts[3].isEmpty { r.oid = parts[3] }
        return r
    }

    /// The hardware model: "iPhone15,2".
    private static func model() -> String {
        var info = utsname()
        uname(&info)
        return withUnsafeBytes(of: &info.machine) { b in
            String(decoding: b.prefix { $0 != 0 }, as: UTF8.self)
        }
    }

    /// Every iPhone since the XS (iPhone11,x) has an eSIM. Only an iPad's
    /// cellular models have one, and iOS says which (`supportsEmbeddedSIM`)
    /// only to apps with the entitlement, so without it an iPad is
    /// `.unsupported`.
    private static func hasESim(_ model: String) -> Bool {
        guard model.hasPrefix("iPhone"),
              let major = Int(model.dropFirst(6).prefix { $0.isNumber }) else { return false }
        return major >= 11
    }
}
