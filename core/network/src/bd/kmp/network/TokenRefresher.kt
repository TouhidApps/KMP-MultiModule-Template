package bd.kmp.network

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What the server said to a refresh token. */
sealed interface RefreshResult {
    /** A new pair; the old refresh token is spent. */
    data class Refreshed(val tokens: AuthTokens) : RefreshResult

    /** Spent, revoked or expired (`401`/`400`/`403`): sign in again. */
    data object Rejected : RefreshResult

    /** No answer, or a server problem: keep the tokens and try later. */
    data object Failed : RefreshResult
}

/** Trades a refresh token for a new pair. */
fun interface TokenRefresher {
    suspend fun refresh(refreshToken: String): RefreshResult
}

/** The paths of the sign-in API used by this module. */
object AuthApiUrls {
    const val REFRESH = "api/v1/auth/refresh"
}

@Serializable
internal data class RefreshRequestDto(@SerialName("refreshToken") val refreshToken: String)

/** The token part of a sign-in or refresh answer (`docs/features/app-auth.md`). */
@Serializable
data class TokenPairDto(
    @SerialName("accessToken") val accessToken: String? = null,
    @SerialName("refreshToken") val refreshToken: String? = null,
    @SerialName("expiresIn") val expiresIn: Long? = null,
)

/**
 * `POST api/v1/auth/refresh` with [client], which must not send tokens
 * itself (create it with [NoTokenProvider]), so a refresh can never
 * trigger another refresh.
 */
class ApiTokenRefresher(private val client: HttpClient) : TokenRefresher {

    override suspend fun refresh(refreshToken: String): RefreshResult =
        try {
            val pair = client.post(AuthApiUrls.REFRESH) {
                contentType(ContentType.Application.Json)
                setBody(RefreshRequestDto(refreshToken))
            }.body<ApiEnvelope<TokenPairDto>>().requireData()
            val access = pair.accessToken
            if (access.isNullOrBlank()) RefreshResult.Failed
            else RefreshResult.Refreshed(AuthTokens(access = access, refresh = pair.refreshToken))
        } catch (e: CancellationException) {
            throw e
        } catch (e: HttpStatusException) {
            if (e.code in REJECTED) RefreshResult.Rejected else RefreshResult.Failed
        } catch (e: Exception) {
            RefreshResult.Failed
        }

    private companion object {
        val REJECTED = setOf(400, 401, 403)
    }
}
