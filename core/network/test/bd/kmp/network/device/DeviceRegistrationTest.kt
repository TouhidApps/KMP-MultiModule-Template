package bd.kmp.network.device

import bd.kmp.common.device.PushTokenSource
import bd.kmp.common.platform.DeviceDetails
import bd.kmp.network.ApiEnvelope
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DeviceRegistrationTest {

    private class FakePushTokens(token: String? = null) : PushTokenSource {
        val current = MutableStateFlow(token)
        override val tokens = current
    }

    private val sent = mutableListOf<JsonObject>()
    private var failNext = false
    private var method: HttpMethod? = null
    private var path = ""

    private val pushTokens = FakePushTokens()
    private val accountChanges = MutableSharedFlow<Unit>(extraBufferCapacity = 4)

    private val answer = """{"data":{"id":"d1","signedIn":false,"pushEnabled":true,"testDevice":true},"error":null}"""

    /** Answers in the test's own time, so runCurrent() sees each check-in. */
    private inner class DirectApi : DeviceApi {
        override suspend fun checkIn(body: DeviceCheckInDto): ApiEnvelope<DeviceDto> {
            sent += Json.encodeToJsonElement(DeviceCheckInDto.serializer(), body).jsonObject
            if (failNext) {
                failNext = false
                throw IOException("offline")
            }
            return ApiEnvelope(data = DeviceDto(id = "d1"))
        }
    }

    private fun TestScope.registration(model: String = "Pixel 9", direct: Boolean = false) = DeviceRegistration(
        api = if (direct) DirectApi() else DeviceSource(
            createHttpClient(
                NetworkConfig("https://test.local/uat/", isDebug = false, maxRetries = 0),
                engine = MockEngine { request ->
                    method = request.method
                    path = request.url.encodedPath
                    sent += Json.parseToJsonElement(request.body.toByteArray().decodeToString()).jsonObject
                    if (failNext) {
                        failNext = false
                        respond("", HttpStatusCode.InternalServerError)
                    } else {
                        respond(answer, headers = headersOf(HttpHeaders.ContentType, "application/json"))
                    }
                },
            ),
        ),
        app = DeviceApp(platform = "android", appVersion = "1.2.0", build = 12, testBuild = true),
        installationId = { "0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b" },
        details = { DeviceDetails.of(osVersion = "15", model = model) },
        language = { "bn" },
        pushTokens = pushTokens,
        accountChanges = accountChanges,
        scope = backgroundScope,
    )

    private fun JsonObject.text(key: String) = get(key)?.jsonPrimitive?.content

    @Test
    fun checkInPostsTheDeviceDetails() = runTest {
        val result = registration().checkIn(pushToken = "fcm-1")

        assertEquals(HttpMethod.Post, method)
        assertEquals("/uat/api/v1/devices", path)
        val body = sent.single()
        assertEquals("0193a5b2-7c1d-4e8f-9a0b-1c2d3e4f5a6b", body.text("installationId"))
        assertEquals("android", body.text("platform"))
        assertEquals("1.2.0", body.text("appVersion"))
        assertEquals("12", body.text("build"))
        assertEquals("15", body.text("osVersion"))
        assertEquals("Pixel 9", body.text("model"))
        assertEquals("bn", body.text("locale"))
        assertEquals("fcm-1", body.text("pushToken"))
        assertEquals("true", body.text("testBuild"))
        val device = assertIs<ResultNet.Success<DeviceStatus>>(result).data
        assertEquals(DeviceStatus(signedIn = false, pushEnabled = true, testDevice = true), device)
    }

    @Test
    fun withoutAPushTokenTheFieldIsLeftOut() = runTest {
        registration().checkIn(pushToken = null)
        assertFalse(sent.single().containsKey("pushToken"))
    }

    @Test
    fun aFailedCheckInIsAnError() = runTest {
        failNext = true
        assertIs<ResultNet.Error<NetworkError>>(registration().checkIn(pushToken = null))
    }

    @Test
    fun checksInOnStartOnTokenChangeAndOnAccountChange() = runTest {
        registration(direct = true).start()
        runCurrent()
        assertEquals(1, sent.size)
        assertNull(sent.last().text("pushToken"))

        pushTokens.current.value = "fcm-1"
        runCurrent()
        assertEquals(2, sent.size)
        assertEquals("fcm-1", sent.last().text("pushToken"))

        pushTokens.current.value = "fcm-1"
        runCurrent()
        assertEquals(2, sent.size)

        accountChanges.emit(Unit)
        runCurrent()
        assertEquals(3, sent.size)
        assertEquals("fcm-1", sent.last().text("pushToken"))
    }

    @Test
    fun aFailureDoesNotStopLaterCheckIns() = runTest {
        failNext = true
        registration(direct = true).start()
        runCurrent()
        accountChanges.emit(Unit)
        runCurrent()
        assertEquals(2, sent.size)
    }

    @Test
    fun startingTwiceRunsOnce() = runTest {
        val registration = registration(direct = true)
        registration.start()
        registration.start()
        runCurrent()
        assertEquals(1, sent.size)
    }

    @Test
    fun longValuesAreCutToTheServerLimit() = runTest {
        registration(model = "m".repeat(150)).checkIn(pushToken = null)
        assertEquals(DeviceDetails.MAX_LENGTH, sent.single().text("model")?.length)
        assertTrue(sent.single().text("osVersion") == "15")
    }
}
