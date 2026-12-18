package bd.kmp.notice

import bd.kmp.core.preferences.InMemoryKeyValueStore
import bd.kmp.network.NetworkConfig
import bd.kmp.network.ResultNet
import bd.kmp.network.cache.InMemoryResponseCache
import bd.kmp.network.createHttpClient
import bd.kmp.notice.data.api.BannerApiImpl
import bd.kmp.notice.data.api.NoticeApiImpl
import bd.kmp.notice.data.repository.BannerRepositoryImpl
import bd.kmp.notice.data.repository.DismissedNoticesStore
import bd.kmp.notice.data.repository.NoticeRepositoryImpl
import bd.kmp.notice.domain.model.BannerPlacement
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.time.ExperimentalTime
import kotlin.time.Instant
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull

@OptIn(ExperimentalTime::class)
class NoticeRepositoriesTest {

    private val requests = mutableListOf<HttpRequestData>()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val cache = InMemoryResponseCache()

    private fun client(answer: MockRequestHandleScope.(HttpRequestData) -> HttpResponseData): HttpClient =
        createHttpClient(
            NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
            engine = MockEngine { request ->
                requests += request
                answer(request)
            },
        )

    private val noticesJson = """
        {"data":{"items":[
          {"id":"n1","severity":"warning","dismissible":true,"title":"Holiday hours","bodyMd":"Closed on **Friday**.",
           "bodyHtml":"<p>…</p>","imageUrl":null,"startsAt":"2026-12-18T00:00:00Z","endsAt":null,"locale":"bn","fallback":false}
        ]},"error":null}
    """.trimIndent()

    @Test
    fun noticesAskForThisPlatformAndLanguage() = runTest {
        val repository = NoticeRepositoryImpl(
            NoticeApiImpl(client { respond(noticesJson, headers = json) }, platform = "android", language = { "bn" }),
            cache,
        )

        val result = repository.notices()

        val notices = assertIs<ResultNet.Success<List<bd.kmp.notice.domain.model.Notice>>>(result).data
        assertEquals("Holiday hours", notices.single().title)
        val request = requests.single()
        assertEquals("/uat/api/v1/notices", request.url.encodedPath)
        assertEquals("android", request.url.parameters["platform"])
        assertEquals("bn", request.url.parameters["locale"])
        assertEquals("Holiday hours", repository.cached("n1")?.title)
        assertNull(repository.cached("n2"))
    }

    @Test
    fun aFailedLoadKeepsTheLastNotices() = runTest {
        var fail = false
        val repository = NoticeRepositoryImpl(
            NoticeApiImpl(
                client { if (fail) respond("", HttpStatusCode.InternalServerError) else respond(noticesJson, headers = json) },
                platform = "web",
                language = { "en" },
            ),
            cache,
        )
        repository.notices()
        fail = true

        assertIs<ResultNet.Error<*>>(repository.notices())
        assertEquals("Holiday hours", repository.cached("n1")?.title)
    }

    @Test
    fun bannersAskForOnePlacementAndCountClicks() = runTest {
        val repository = BannerRepositoryImpl(
            BannerApiImpl(
                client { request ->
                    if (request.method == HttpMethod.Post) {
                        respond("", HttpStatusCode.NoContent)
                    } else {
                        respond(
                            """{"data":{"items":[{"id":"b1","placement":"home_top","priority":80,"title":"Pro",
                               "imageUrl":"https://cdn.example.com/b.png","linkType":"screen","link":"settings",
                               "startsAt":"2026-12-18T00:00:00Z","endsAt":null,"locale":"en","fallback":false}]},"error":null}""",
                            headers = json,
                        )
                    }
                },
                platform = "ios",
                language = { "en" },
            ),
            cache,
        )

        val banners = assertIs<ResultNet.Success<List<bd.kmp.notice.domain.model.Banner>>>(
            repository.banners(BannerPlacement.HomeTop),
        ).data
        repository.click("b1")

        assertEquals("b1", banners.single().id)
        assertEquals("home_top", requests[0].url.parameters["placement"])
        assertEquals("ios", requests[0].url.parameters["platform"])
        assertEquals("/uat/api/v1/banners", requests[0].url.encodedPath)
        assertEquals(HttpMethod.Post, requests[1].method)
        assertEquals("/uat/api/v1/banners/b1/clicks", requests[1].url.encodedPath)
    }

