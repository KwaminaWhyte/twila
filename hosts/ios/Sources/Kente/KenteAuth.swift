import AuthenticationServices
import UIKit

/// Sign-in (ADR-033). The runtime runs OAuth with PKCE and trades the code
/// for tokens; this shows the pages that need the phone:
///
/// - `auth.browse`: the provider's page in ASWebAuthenticationSession, which
///   catches the redirect to the app's scheme itself. Answers the address
///   it came back to, or nil when the person closed the sheet.
/// - `auth.apple`: Sign in with Apple's own sheet. Answers the credential's
///   user, identity token, authorization code, email and name, nil when
///   cancelled, or `{error}`. The app needs the Sign in with Apple
///   capability (`kente build ios` adds it for `[auth.apple]`).
enum AuthServices {
    private static var session: ASWebAuthenticationSession?
    private static var apple: AppleSignIn?
    private static let anchor = Anchor()

    static func register() {
        KenteBridge.register("auth", "browse") { args, reply in
            guard let s = args["url"] as? String, let url = URL(string: s) else { return .now(nil) }
            let scheme = (args["scheme"] as? String).flatMap { $0.isEmpty ? nil : $0 }
            session?.cancel()
            let s2 = ASWebAuthenticationSession(url: url, callbackURLScheme: scheme) { back, _ in
                AuthServices.session = nil
                // Cancelled or failed: nil, and the runtime says none.
                reply(back?.absoluteString)
            }
            s2.presentationContextProvider = anchor
            session = s2
            guard s2.start() else {
                session = nil
                return .now(nil)
            }
            return .later
        }
        KenteBridge.register("auth", "apple") { args, reply in
            let request = ASAuthorizationAppleIDProvider().createRequest()
            let scopes = (args["scopes"] as? String ?? "").split(separator: " ")
            request.requestedScopes = scopes.compactMap {
                switch $0 {
                case "name": .fullName
                case "email": .email
                default: nil
                }
            }
            request.nonce = args["nonce"] as? String
            let d = AppleSignIn { value in
                AuthServices.apple = nil
                reply(value)
            }
            apple = d
            let c = ASAuthorizationController(authorizationRequests: [request])
            c.delegate = d
            c.presentationContextProvider = anchor
            c.performRequests()
            return .later
        }
    }
}

/// Where the sheets show: the app's window.
private final class Anchor: NSObject, ASWebAuthenticationPresentationContextProviding,
    ASAuthorizationControllerPresentationContextProviding
{
    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor { window() }
    func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor { window() }

    private func window() -> ASPresentationAnchor {
        if let w = KenteBridge.controller?.view.window { return w }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return scenes.flatMap(\.windows).first { $0.isKeyWindow } ?? UIWindow()
    }
}

private final class AppleSignIn: NSObject, ASAuthorizationControllerDelegate {
    let done: (Any?) -> Void

    init(_ done: @escaping (Any?) -> Void) { self.done = done }

    func authorizationController(controller: ASAuthorizationController, didCompleteWithAuthorization authorization: ASAuthorization) {
        guard let c = authorization.credential as? ASAuthorizationAppleIDCredential else {
            done(["error": "Apple gave no Apple ID"])
            return
        }
        var out: [String: Any] = ["user": c.user]
        if let t = c.identityToken { out["idToken"] = String(decoding: t, as: UTF8.self) }
        if let code = c.authorizationCode { out["code"] = String(decoding: code, as: UTF8.self) }
        // Apple gives the email and name the first time only.
        if let e = c.email { out["email"] = e }
        if let n = c.fullName {
            let name = PersonNameComponentsFormatter().string(from: n)
            if !name.isEmpty { out["name"] = name }
        }
        done(out)
    }

    func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: Error) {
        if (error as? ASAuthorizationError)?.code == .canceled {
            done(nil)
        } else {
            done(["error": error.localizedDescription])
        }
    }
}
