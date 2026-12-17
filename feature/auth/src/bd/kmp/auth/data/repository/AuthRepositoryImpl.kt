package bd.kmp.auth.data.repository

import bd.kmp.auth.data.AuthClientInfo
import bd.kmp.auth.data.datasource.remote.api.AuthApi
import bd.kmp.auth.data.datasource.remote.dto.AcceptancesRequestDto
import bd.kmp.auth.data.datasource.remote.dto.CodeRequestDto
import bd.kmp.auth.data.datasource.remote.dto.IdTokenRequestDto
import bd.kmp.auth.data.datasource.remote.dto.RegisterRequestDto
import bd.kmp.auth.data.datasource.remote.dto.SessionDto
import bd.kmp.auth.data.datasource.remote.dto.SignInRequestDto
import bd.kmp.auth.data.datasource.remote.dto.VerifyCodeRequestDto
import bd.kmp.auth.data.mapper.toAuthError
import bd.kmp.auth.data.mapper.toDomain
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.common.error.UiError
import bd.kmp.network.AuthTokens
import bd.kmp.network.HttpStatusException
import bd.kmp.network.ResultNet
import bd.kmp.network.TokenStore
import bd.kmp.network.asNetworkError
import bd.kmp.network.toUiError
import kotlinx.coroutines.CancellationException

/**
 * @param onTokensChanged drops the tokens the HTTP client keeps in memory
 *   (`HttpClient.forgetCachedTokens()`), so the next request uses the new ones.
 */
class AuthRepositoryImpl(
    private val api: AuthApi,
    private val store: TokenStore,
    private val onTokensChanged: () -> Unit,
    private val client: AuthClientInfo,
) : AuthRepository {

    override suspend fun signIn(email: String, password: String) =
        session { api.signIn(SignInRequestDto(email, password)) }

    override suspend fun register(email: String, password: String, name: String?) =
        session { api.register(RegisterRequestDto(email, password, name)) }

    override suspend fun acceptLegalForSignUp(): ResultNet<Unit, AuthError> = authCall {
        val ids = LEGAL_TYPES.mapNotNull { api.legalVersionId(it) }
        if (ids.isNotEmpty()) {
            api.accept(
                AcceptancesRequestDto(
                    versionIds = ids,
                    source = SOURCE_SIGN_UP,
                    locale = client.locale(),
                    platform = client.platform,
                    appBuild = client.appBuild,
                ),
            )
        }
    }

    override suspend fun sendCode(email: String) = authCall { api.sendCode(CodeRequestDto(email)) }

    override suspend fun verifyCode(email: String, code: String) =
        session { api.verifyCode(VerifyCodeRequestDto(email, code)) }

    override suspend fun signInWith(provider: SocialProvider, credential: SocialCredential) = session {
        api.idToken(
            provider = provider.name.lowercase(),
            body = IdTokenRequestDto(credential.idToken, credential.nonce, credential.name),
        )
    }

    override suspend fun currentUser(): ResultNet<AuthUser?, AuthError> {
        if (store.load() == null) return ResultNet.Success(null)
        return when (val result = authCall { api.me().toDomain() }) {
            is ResultNet.Success -> result
            // The client already tried a refresh: the session is over.
            is ResultNet.Error -> if (result.error.isSignedOut()) ResultNet.Success(null) else result
        }
    }

    override suspend fun signOut() {
        // The server forgets this sign-in when it can be reached; the device always does.
        authCall { api.signOut() }
        store.clear()
        onTokensChanged()
    }

    /** Keeps the new tokens, then answers with the user. */
    private suspend fun session(call: suspend () -> SessionDto): ResultNet<AuthUser, AuthError> = authCall {
        val session = call()
        val access = session.accessToken
        if (access.isNullOrBlank()) throw IllegalStateException("No access token in the answer")
        store.save(AuthTokens(access = access, refresh = session.refreshToken))
        onTokensChanged()
        (session.user ?: api.me()).toDomain()
    }

    private suspend fun <T> authCall(block: suspend () -> T): ResultNet<T, AuthError> =
        try {
            ResultNet.Success(block())
        } catch (e: CancellationException) {
            throw e
        } catch (e: HttpStatusException) {
            ResultNet.Error(e.toAuthError())
        } catch (e: Exception) {
            ResultNet.Error(AuthError.Network(e.asNetworkError().toUiError()))
        }

    private fun AuthError.isSignedOut() = this is AuthError.Network && error == UiError.Unauthorized

    private companion object {
        val LEGAL_TYPES = listOf("terms", "privacy")
        const val SOURCE_SIGN_UP = "signup"
    }
}
