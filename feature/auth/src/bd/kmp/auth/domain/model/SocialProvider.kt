package bd.kmp.auth.domain.model

enum class SocialProvider { Google, Apple }

/**
 * What the provider's SDK returns: the ID token (never an access token), the
 * nonce the app put in it, and the name Apple gives on the first sign-in only.
 */
data class SocialCredential(
    val idToken: String,
    val nonce: String? = null,
    val name: String? = null,
)
