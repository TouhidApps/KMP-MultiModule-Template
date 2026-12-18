package bd.kmp.network.cache

import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.client.request.parameter
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull

class CachedReadTest {

    private val cache = InMemoryResponseCache()
    private var now = 1_000L
    private val sent = mutableListOf<HttpRequestData>()

    private fun client(answer: MockRequestHandleScope.(HttpRequestData) -> HttpResponseData): HttpClient =
        createHttpClient(
            NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
            engine = MockEngine { request ->
                sent += request
                answer(request)
            },
        )

    private fun read(maxAgeMillis: Long? = null, key: String = "names:en") = CachedRead(
        cache = cache,
        key = { key },
        decode = { body -> body.split(",") },
        maxAgeMillis = maxAgeMillis,
        now = { now },
    )

    private fun fresh(body: String, etag: String? = "\"t1\"") = { scope: MockRequestHandleScope ->
        scope.respond(body, HttpStatusCode.OK, if (etag == null) headersOf() else headersOf(HttpHeaders.ETag, etag))
    }

    private suspend fun CachedRead<List<String>>.refreshWith(client: HttpClient) =
        refresh { etag -> client.fetch("api/v1/names", etag) { parameter("locale", "en") } }

    @Test
    fun aFreshAnswerIsSavedWithItsTag() = runTest {
        val client = client { fresh("a,b")(this) }

        val result = read().refreshWith(client)

        assertEquals(listOf("a", "b"), assertIs<ResultNet.Success<List<String>>>(result).data)
        assertEquals(CachedResponse("a,b", "\"t1\"", 1_000L), cache.read("names:en"))
        assertEquals("/uat/api/v1/names", sent.single().url.encodedPath)
        assertNull(sent.single().headers[HttpHeaders.IfNoneMatch])
    }

    @Test
    fun theSavedTagIsSentAnd304KeepsTheSavedAnswer() = runTest {
        cache.write("names:en", CachedResponse("a,b", "\"t1\"", 500L))
        val client = client { respond("", HttpStatusCode.NotModified) }

        val result = read().refreshWith(client)

        assertEquals(listOf("a", "b"), assertIs<ResultNet.Success<List<String>>>(result).data)
        assertEquals("\"t1\"", sent.single().headers[HttpHeaders.IfNoneMatch])
        assertEquals(1_000L, cache.read("names:en")?.savedAtMillis, "a 304 counts as checked now")
    }

    @Test
    fun aSavedAnswerThatNoLongerDecodesIsIgnored() = runTest {
        val read = CachedRead(cache, key = { "k" }, decode = { error("old format") }, now = { now })
        cache.write("k", CachedResponse("x", "\"t0\"", 1L))
        assertNull(read.saved())

        client { fresh("a")(this) }.let { client -> read.refresh { etag -> client.fetch("api/v1/names", etag) } }
        assertNull(sent.single().headers[HttpHeaders.IfNoneMatch], "never ask for a 304 on an answer we can't read")
    }

    @Test
    fun aFailureKeepsTheSavedAnswer() = runTest {
        cache.write("names:en", CachedResponse("a", "\"t1\"", 500L))
        val result = read().refreshWith(client { respond("", HttpStatusCode.InternalServerError) })

        assertIs<NetworkError.ServerError>(assertIs<ResultNet.Error<NetworkError>>(result).error)
        assertEquals(listOf("a"), read().saved()?.data)
    }

    @Test
    fun tooOldIsNotShown() {
        cache.write("names:en", CachedResponse("a", null, 0L))
        now = 10_000L
        assertNull(read(maxAgeMillis = 5_000L).saved())
        assertEquals(listOf("a"), read(maxAgeMillis = 20_000L).saved()?.data)
    }

    @Test
    fun eachKeyHasItsOwnAnswer() = runTest {
        read(key = "names:en").refreshWith(client { fresh("a")(this) })
        assertNull(read(key = "names:bn").saved())
    }

    @Test
    fun aVeryLargeAnswerIsUsedButNotSaved() = runTest {
        val big = "x".repeat(CachedRead.MAX_SAVED_CHARS + 1)
        val result = read().refreshWith(client { fresh(big)(this) })
        assertIs<ResultNet.Success<List<String>>>(result)
        assertNull(cache.read("names:en"))
    }

    @Test
    fun savedThenFreshShowsTheSavedAnswerFirst() = runTest {
        cache.write("names:en", CachedResponse("old", "\"t1\"", 500L))
        val client = client { fresh("new", "\"t2\"")(this) }
        val read = read()

        val results = savedThenFresh({ read.saved()?.data }) { read.refreshWith(client) }.toList()

        assertEquals(
            listOf<ResultNet<List<String>, NetworkError>>(ResultNet.Success(listOf("old")), ResultNet.Success(listOf("new"))),
            results,
        )
    }

    @Test
    fun savedThenFreshWithNothingSavedOnlyAsks() = runTest {
        val read = read()
        val results = savedThenFresh({ read.saved()?.data }) { read.refreshWith(client { fresh("a")(this) }) }.toList()
        assertEquals(1, results.size)
    }
}
