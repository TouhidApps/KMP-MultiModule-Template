package bd.kmp.network.telemetry

import bd.kmp.common.config.ConfigValue
import bd.kmp.common.config.InstallationId
import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.RemoteConfigValues
import bd.kmp.network.NetworkConfig
import bd.kmp.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class TelemetryTest {

    private val requests = mutableListOf<Pair<HttpRequestData, JsonObject>>()
    private var status = HttpStatusCode.Accepted
    private var enabled = true
    private var unreachable = false

    private val client = createHttpClient(
        NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
        engine = MockEngine { request ->
            if (unreachable) throw kotlinx.io.IOException("offline")
            val body = Json.parseToJsonElement(request.body.toByteArray().decodeToString()).jsonObject
            requests += request to body
            respond(
                """{"data":{"accepted":1,"enabled":$enabled},"error":null}""",
                status,
                headersOf(HttpHeaders.ContentType, "application/json"),
            )
        },
    )

    private val api = TelemetryApi(client, InstallationId { "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b" })
    private val app = AppInfo(platform = "android", appVersion = "1.2.0", build = 12, osVersion = "16", model = "Pixel 9")
    private val config = MutableStateFlow<RemoteConfigValues?>(null)
    private val remoteConfig = object : RemoteConfig {
        override val values = config
    }
    private val crashes = object : PendingCrashStore {
        var saved: String? = null
        override fun save(report: String) {
            saved = report
        }
        override fun take(): String? = saved.also { saved = null }
    }

    private fun errors(screen: String? = "profile") =
        AppErrorReporter(api, app, remoteConfig, crashes, currentScreen = { screen }, now = { "2026-12-19T10:00:00Z" })

    private fun events() = AppEventSink(api, app, remoteConfig)

    private fun switch(key: String, on: Boolean) {
        config.value = RemoteConfigValues(settings = mapOf(key to ConfigValue.Flag(on)))
    }

    @Test
    fun errorsGoOutWithTheAppAndPhoneDetails() = runTest {
        val reporter = errors()
        reporter.report("profile.data", "save failed", IllegalStateException("bad json"))

        reporter.flush()

        val (request, body) = requests.single()
        assertEquals("/uat/api/v1/app-errors", request.url.encodedPath)
        assertEquals("0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", request.headers["X-Installation-Id"])
        val error = body["errors"]!!.jsonArray.single().jsonObject
        assertEquals("android", error["platform"]!!.jsonPrimitive.content)
        assertEquals("1.2.0", error["appVersion"]!!.jsonPrimitive.content)
        assertEquals(12, error["build"]!!.jsonPrimitive.int)
        assertEquals("16", error["osVersion"]!!.jsonPrimitive.content)
        assertEquals("Pixel 9", error["model"]!!.jsonPrimitive.content)
        assertEquals("2026-12-19T10:00:00Z", error["occurredAt"]!!.jsonPrimitive.content)
        assertFalse(error["fatal"]!!.jsonPrimitive.boolean)
        assertEquals("profile.data", error["tag"]!!.jsonPrimitive.content)
        assertEquals("save failed", error["message"]!!.jsonPrimitive.content)
        assertEquals("IllegalStateException", error["exceptionClass"]!!.jsonPrimitive.content)
        assertTrue(error["stackTrace"]!!.jsonPrimitive.content.contains("bad json"))
        assertEquals("profile", error["screen"]!!.jsonPrimitive.content)
    }

    @Test
    fun aStackTraceIsMaskedAndCut() = runTest {
        val reporter = errors()
        reporter.report("x", "m", RuntimeException("for sam@example.com " + "z".repeat(20_000)))
        reporter.flush()
        val trace = requests.single().second["errors"]!!.jsonArray.single().jsonObject["stackTrace"]!!.jsonPrimitive.content
        assertFalse("sam@example.com" in trace)
        assertTrue(trace.length <= AppErrorReporter.MAX_STACK_TRACE_CHARS)
    }

    @Test
    fun aCrashSavedLastTimeIsSentAsFatalOnTheNextStart() = runTest {
        errors().saveCrash(IllegalArgumentException("boom"))
        assertTrue(crashes.saved != null)

        val nextStart = errors(screen = null)
        nextStart.flush()

        val error = requests.single().second["errors"]!!.jsonArray.single().jsonObject
        assertTrue(error["fatal"]!!.jsonPrimitive.boolean)
        assertEquals("crash", error["tag"]!!.jsonPrimitive.content)
        assertEquals("IllegalArgumentException", error["exceptionClass"]!!.jsonPrimitive.content)
        assertNull(crashes.saved)
    }

    @Test
    fun errorReportingObeysItsSwitch() = runTest {
        switch("app_errors.reporting", on = false)
        val reporter = errors()
        reporter.report("x", "m", null)
        reporter.flush()
        assertTrue(requests.isEmpty())
    }

    @Test
    fun theServerSayingOffStopsErrorsUntilTheNextStart() = runTest {
        enabled = false
        val reporter = errors()
        reporter.report("x", "first", null)
        reporter.flush()
        reporter.report("x", "second", null)
        reporter.flush()
        assertEquals(1, requests.size)
    }

    @Test
    fun tooManyDropsTheBatchAndOfflineKeepsIt() = runTest {
        val reporter = errors()
        unreachable = true
        reporter.report("x", "kept", null)
        reporter.flush()
        unreachable = false
        reporter.flush()
        assertEquals(1, requests.size, "sent once the server is reachable")

        status = HttpStatusCode.TooManyRequests
        reporter.report("x", "dropped", null)
        reporter.flush()
        status = HttpStatusCode.Accepted
        reporter.flush()
        assertEquals(2, requests.size, "a 429 batch is not sent again")
    }

    @Test
    fun eventsKeepOnlyWhatTheServerCounts() = runTest {
        val sink = events()
        sink.logEvent("screen_view", mapOf("screen_name" to "profile"))
        sink.logEvent("ui_click", mapOf("screen" to "profile", "element_id" to "save_button"))
        sink.logEvent("profile_saved", mapOf("fields_changed" to "2"))

        sink.flush()

        val (request, body) = requests.single()
        assertEquals("/uat/api/v1/app-events", request.url.encodedPath)
        assertEquals("0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", request.headers["X-Installation-Id"])
        assertEquals("android", body["platform"]!!.jsonPrimitive.content)
        assertEquals("1.2.0", body["appVersion"]!!.jsonPrimitive.content)
        assertEquals(
            """[{"name":"screen_view","screen":"profile"},{"name":"ui_click","screen":"profile","element":"save_button"},{"name":"profile_saved"}]""",
            body["events"].toString(),
        )
    }

    @Test
    fun eventsObeyTheirSwitch() = runTest {
        switch("app_analytics.collecting", on = false)
        val sink = events()
        sink.logEvent("profile_saved", emptyMap())
        sink.flush()
        assertTrue(requests.isEmpty())
    }
}
