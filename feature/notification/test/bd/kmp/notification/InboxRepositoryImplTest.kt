package bd.kmp.notification

import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import bd.kmp.notification.data.api.InboxApiImpl
import bd.kmp.notification.data.repository.InboxRepositoryImpl
import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.model.PushAction
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Instant

class InboxRepositoryImplTest {

    private val requests = mutableListOf<Pair<HttpRequestData, String>>()

    private fun repository(answer: MockRequestHandleScope.(HttpRequestData) -> HttpResponseData) =
        InboxRepositoryImpl(
            InboxApiImpl(
                client = createHttpClient(
                    NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
                    engine = MockEngine { request ->
                        requests += request to request.body.toByteArray().decodeToString()
                        answer(request)
                    },
                ),
                installationId = { "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b" },
                language = { "bn" },
            ),
        )

    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private fun MockRequestHandleScope.ok(data: String) = respond("""{"data":$data,"error":null}""", headers = json)

    private val list = """
        {"items":[
          {"id":"p2","type":"deeplink","title":"Eid offer","body":"Half price today.","imageUrl":null,
           "target":"notice_details","params":{"id":"42"},"url":null,"sentAt":"2026-12-16T08:40:00Z","readAt":null},
          {"id":"p1","type":"web_url","title":"Blog","body":"New post","imageUrl":"https://cdn.test/a.png",
           "target":null,"params":{},"url":"https://abc.com/blog","sentAt":"2026-12-15T08:40:00Z","readAt":"2026-12-15T09:00:00Z"}],
         "unread":1}
    """.trimIndent()

    @Test
    fun theListAsksForThisInstallInTheAppLanguage() = runTest {
        repository { ok(list) }.inbox()

        val (request, _) = requests.single()
        assertEquals(HttpMethod.Get, request.method)
        assertEquals("/uat/api/v1/push/inbox", request.url.encodedPath)
        assertEquals("bn", request.url.parameters["locale"])
        assertEquals("0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", request.headers["X-Installation-Id"])
    }

    @Test
    fun itemsAreMappedAndTheUnreadCountFollows() = runTest {
        val repo = repository { ok(list) }

        val items = assertIs<ResultNet.Success<List<InboxItem>>>(repo.inbox()).data

        assertEquals(
            InboxItem(
                id = "p2",
                title = "Eid offer",
                body = "Half price today.",
                imageUrl = null,
                action = PushAction.OpenPage(AppPage.NoticeDetails, "42"),
                sentAt = Instant.parse("2026-12-16T08:40:00Z"),
                isRead = false,
            ),
            items[0],
        )
        assertEquals(PushAction.OpenWeb("https://abc.com/blog"), items[1].action)
        assertTrue(items[1].isRead)
        assertEquals("https://cdn.test/a.png", items[1].imageUrl)
        assertEquals(1, repo.unread.value)
    }

    @Test
    fun itemsWithoutAnIdAreSkippedAndBadTimesAreNull() = runTest {
        val odd = """{"items":[{"type":"default","title":"x"},{"id":"p3","type":"default","sentAt":"yesterday"}],"unread":0}"""
        val items = assertIs<ResultNet.Success<List<InboxItem>>>(repository { ok(odd) }.inbox()).data
        assertEquals(listOf("p3"), items.map { it.id })
        assertNull(items.single().sentAt)
        assertEquals(PushAction.OpenList, items.single().action)
    }

    @Test
    fun markingReadSendsTheIdsAndKeepsTheNewCount() = runTest {
        val repo = repository { ok("""{"unread":4}""") }

        repo.markRead(listOf("p2"))

        val (request, body) = requests.single()
        assertEquals(HttpMethod.Post, request.method)
        assertEquals("/uat/api/v1/push/inbox/read", request.url.encodedPath)
        assertEquals("""{"pushIds":["p2"]}""", body)
        assertEquals(4, repo.unread.value)
    }

    @Test
    fun markingAllReadAndCountingUseTheirOwnCalls() = runTest {
        val repo = repository { request ->
            if (request.url.encodedPath.endsWith("read-all")) ok("""{"unread":0}""") else ok("""{"unread":7}""")
        }

        repo.refreshUnread()
        assertEquals(7, repo.unread.value)
        repo.markAllRead()
        assertEquals(0, repo.unread.value)
        assertEquals(
            listOf("/uat/api/v1/push/inbox/unread", "/uat/api/v1/push/inbox/read-all"),
            requests.map { it.first.url.encodedPath },
        )
    }

    @Test
    fun aFailureKeepsTheLastCount() = runTest {
        var fail = false
        val repo = repository { if (fail) respond("", HttpStatusCode.InternalServerError) else ok("""{"unread":3}""") }
        repo.refreshUnread()
        fail = true

        assertIs<ResultNet.Error<NetworkError>>(repo.refreshUnread())
        assertEquals(3, repo.unread.value)
        assertFalse(requests.isEmpty())
    }
}
