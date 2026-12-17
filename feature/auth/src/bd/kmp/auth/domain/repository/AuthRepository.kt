package bd.kmp.auth.domain.repository

import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.network.ResultNet

/** Each successful sign-in keeps the new tokens before it returns. */
interface AuthRepository {
    suspend fun signIn(email: String, password: String): ResultNet<AuthUser, AuthError>
    suspend fun register(email: String, password: String, name: String?): ResultNet<AuthUser, AuthError>

    /** Accepts the Terms and Privacy policy in effect (`source: signup`). */
    suspend fun acceptLegalForSignUp(): ResultNet<Unit, AuthError>
    suspend fun sendCode(email: String): ResultNet<Unit, AuthError>
    suspend fun verifyCode(email: String, code: String): ResultNet<AuthUser, AuthError>
    suspend fun signInWith(provider: SocialProvider, credential: SocialCredential): ResultNet<AuthUser, AuthError>

    /** The signed-in user, or null when signed out. */
    suspend fun currentUser(): ResultNet<AuthUser?, AuthError>

    /** Ends this sign-in on the server when it can, and always on the device. */
    suspend fun signOut()
}
