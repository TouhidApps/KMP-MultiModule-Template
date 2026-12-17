package bd.kmp.auth.domain

import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider

/**
 * Signs in with Google or Apple through the platform's SDK. The template binds
 * [NoSocialSignIn], so their buttons stay hidden; an app module binds a real one
 * (Credential Manager on Android, AuthenticationServices on iOS). See
 * docs/features/app-sign-in.md.
 */
interface SocialSignIn {
    fun isAvailable(provider: SocialProvider): Boolean

    /** The provider's ID token, or null when the user cancelled. */
    suspend fun credential(provider: SocialProvider): SocialCredential?
}

object NoSocialSignIn : SocialSignIn {
    override fun isAvailable(provider: SocialProvider) = false
    override suspend fun credential(provider: SocialProvider): SocialCredential? = null
}
