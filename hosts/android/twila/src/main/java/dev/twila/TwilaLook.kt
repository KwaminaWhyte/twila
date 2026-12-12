package dev.twila

/**
 * The look the person picked (`Appearance`, ADR-060): light, dark or as
 * the phone is. The runtime says it at launch and when it changes, before
 * the ops drawn in it; the activity takes the colors then.
 */
internal object TwilaLook {
    /** `system`, `light` or `dark`. */
    var mode = "system"
        private set
    /** What shows; null until the runtime has said anything. */
    var dark: Boolean? = null
        private set

    fun register() {
        TwilaBridge.register("appearance", "changed") { args, _ ->
            mode = args.optString("mode", "system")
            dark = args.optBoolean("dark")
            TwilaBridge.activity?.lookChanged()
            TwilaBridge.Answer.Now(null)
        }
    }
}
