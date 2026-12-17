package bd.kmp.auth.data.datasource.remote.api

import bd.kmp.auth.data.datasource.remote.dto.AcceptancesRequestDto
import bd.kmp.auth.data.datasource.remote.dto.CodeRequestDto
import bd.kmp.auth.data.datasource.remote.dto.IdTokenRequestDto
import bd.kmp.auth.data.datasource.remote.dto.RegisterRequestDto
import bd.kmp.auth.data.datasource.remote.dto.SessionDto
import bd.kmp.auth.data.datasource.remote.dto.SignInRequestDto
import bd.kmp.auth.data.datasource.remote.dto.UserDto
import bd.kmp.auth.data.datasource.remote.dto.VerifyCodeRequestDto

/** The sign-in API (docs/features/app-auth.md). Throws on failure. */
interface AuthApi {
    suspend fun signIn(body: SignInRequestDto): SessionDto
    suspend fun register(body: RegisterRequestDto): SessionDto
    suspend fun sendCode(body: CodeRequestDto)
    suspend fun verifyCode(body: VerifyCodeRequestDto): SessionDto

    /** [provider] is the path segment: `google` or `apple`. */
    suspend fun idToken(provider: String, body: IdTokenRequestDto): SessionDto
    suspend fun me(): UserDto
    suspend fun signOut()

    /** The id of the version in effect of `terms` or `privacy`, or null before the first publish. */
    suspend fun legalVersionId(type: String): String?
    suspend fun accept(body: AcceptancesRequestDto)
}
