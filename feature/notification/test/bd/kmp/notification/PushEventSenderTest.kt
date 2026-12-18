package bd.kmp.notification

import bd.kmp.common.push.PushEvent
import bd.kmp.network.NetworkConfig
import bd.kmp.network.createHttpClient
import bd.kmp.notification.data.api.PushEventsApi
import bd.kmp.notification.data.api.PushEventsApiImpl
import bd.kmp.notification.data.dto.PushEventDto
import bd.kmp.notification.data.repository.PushEventSender
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.headersOf
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.Clock
import kotlin.time.Instant

class PushEventSenderTest {

    private val now = Instant.parse("2026-12-19T10:00:00Z")
    private val clock = object : Clock {
        override fun now() = now
    }

    private class FakeApi : PushEventsApi {
        val batches = mutableListOf<List<PushEventDto>>()
        var failures = 0
        override suspend fun send(installationId: String, events: List<PushEventDto>) {
            if (failures > 0) {
                failures--
                throw IOException("offline")
            }
            batches += events
        }
    }

    private val api = FakeApi()

    private fun TestScope.sender() = PushEventSender(
        api = api,
        installationId = { "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b" },
        scope = backgroundScope,
        clock = clock,
    )

    @Test
    fun eventsReportedTogetherGoInOneCall() = runTest {
        val sender = sender()
        sender.report("p1", PushEvent.Received)
        sender.report("p1", PushEvent.Opened)
        sender.report("p2", PushEvent.ListOpened)
        runCurrent()

        assertEquals(
            listOf(
                PushEventDto("p1", "received", "2026-12-19T10:00:00Z"),
                PushEventDto("p1", "opened", "2026-12-19T10:00:00Z"),
                PushEventDto("p2", "list_opened", "2026-12-19T10:00:00Z"),
            ),
            api.batches.single(),
        )
    }

    @Test
    fun aFailedCallIsSentAgainWithTheNextEvent() = runTest {
        api.failures = 1
        val sender = sender()
        sender.report("p1", PushEvent.Opened)
        runCurrent()
        assertEquals(0, api.batches.size)

        sender.report("p2", PushEvent.Opened)
        runCurrent()
        assertEquals(listOf("p1", "p2"), api.batches.single().map { it.pushId })
    }

    @Test
    fun atMostFiftyGoInOneCall() = runTest {
        val sender = sender()
        repeat(120) { sender.report("p$it", PushEvent.Received) }
        runCurrent()
        assertEquals(listOf(50, 50, 20), api.batches.map { it.size })
    }

    @Test
    fun theCallPostsTheInstallAndItsEvents() = runTest {
        var path = ""
        var body = ""
        val client = createHttpClient(
            NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
            engine = MockEngine { request ->
                path = request.url.encodedPath
                body = request.body.toByteArray().decodeToString()
                respond("""{"data":{"counted":1},"error":null}""", headers = headersOf(HttpHeaders.ContentType, "application/json"))
            },
        )
        PushEventsApiImpl(client).send("i-1", listOf(PushEventDto("p1", "opened", "2026-12-19T10:00:00Z")))

        assertEquals("/uat/api/v1/push/events", path)
        assertEquals(
            """{"installationId":"i-1","events":[{"pushId":"p1","event":"opened","occurredAt":"2026-12-19T10:00:00Z"}]}""",
            body,
        )
    }
}