    @Test
    fun aFailedClickIsIgnored() = runTest {
        val repository = BannerRepositoryImpl(
            BannerApiImpl(client { respond("", HttpStatusCode.NotFound) }, platform = "android", language = { "en" }),
            cache,
        )
        repository.click("gone")
        assertEquals(1, requests.size)
    }

    private fun noticesWith(endsAt: String?) = """
        {"data":{"items":[
          {"id":"n1","severity":"info","dismissible":true,"title":"Sale","bodyMd":"Now.",
           "startsAt":null,"endsAt":${endsAt?.let { "\"$it\"" } ?: "null"}}
        ]},"error":null}
    """.trimIndent()

    @Test
    fun savedNoticesAreFiledPerPlatformAndLanguageAndEndedOnesAreLeftOut() = runTest {
        var now = Instant.parse("2026-12-19T10:00:00Z")
        var language = "en"
        val repository = NoticeRepositoryImpl(
            NoticeApiImpl(
                client { respond(noticesWith("2026-12-19T12:00:00Z"), headers = json) },
                platform = "android",
                language = { language },
            ),
            cache,
            now = { now },
        )
        assertNull(repository.saved())

        repository.notices()

        assertEquals(listOf("n1"), repository.saved()?.map { it.id })
        language = "bn"
        assertNull(repository.saved())
        language = "en"
        now = Instant.parse("2026-12-19T13:00:00Z")
        assertEquals(emptyList(), repository.saved()?.map { it.id }, "it ended while the app was offline")
        assertNull(repository.cached("n1"))
    }

    @Test
    fun aNoticeOpenedOfflineComesFromTheSavedList() = runTest {
        NoticeRepositoryImpl(
            NoticeApiImpl(client { respond(noticesWith(null), headers = json) }, platform = "web", language = { "en" }),
            cache,
        ).notices()

        val afterRestart = NoticeRepositoryImpl(
            NoticeApiImpl(client { throw kotlinx.io.IOException("offline") }, platform = "web", language = { "en" }),
            cache,
        )

        assertEquals("Sale", afterRestart.cached("n1")?.title)
    }

    @Test
    fun savedBannersAreFiledPerPlacementAndExpireAfterADay() = runTest {
        var nowMillis = 0L
        val repository = BannerRepositoryImpl(
            BannerApiImpl(
                client {
                    respond(
                        """{"data":{"items":[{"id":"b1","placement":"home_top","priority":80,"title":"Pro",
                           "imageUrl":"https://cdn.example.com/b.png","linkType":"screen","link":"settings"}]},"error":null}""",
                        headers = json,
                    )
                },
                platform = "android",
                language = { "en" },
            ),
            cache,
            nowMillis = { nowMillis },
        )

        repository.banners(BannerPlacement.HomeTop)

        assertEquals(listOf("b1"), repository.saved(BannerPlacement.HomeTop)?.map { it.id })
        assertNull(repository.saved(BannerPlacement.entries.first { it != BannerPlacement.HomeTop }))
        nowMillis = BannerRepositoryImpl.MAX_SAVED_AGE_MILLIS + 1
        assertNull(repository.saved(BannerPlacement.HomeTop))
    }

    @Test
    fun dismissedNoticesAreRememberedAndCapped() {
        val store = InMemoryKeyValueStore()
        val dismissed = DismissedNoticesStore(store)
        dismissed.dismiss("n1")
        dismissed.dismiss("n1")
        assertEquals(setOf("n1"), DismissedNoticesStore(store).ids())

        repeat(DismissedNoticesStore.MAX_KEPT + 5) { dismissed.dismiss("x$it") }
        val kept = DismissedNoticesStore(store).ids()
        assertEquals(DismissedNoticesStore.MAX_KEPT, kept.size)
        assertEquals(true, "x${DismissedNoticesStore.MAX_KEPT + 4}" in kept)
    }
}
