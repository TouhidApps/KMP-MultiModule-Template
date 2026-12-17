package bd.kmp.network

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull

class ApiTokenRefresherTest {

    private val config = NetworkConfig(baseUrl = "https://test.local/uat/", isDebug = false, retryDelayMillis = 1)
    private val json = headersOf(HttpHeaders.ContentType, "application/json")

    private fun refresher(engine: MockEngine) = ApiTokenRefresher(createHttpClient(config, engine = engine))

    @Test
    fun sendsTheRefreshTokenAndReadsTheNewPair() = runTest {
        var sent: HttpRequestData? = null
        val engine = MockEngine { request ->
            sent = request
            respond(
                """{"data":{"accessToken":"a2","refreshToken":"r2","tokenType":"Bearer","expiresIn":900},"error":null}""",
                headers = json,
            )
        }

        val result = refresher(engine).refresh("r1")

        assertEquals(RefreshResult.Refreshed(AuthTokens(access = "a2", refresh = "r2")), result)
        val request = sent!!
        assertEquals(HttpMethod.Post, request.method)
        assertEquals("/uat/api/v1/auth/refresh", request.url.encodedPath)
        assertEquals("""{"refreshToken":"r1"}""", (request.body as TextContent).text)
        assertNull(request.headers[HttpHeaders.Authorization])
    }

    @Test
    fun aSpentOrRevokedTokenIsRejected() = runTest {
        val engine = MockEngine {
            respond(
                """{"data":null,"error":{"code":"invalid_refresh_token","message":"…"}}""",
                HttpStatusCode.Unauthorized,
                json,
            )
        }
        assertEquals(RefreshResult.Rejected, refresher(engine).refresh("r1"))
    }

    @Test
    fun serverAndConnectionProblemsAreNotARejection() = runTest {
        val down = MockEngine { respond("down", HttpStatusCode.ServiceUnavailable) }
        val offline = MockEngine { throw IOException("offline") }
        val garbled = MockEngine { respond("not json", headers = json) }

        assertIs<RefreshResult.Failed>(refresher(down).refresh("r1"))
        assertIs<RefreshResult.Failed>(refresher(offline).refresh("r1"))
        assertIs<RefreshResult.Failed>(refresher(garbled).refresh("r1"))
    }
}
