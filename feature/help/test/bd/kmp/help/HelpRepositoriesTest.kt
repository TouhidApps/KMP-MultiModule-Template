package bd.kmp.help

import bd.kmp.common.error.UiError
import bd.kmp.help.data.api.FaqApiImpl
import bd.kmp.help.data.api.FeedbackApiImpl
import bd.kmp.help.data.api.FeedbackDevice
import bd.kmp.help.data.repository.FaqRepositoryImpl
import bd.kmp.help.data.repository.FeedbackRepositoryImpl
import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.network.NetworkConfig
import bd.kmp.network.ResultNet
import bd.kmp.network.cache.InMemoryResponseCache
import bd.kmp.network.createHttpClient
import io.ktor.client.HttpClient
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
import kotlin.test.assertTrue

class HelpRepositoriesTest {

    private val requests = mutableListOf<Pair<HttpRequestData, String>>()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")

    private fun client(answer: MockRequestHandleScope.(HttpRequestData) -> HttpResponseData): HttpClient =
        createHttpClient(
            NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
            engine = MockEngine { request ->
                requests += request to request.body.toByteArray().decodeToString()
                answer(request)
            },
        )

    @Test
    fun faqsComeInTheAppLanguage() = runTest {
        val repository = FaqRepositoryImpl(
            FaqApiImpl(
                client {
                    respond(
                        """{"data":{"locale":"bn","url":"https://example.com/bn/faq","items":[
                           {"id":"f1","question":"Is it free?","answerMd":"Yes.","answerHtml":"<p>Yes.</p>","locale":"bn","fallback":false},
                           {"id":"f2","question":" ","answerMd":"Skipped."}]},"error":null}""",
                        headers = json,
                    )
                },
                language = { "bn" },
            ),
            InMemoryResponseCache(),
        )

        val faqs = assertIs<ResultNet.Success<List<Faq>>>(repository.faqs()).data

        assertEquals(listOf(Faq("f1", "Is it free?", "Yes.")), faqs)
        val request = requests.single().first
        assertEquals("/uat/api/v1/faqs", request.url.encodedPath)
        assertEquals("bn", request.url.parameters["locale"])
    }

    @Test
    fun faqsAreSavedPerLanguageAndCheckedWithTheirTag() = runTest {
        val cache = InMemoryResponseCache()
        var language = "en"
        val repository = FaqRepositoryImpl(
            FaqApiImpl(
                client { request ->
                    if (request.headers[HttpHeaders.IfNoneMatch] == "\"f-en\"") {
                        respond("", HttpStatusCode.NotModified)
                    } else {
                        respond(
                            """{"data":{"items":[{"id":"f1","question":"Free?","answerMd":"Yes."}]},"error":null}""",
                            headers = headersOf(HttpHeaders.ContentType to listOf("application/json"), HttpHeaders.ETag to listOf("\"f-en\"")),
                        )
                    }
                },
                language = { language },
            ),
            cache,
        )
        assertEquals(null, repository.saved())

        repository.faqs()
        assertEquals(listOf("f1"), repository.saved()?.map { it.id })
        assertEquals(listOf("f1"), assertIs<ResultNet.Success<List<Faq>>>(repository.faqs()).data.map { it.id })
        assertEquals("\"f-en\"", requests.last().first.headers[HttpHeaders.IfNoneMatch])

        language = "bn"
        assertEquals(null, repository.saved(), "another language has its own answers")
    }

    private fun feedbackRepository(status: HttpStatusCode, body: String) = FeedbackRepositoryImpl(
        FeedbackApiImpl(
            client { respond(body, status, json) },
            installationId = { "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b" },
            device = FeedbackDevice(platform = "android", appVersion = "0.0.1", build = 3, osVersion = "15", model = "Pixel 9"),
            language = { "en" },
        ),
    )

    private val feedback = Feedback(
        category = FeedbackCategory.Bug,
        message = "The list is empty.",
        email = "sam@example.com",
        screenshot = Screenshot("image.jpg", byteArrayOf(1, 2, 3)),
    )

    @Test
    fun feedbackIsOneMultipartCallWithTheDeviceAndInstall() = runTest {
        val repository = feedbackRepository(
            HttpStatusCode.Created,
            """{"data":{"id":"x1","createdAt":"2026-12-19T10:00:00Z"},"error":null}""",
        )

        assertIs<ResultNet.Success<Unit>>(repository.send(feedback))

        val (request, body) = requests.single()
        assertEquals(HttpMethod.Post, request.method)
        assertEquals("/uat/api/v1/feedback", request.url.encodedPath)
        assertEquals("0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", request.headers["X-Installation-Id"])
        assertTrue(request.body.contentType.toString().startsWith("multipart/form-data"))
        listOf(
            "category" to "bug", "message" to "The list is empty.", "email" to "sam@example.com",
            "platform" to "android", "appVersion" to "0.0.1", "build" to "3", "osVersion" to "15",
            "model" to "Pixel 9", "locale" to "en",
        ).forEach { (name, value) ->
            assertTrue("name=$name" in body && value in body, "part $name")
        }
        assertTrue("name=screenshot" in body && "filename=image.jpg" in body.replace("\"", ""))
    }

    @Test
    fun noEmailOrScreenshotPartWhenThereIsNone() = runTest {
        val repository = feedbackRepository(HttpStatusCode.Created, """{"data":{"id":"x1","createdAt":"t"},"error":null}""")
        repository.send(feedback.copy(email = null, screenshot = null))
        val body = requests.single().second
        assertFalse("name=email" in body)
        assertFalse("name=screenshot" in body)
    }

    @Test
    fun aRefusedFieldIsNamed() = runTest {
        val repository = feedbackRepository(
            HttpStatusCode.UnprocessableEntity,
            """{"data":null,"error":{"code":"validation_error","message":"…","fields":{"screenshot":["Not a picture."]}}}""",
        )
        assertEquals(
            FeedbackError.InvalidField(FeedbackField.Screenshot),
            (repository.send(feedback) as ResultNet.Error).error,
        )
    }

    @Test
    fun tooManyAndTooLargeAndOfflineAreTold() = runTest {
        assertEquals(
            FeedbackError.TooManyRequests,
            (feedbackRepository(HttpStatusCode.TooManyRequests, """{"data":null,"error":{"code":"too_many_requests","message":"…"}}""")
                .send(feedback) as ResultNet.Error).error,
        )
        assertEquals(
            FeedbackError.InvalidField(FeedbackField.Screenshot),
            (feedbackRepository(HttpStatusCode.PayloadTooLarge, """{"data":null,"error":{"code":"content_too_large","message":"…"}}""")
                .send(feedback) as ResultNet.Error).error,
        )
        val offline = FeedbackRepositoryImpl(
            FeedbackApiImpl(
                client { throw kotlinx.io.IOException("offline") },
                installationId = { "i" },
                device = FeedbackDevice("web", "0.0.1", 3, null, null),
                language = { "en" },
            ),
        )
        assertEquals(FeedbackError.Network(UiError.Offline), (offline.send(feedback) as ResultNet.Error).error)
    }
}
