package bd.kmp.auth

import bd.kmp.auth.data.AuthClientInfo
import bd.kmp.auth.data.datasource.remote.api.AuthApiImpl
import bd.kmp.auth.data.repository.AuthRepositoryImpl
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.common.error.UiError
import bd.kmp.network.AuthTokens
import bd.kmp.network.NetworkConfig
import bd.kmp.network.ResultNet
import bd.kmp.network.TokenStore
import bd.kmp.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class AuthRepositoryImplTest {

    private val config = NetworkConfig(baseUrl = "https://test.local/uat/", isDebug = false, retryDelayMillis = 1)
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val store = MemoryStore()
    private val requests = mutableListOf<HttpRequestData>()
    private var tokensChanged = 0

    private val tokens = """{"data":{"accessToken":"a1","refreshToken":"r1","tokenType":"Bearer","expiresIn":900,""" +
        """"user":{"id":"u1","email":"sam@example.com","name":"Sam","createdAt":"2026-01-01T00:00:00Z"}},"error":null}"""

    private fun repository(handler: suspend MockRequestHandleScope.(HttpRequestData) -> HttpResponseData) =
        AuthRepositoryImpl(
            api = AuthApiImpl(createHttpClient(config, engine = MockEngine { requests += it; handler(it) })),
            store = store,
            onTokensChanged = { tokensChanged++ },
            client = AuthClientInfo(platform = "android", appBuild = 15, locale = { "bn" }),
        )

    private fun MockRequestHandleScope.error(status: HttpStatusCode, code: String, fields: String = "") =
        respond("""{"data":null,"error":{"code":"$code","message":"x"$fields}}""", status, json)

    private val HttpRequestData.text get() = (body as TextContent).text

    @Test
    fun signInPostsTheCredentialsAndKeepsTheTokens() = runTest {
        val result = repository { respond(tokens, headers = json) }.signIn("sam@example.com", "password1")

        assertEquals(ResultNet.Success(AuthUser("u1", "sam@example.com", "Sam")), result)
        assertEquals("/uat/api/v1/auth/sign-in", requests.single().url.encodedPath)
        assertEquals("""{"email":"sam@example.com","password":"password1"}""", requests.single().text)
        assertEquals(AuthTokens("a1", "r1"), store.tokens)
        assertEquals(1, tokensChanged)
    }

    @Test
    fun registerLeavesOutAnEmptyName() = runTest {
        repository { respond(tokens, HttpStatusCode.Created, json) }.register("sam@example.com", "password1", null)

        assertEquals("/uat/api/v1/auth/register", requests.single().url.encodedPath)
        assertEquals("""{"email":"sam@example.com","password":"password1"}""", requests.single().text)
    }

    @Test
    fun serverErrorsBecomeAuthErrors() = runTest {
        val cases = listOf(
            Triple(HttpStatusCode.Unauthorized, "invalid_credentials", AuthError.InvalidCredentials),
            Triple(HttpStatusCode.Forbidden, "account_suspended", AuthError.AccountSuspended),
            Triple(HttpStatusCode.Forbidden, "sign_up_closed", AuthError.SignUpClosed),
            Triple(HttpStatusCode.TooManyRequests, "too_many_requests", AuthError.TooManyRequests),
        )
        cases.forEach { (status, code, expected) ->
            val result = repository { error(status, code) }.signIn("sam@example.com", "password1")
            assertEquals(ResultNet.Error(expected), result)
        }
        val taken = repository {
            error(HttpStatusCode.UnprocessableEntity, "validation_error", ""","fields":{"email":["taken"]}""")
        }.register("sam@example.com", "password1", null)
        assertEquals(ResultNet.Error(AuthError.InvalidField(AuthField.Email)), taken)
        assertNull(store.tokens)
    }

    @Test
    fun noConnectionIsANetworkError() = runTest {
        val result = repository { throw IOException("offline") }.sendCode("sam@example.com")

        assertEquals(ResultNet.Error(AuthError.Network(UiError.Offline)), result)
    }

    @Test
    fun codeFlowAndProviderTokensUseTheirPaths() = runTest {
        val repository = repository { request ->
            if (request.url.encodedPath.endsWith("/code")) {
                respond("""{"data":{"sent":true,"expiresInMinutes":10},"error":null}""", headers = json)
            } else {
                respond(tokens, headers = json)
            }
        }

        repository.sendCode("sam@example.com")
        repository.verifyCode("sam@example.com", "123456")
        repository.signInWith(SocialProvider.Apple, SocialCredential("jwt", nonce = "n1", name = "Sam"))

        assertEquals(
            listOf("/uat/api/v1/auth/code", "/uat/api/v1/auth/verify-code", "/uat/api/v1/auth/apple"),
            requests.map { it.url.encodedPath },
        )
        assertEquals("""{"email":"sam@example.com","code":"123456"}""", requests[1].text)
        assertEquals("""{"idToken":"jwt","nonce":"n1","name":"Sam"}""", requests[2].text)
    }

    @Test
    fun aDisabledProviderIsReported() = runTest {
        val result = repository { error(HttpStatusCode.NotFound, "provider_disabled") }
            .signInWith(SocialProvider.Google, SocialCredential("jwt"))

        assertEquals(ResultNet.Error(AuthError.ProviderDisabled), result)
    }

    @Test
    fun signUpConsentSendsTheVersionsInEffect() = runTest {
        val repository = repository { request ->
            when (request.url.encodedPath) {
                "/uat/api/v1/legal/terms" -> respond("""{"data":{"id":"t2","version":2},"error":null}""", headers = json)
                "/uat/api/v1/legal/privacy" -> error(HttpStatusCode.NotFound, "legal_not_published")
                else -> respond("""{"data":{"accepted":1},"error":null}""", HttpStatusCode.Created, json)
            }
        }

        assertEquals(ResultNet.Success(Unit), repository.acceptLegalForSignUp())

        val accept = requests.last()
        assertEquals("/uat/api/v1/legal/acceptances", accept.url.encodedPath)
        assertEquals(
            """{"versionIds":["t2"],"source":"signup","locale":"bn","platform":"android","appBuild":15}""",
            accept.text,
        )
    }

    @Test
    fun noPublishedDocumentsMeansNothingToAccept() = runTest {
        val result = repository { error(HttpStatusCode.NotFound, "legal_not_published") }.acceptLegalForSignUp()

        assertEquals(ResultNet.Success(Unit), result)
        assertEquals(2, requests.size)
    }

    @Test
    fun currentUserIsNullWhenSignedOutOrRejected() = runTest {
        assertEquals(ResultNet.Success(null), repository { respond(tokens, headers = json) }.currentUser())
        assertEquals(emptyList(), requests.map { it.url.encodedPath })

        store.tokens = AuthTokens("a1", "r1")
        val me = """{"data":{"id":"u1","email":"sam@example.com","name":null},"error":null}"""
        assertEquals(
            ResultNet.Success(AuthUser("u1", "sam@example.com", null)),
            repository { respond(me, headers = json) }.currentUser(),
        )

        assertEquals(
            ResultNet.Success(null),
            repository { error(HttpStatusCode.Unauthorized, "invalid_access_token") }.currentUser(),
        )
    }

    @Test
    fun signOutForgetsTheTokensEvenOffline() = runTest {
        store.tokens = AuthTokens("a1", "r1")

        repository { throw IOException("offline") }.signOut()

        assertEquals("/uat/api/v1/auth/sign-out", requests.single().url.encodedPath)
        assertNull(store.tokens)
        assertEquals(1, tokensChanged)
    }

    private class MemoryStore : TokenStore {
        var tokens: AuthTokens? = null
        override suspend fun load() = tokens
        override suspend fun save(tokens: AuthTokens) {
            this.tokens = tokens
        }
        override suspend fun clear() {
            tokens = null
        }
    }
}
