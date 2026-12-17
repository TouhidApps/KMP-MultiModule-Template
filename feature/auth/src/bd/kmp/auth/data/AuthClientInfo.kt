package bd.kmp.auth.data

/** What the legal acceptance records about the app (docs/features/legal.md). */
data class AuthClientInfo(
    /** `android`, `ios`, `desktop` or `web`. */
    val platform: String,
    val appBuild: Int,
    /** The app's language now, e.g. `bn`. */
    val locale: () -> String,
)
