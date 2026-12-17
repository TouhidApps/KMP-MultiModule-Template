package bd.kmp.auth.data.datasource.remote.api

import bd.kmp.auth.data.datasource.remote.dto.AcceptancesRequestDto
import bd.kmp.auth.data.datasource.remote.dto.CodeRequestDto
import bd.kmp.auth.data.datasource.remote.dto.IdTokenRequestDto
import bd.kmp.auth.data.datasource.remote.dto.LegalDocumentDto
import bd.kmp.auth.data.datasource.remote.dto.RegisterRequestDto
import bd.kmp.auth.data.datasource.remote.dto.SessionDto
import bd.kmp.auth.data.datasource.remote.dto.SignInRequestDto
import bd.kmp.auth.data.datasource.remote.dto.UserDto
import bd.kmp.auth.data.datasource.remote.dto.VerifyCodeRequestDto
import bd.kmp.network.ApiEnvelope
import bd.kmp.network.HttpStatusException
import bd.kmp.network.requireData
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.contentType

/** Relative paths, so a path-based UAT base URL keeps its `/uat/` prefix. */
internal object AuthUrls {
    const val SIGN_IN = "api/v1/auth/sign-in"
    const val REGISTER = "api/v1/auth/register"
    const val CODE = "api/v1/auth/code"
    const val VERIFY_CODE = "api/v1/auth/verify-code"
    const val SIGN_OUT = "api/v1/auth/sign-out"
    const val ME = "api/v1/me"
    const val ACCEPTANCES = "api/v1/legal/acceptances"
    fun idToken(provider: String) = "api/v1/auth/$provider"
    fun legal(type: String) = "api/v1/legal/$type"
}

class AuthApiImpl(private val client: HttpClient) : AuthApi {

    override suspend fun signIn(body: SignInRequestDto): SessionDto = postSession(AuthUrls.SIGN_IN, body)

    override suspend fun register(body: RegisterRequestDto): SessionDto = postSession(AuthUrls.REGISTER, body)

    override suspend fun sendCode(body: CodeRequestDto) {
        postJson(AuthUrls.CODE, body)
    }

    override suspend fun verifyCode(body: VerifyCodeRequestDto): SessionDto = postSession(AuthUrls.VERIFY_CODE, body)

    override suspend fun idToken(provider: String, body: IdTokenRequestDto): SessionDto =
        postSession(AuthUrls.idToken(provider), body)

    override suspend fun me(): UserDto = client.get(AuthUrls.ME).body<ApiEnvelope<UserDto>>().requireData()

    override suspend fun signOut() {
        client.post(AuthUrls.SIGN_OUT)
    }

    override suspend fun legalVersionId(type: String): String? =
        try {
            client.get(AuthUrls.legal(type)).body<ApiEnvelope<LegalDocumentDto>>().requireData().id
        } catch (e: HttpStatusException) {
            if (e.code == NOT_FOUND) null else throw e
        }

    override suspend fun accept(body: AcceptancesRequestDto) {
        postJson(AuthUrls.ACCEPTANCES, body)
    }

    private suspend inline fun <reified T : Any> postSession(path: String, body: T): SessionDto =
        postJson(path, body).body<ApiEnvelope<SessionDto>>().requireData()

    private suspend inline fun <reified T : Any> postJson(path: String, body: T): HttpResponse =
        client.post(path) {
            contentType(ContentType.Application.Json)
            setBody(body)
        }

    private companion object {
        const val NOT_FOUND = 404
    }
}
