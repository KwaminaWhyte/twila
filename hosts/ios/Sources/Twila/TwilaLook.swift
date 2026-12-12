/// The look the person picked (`Appearance`, ADR-060): `system`, `light` or
/// `dark`, and which shows. The runtime says it; the view controller takes
/// it up as it starts and before the ops drawn in it.
enum TwilaLook {
    static var mode = "system"
    static var dark: Bool?
}
