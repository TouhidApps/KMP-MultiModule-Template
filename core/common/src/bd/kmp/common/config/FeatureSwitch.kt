package bd.kmp.common.config

/**
 * A switch an admin turns on or off on `/admin/features`, without a release.
 * [key] is the server's key and never changes. [defaultOn] is used only until
 * the app has loaded a config once; after that a switch the server doesn't
 * send is off (docs/features/feature-switches.md).
 */
data class FeatureSwitch(val key: String, val defaultOn: Boolean)

/** The switches the app reads. Add one here when a module declares it on the server. */
object FeatureSwitches {
    /** New sign-ups. Off: the app hides "Create account". */
    val SignUp = FeatureSwitch(key = "users.sign_up", defaultOn = true)
}
