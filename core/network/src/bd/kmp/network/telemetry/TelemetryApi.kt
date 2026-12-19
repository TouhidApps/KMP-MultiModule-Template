package bd.kmp.network.telemetry

import bd.kmp.common.config.InstallationId
import bd.kmp.network.ApiEnvelope
import bd.kmp.network.HttpStatusException
import bd.kmp.network.requireData
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The app and phone, sent with every report. */
data class AppInfo(
    val platform: String,
    val appVersion: String,
    val build: Int,
    val osVersion: String?,
    val model: String?,
)

/** One error for `POST api/v1/app-errors` (docs/features/app-errors.md). */
@Serializable
data class AppErrorDto(
    @SerialName("platform") val platform: String,
    @SerialName("appVersion") val appVersion: String,
    @SerialName("build") val build: Int,
    @SerialName("osVersion") val osVersion: String? = null,
    @SerialName("model") val model: String? = null,
    @SerialName("occurredAt") val occurredAt: String,
    @SerialName("fatal") val fatal: Boolean,
    @SerialName("tag") val tag: String,
    @SerialName("message") val message: String? = null,
    @SerialName("exceptionClass") val exceptionClass: String? = null,
    @SerialName("stackTrace") val stackTrace: String? = null,
    @SerialName("screen") val screen: String? = null,
)

/** One event for `POST api/v1/app-events`: only what the server counts (docs/features/app-analytics.md). */
@Serializable
data class AppEventDto(
    @SerialName("name") val name: String,
    @SerialName("screen") val screen: String? = null,
    @SerialName("element") val element: String? = null,
)

@Serializable
internal data class AppErrorsRequest(@SerialName("errors") val errors: List<AppErrorDto>)

@Serializable
internal data class AppEventsRequest(
    @SerialName("platform") val platform: String,
    @SerialName("appVersion") val appVersion: String,
    @SerialName("events") val events: List<AppEventDto>,
)

@Serializable
internal data class RecordedDto(
    @SerialName("accepted") val accepted: Int = 0,
    @SerialName("enabled") val enabled: Boolean = true,
)

/** Relative (no leading "/") so a UAT build keeps its /uat/ prefix. */
internal object TelemetryUrls {
    const val APP_ERRORS = "api/v1/app-errors"
    const val APP_EVENTS = "api/v1/app-events"
    const val INSTALLATION_HEADER = "X-Installation-Id"
}

/**
 * The two reporting calls. Never throws and never logs: a reporter that
 * reported its own failures would never stop.
 */
class TelemetryApi(private val client: HttpClient, private val installationId: InstallationId) {

    suspend fun sendErrors(errors: List<AppErrorDto>): UploadAnswer =
        post(TelemetryUrls.APP_ERRORS, AppErrorsRequest(errors))

    internal suspend fun sendEvents(request: AppEventsRequest): UploadAnswer =
        post(TelemetryUrls.APP_EVENTS, request)

    private suspend inline fun <reified B : Any> post(path: String, body: B): UploadAnswer = try {
        val recorded = client.post(path) {
            contentType(ContentType.Application.Json)
            header(TelemetryUrls.INSTALLATION_HEADER, installationId.get())
            setBody(body)
        }.body<ApiEnvelope<RecordedDto>>().requireData()
        UploadAnswer.Accepted(recorded.enabled)
    } catch (e: CancellationException) {
        throw e
    } catch (e: HttpStatusException) {
        if (e.code in REFUSED) UploadAnswer.Rejected else UploadAnswer.Failed
    } catch (e: Exception) {
        UploadAnswer.Failed
    }

    private companion object {
        val REFUSED = setOf(400, 413, 422, 429)
    }
}
