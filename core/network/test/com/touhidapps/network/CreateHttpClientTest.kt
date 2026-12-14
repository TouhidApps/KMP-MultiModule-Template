package com.touhidapps.network

import app.cash.turbine.test
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

class CreateHttpClientTest {

    private val config = NetworkConfig(
        baseUrl = "https://test.local/uat/",
        isDebug = false,
        retryDelayMillis = 1,
    )

    private fun client(
        engine: MockEngine,
        tokens: TokenProvider = NoTokenProvider,
        signal: MaintenanceSignal = MaintenanceSignal(),
    ) = createHttpClient(config, tokens, signal, engine = engine)

    @Test
    fun relativePathKeepsTheUatPrefix() = runTest {
        var path = ""
        val engine = MockEngine { request ->
            path = request.url.encodedPath
            respond("ok")
        }
        client(engine).get("api/v1/profile")
        assertEquals("/uat/api/v1/profile", path)
    }

    @Test
    fun nonSuccessStatusThrowsHttpStatusExceptionWithItsCode() = runTest {
        val engine = MockEngine { respond("missing", HttpStatusCode.NotFound) }
        val error = assertFailsWith<HttpStatusException> { client(engine).get("api/v1/x") }
        assertEquals(404, error.code)
    }

    @Test
    fun getIsRetriedOnServerError() = runTest {
        var calls = 0
        val engine = MockEngine {
            calls++
            if (calls < 3) respond("down", HttpStatusCode.InternalServerError) else respond("ok")
        }
        assertEquals("ok", client(engine).get("api/v1/x").bodyAsText())
        assertEquals(3, calls)
    }

    @Test
    fun postIsNeverRetried() = runTest {
        var calls = 0
        val engine = MockEngine {
            calls++
            respond("down", HttpStatusCode.InternalServerError)
        }
        assertFailsWith<HttpStatusException> { client(engine).post("api/v1/x") }
        assertEquals(1, calls)
    }

    @Test
    fun clientErrorsAreNotRetried() = runTest {
        var calls = 0
        val engine = MockEngine {
            calls++
            respond("nope", HttpStatusCode.Unauthorized)
        }
        assertFailsWith<HttpStatusException> { client(engine).get("api/v1/x") }
        assertEquals(1, calls)
    }

    @Test
    fun maintenanceResponseRaisesTheSignalAndIsFlagged() = runTest {
        val signal = MaintenanceSignal()
        val engine = MockEngine {
            respond("", HttpStatusCode.ServiceUnavailable, headersOf(MaintenanceSignal.HEADER, "1"))
        }
        signal.events.test {
            val error = assertFailsWith<HttpStatusException> { client(engine, signal = signal).get("api/v1/x") }
            assertTrue(error.isMaintenance)
            awaitItem()
        }
    }

    @Test
    fun plain503DoesNotRaiseTheSignal() = runTest {
        val signal = MaintenanceSignal()
        val engine = MockEngine { respond("", HttpStatusCode.ServiceUnavailable) }
        signal.events.test {
            assertFailsWith<HttpStatusException> { client(engine, signal = signal).get("api/v1/x") }
            expectNoEvents()
        }
    }

    @Test
    fun noAuthorizationHeaderWithoutAToken() = runTest {
        var auth: String? = "unset"
        val engine = MockEngine { request ->
            auth = request.headers[HttpHeaders.Authorization]
            respond("ok")
        }
        client(engine).get("api/v1/x")
        assertNull(auth)
    }

    @Test
    fun bearerTokenIsSentWhenAvailable() = runTest {
        var auth: String? = null
        val engine = MockEngine { request ->
            auth = request.headers[HttpHeaders.Authorization]
            respond("ok")
        }
        val tokens = object : TokenProvider {
            override suspend fun current() = AuthTokens(access = "abc", refresh = "def")
            override suspend fun refresh(): AuthTokens? = null
        }
        client(engine, tokens = tokens).get("api/v1/x")
        assertEquals("Bearer abc", auth)
    }

    @Test
    fun platformHeaderIsSent() = runTest {
        var platform: String? = null
        val engine = MockEngine { request ->
            platform = request.headers[PLATFORM_HEADER]
            respond("ok")
        }
        client(engine).get("api/v1/x")
        assertTrue(!platform.isNullOrBlank())
    }
}
