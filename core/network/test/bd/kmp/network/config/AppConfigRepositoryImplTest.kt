package bd.kmp.network.config

import bd.kmp.common.config.ConfigValue
import bd.kmp.common.config.FeatureSwitches
import bd.kmp.common.config.isOn
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandler
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AppConfigRepositoryImplTest {

    private class MemoryCache(var saved: CachedAppConfig? = null) : AppConfigCache {
        override fun load() = saved
        override fun save(config: CachedAppConfig) {
            saved = config
        }
    }

    private val cache = MemoryCache()

    private fun repository(installationId: String? = "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", handler: MockRequestHandler) =
        AppConfigRepositoryImpl(
            api = AppConfigSource(
                createHttpClient(
                    NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
                    engine = MockEngine(handler),
                ),
            ),
            cache = cache,
            client = AppConfigClient(platform = "android", build = 12, installationId = { installationId }),
        )

    private val body = """
        {"data":{
          "settings":{"settings.company_name":"Acme Ltd","settings.show_disclaimer":true,
                      "settings.max_items":20,"settings.about_text":{"en":"Find flowers","bn":"ফুল খুঁজুন"}},
          "features":{"users.sign_up":false},
          "status":{"update":{"type":"soft","storeUrl":"https://store.test/app"},"maintenance":null},
          "serverTime":"2026-12-15T09:30:00Z"},
         "error":null}
    """.trimIndent()

    private fun fresh(etag: String = "\"tag-1\"") =
        headersOf(HttpHeaders.ContentType to listOf("application/json"), HttpHeaders.ETag to listOf(etag))

    @Test
    fun callsTheConfigEndpointWithTheAppDetails() = runTest {
        var path = ""
        var query = mapOf<String, String?>()
        repository { request ->
            path = request.url.encodedPath
            query = listOf("platform", "build", "installation_id").associateWith { request.url.parameters[it] }
            respond(body, headers = fresh())
        }.refresh()

        assertEquals("/uat/api/v1/app/config", path)
        assertEquals(
            mapOf("platform" to "android", "build" to "12", "installation_id" to "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b"),
            query,
        )
    }

    @Test
    fun withoutAnInstallationIdTheParameterIsLeftOut() = runTest {
        var sent = true
        repository(installationId = null) { request ->
            sent = request.url.parameters.contains("installation_id")
            respond(body, headers = fresh())
        }.refresh()
        assertFalse(sent)
    }

    @Test
    fun aFreshConfigIsPublishedCachedAndReturned() = runTest {
        val repo = repository { respond(body, headers = fresh()) }

        val config = assertIs<ResultNet.Success<AppConfig>>(repo.refresh()).data

        assertFalse(config.values.isOn(FeatureSwitches.SignUp))
        assertEquals(ConfigValue.Text("Acme Ltd"), config.values.settings["settings.company_name"])
        assertEquals(ConfigValue.Flag(true), config.values.settings["settings.show_disclaimer"])
        assertEquals(ConfigValue.Number(20.0), config.values.settings["settings.max_items"])
        assertEquals(
            ConfigValue.Translated(mapOf("en" to "Find flowers", "bn" to "ফুল খুঁজুন")),
            config.values.settings["settings.about_text"],
        )
        assertEquals("soft", config.status?.jsonObject?.get("update")?.jsonObject?.get("type")?.jsonPrimitive?.content)
        assertEquals(config.values, repo.values.value)
        assertEquals("\"tag-1\"", cache.saved?.etag)
    }

    @Test
    fun theStoredTagIsSentAndNotModifiedReusesTheCachedConfig() = runTest {
        repository { respond(body, headers = fresh()) }.refresh()
        var sentTag: String? = null
        val repo = repository { request ->
            sentTag = request.headers[HttpHeaders.IfNoneMatch]
            respond("", HttpStatusCode.NotModified, headersOf(HttpHeaders.ETag, "\"tag-1\""))
        }

        val config = assertIs<ResultNet.Success<AppConfig>>(repo.refresh()).data

        assertEquals("\"tag-1\"", sentTag)
        assertFalse(config.values.isOn(FeatureSwitches.SignUp))
        assertEquals(config.values, repo.values.value)
    }

    @Test
    fun noTagIsSentWithoutACachedConfig() = runTest {
        var sentTag: String? = "unset"
        repository { request ->
            sentTag = request.headers[HttpHeaders.IfNoneMatch]
            respond(body, headers = fresh())
        }.refresh()
        assertNull(sentTag)
    }

    @Test
    fun startsWithTheCachedConfigBeforeAnyCall() = runTest {
        repository { respond(body, headers = fresh()) }.refresh()

        val restarted = repository { error("not called") }

        assertFalse(restarted.values.value.isOn(FeatureSwitches.SignUp))
    }

    @Test
    fun aFailedCallKeepsTheLastGoodConfigAndReturnsTheError() = runTest {
        repository { respond(body, headers = fresh()) }.refresh()
        val repo = repository { respond("", HttpStatusCode.InternalServerError) }

        assertIs<ResultNet.Error<NetworkError>>(repo.refresh())
        assertFalse(repo.values.value.isOn(FeatureSwitches.SignUp))
    }

    @Test
    fun withNothingCachedTheDefaultsStay() = runTest {
        val repo = repository { respond("", HttpStatusCode.InternalServerError) }
        assertIs<ResultNet.Error<NetworkError>>(repo.refresh())
        assertNull(repo.values.value)
        assertTrue(repo.values.value.isOn(FeatureSwitches.SignUp))
    }

    @Test
    fun aBrokenCacheIsIgnored() = runTest {
        cache.saved = CachedAppConfig(etag = "\"x\"", body = "{not json")
        var sentTag: String? = "unset"
        val repo = repository { request ->
            sentTag = request.headers[HttpHeaders.IfNoneMatch]
            respond(body, headers = fresh())
        }
        assertNull(repo.values.value)
        repo.refresh()
        assertNull(sentTag)
    }

    @Test
    fun unknownValueShapesAreSkipped() = runTest {
        val odd = """{"data":{"settings":{"a":null,"b":[1,2],"c":{"en":1}},"features":{}},"error":null}"""
        val config = assertIs<ResultNet.Success<AppConfig>>(
            repository { respond(odd, headers = fresh()) }.refresh(),
        ).data
        assertEquals(emptyMap(), config.values.settings)
        assertNull(config.status)
    }
}
