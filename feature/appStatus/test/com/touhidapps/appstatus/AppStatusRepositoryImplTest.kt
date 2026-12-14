package com.touhidapps.appstatus

import com.touhidapps.appstatus.data.repository.AppStatusRepositoryImpl
import com.touhidapps.appstatus.data.source.AppStatusSource
import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.UpdateType
import com.touhidapps.common.platform.AppPlatform
import com.touhidapps.network.NetworkConfig
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet
import com.touhidapps.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandler
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.time.Duration.Companion.hours

class AppStatusRepositoryImplTest {

    private val clock = FakeClock()
    private val store = FakeLocalStore()

    private fun repository(handler: MockRequestHandler): AppStatusRepositoryImpl {
        val client = createHttpClient(
            NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
            engine = MockEngine(handler),
        )
        return AppStatusRepositoryImpl(
            api = AppStatusSource(client),
            store = store,
            env = testEnvironment(),
            platform = AppPlatform.ANDROID,
            locale = { "bn" },
            clock = clock,
        )
    }

    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val softBody = """{"data":{"update":{"type":"soft","latestVersion":"1.2.0","latestBuild":15,"storeUrl":"https://store.test/app"},"maintenance":null},"error":null}"""

    @Test
    fun callsTheStatusEndpointWithAppDetails() = runTest {
        var path = ""
        var query = mapOf<String, String?>()
        repository { request ->
            path = request.url.encodedPath
            query = listOf("platform", "build", "version", "locale").associateWith { request.url.parameters[it] }
            respond(softBody, headers = json)
        }.check()
        assertEquals("/uat/api/v1/app/status", path)
        assertEquals(mapOf("platform" to "android", "build" to "12", "version" to "1.1.1", "locale" to "bn"), query)
    }

    @Test
    fun successIsCached() = runTest {
        val result = repository { respond(softBody, headers = json) }.check()
        assertEquals(UpdateType.SOFT, assertIs<ResultNet.Success<AppStatus>>(result).data.update.type)
        assertEquals(UpdateType.SOFT, store.status?.update?.type)
    }

    @Test
    fun offlineUsesACachedForceUpdateOfAnyAge() = runTest {
        store.status = status(update(UpdateType.FORCE), checkedAt = T0)
        clock.advance(500.hours)
        val result = repository { respond("", HttpStatusCode.InternalServerError) }.check()
        assertEquals(UpdateType.FORCE, assertIs<ResultNet.Success<AppStatus>>(result).data.update.type)
    }

    @Test
    fun offlineIgnoresAStaleSoftUpdate() = runTest {
        store.status = status(update(UpdateType.SOFT), checkedAt = T0)
        clock.advance(25.hours)
        val result = repository { respond("", HttpStatusCode.InternalServerError) }.check()
        assertIs<ResultNet.Error<NetworkError>>(result)
    }

    @Test
    fun envelopeErrorIsAnError() = runTest {
        val result = repository {
            respond("""{"data":null,"error":{"code":"bad_platform"}}""", headers = json)
        }.check()
        assertIs<ResultNet.Error<NetworkError>>(result)
    }
}
