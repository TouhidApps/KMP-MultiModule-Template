package bd.kmp.help.data.api

import bd.kmp.common.config.InstallationId
import bd.kmp.help.data.dto.FaqsDto
import bd.kmp.help.data.dto.FeedbackSentDto
import bd.kmp.help.domain.model.Feedback
import bd.kmp.network.ApiEnvelope
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.forms.formData
import io.ktor.client.request.forms.submitFormWithBinaryData
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders

/** Relative (no leading "/") so a UAT build keeps its /uat/ prefix. */
internal object HelpUrls {
    const val FAQS = "api/v1/faqs"
    const val FEEDBACK = "api/v1/feedback"
    const val INSTALLATION_HEADER = "X-Installation-Id"
}

interface FaqApi {
    suspend fun faqs(): ApiEnvelope<FaqsDto>
}

interface FeedbackApi {
    suspend fun send(feedback: Feedback): ApiEnvelope<FeedbackSentDto>
}

/** What the form tells the server about the phone, so admins can reproduce a problem. */
data class FeedbackDevice(
    val platform: String,
    val appVersion: String,
    val build: Int,
    val osVersion: String?,
    val model: String?,
)

class FaqApiImpl(private val client: HttpClient, private val language: () -> String) : FaqApi {
    override suspend fun faqs(): ApiEnvelope<FaqsDto> =
        client.get(HelpUrls.FAQS) { parameter("locale", language()) }.body()
}

/** One `multipart/form-data` call: the texts, the phone's details and the screenshot. */
class FeedbackApiImpl(
    private val client: HttpClient,
    private val installationId: InstallationId,
    private val device: FeedbackDevice,
    private val language: () -> String,
) : FeedbackApi {

    override suspend fun send(feedback: Feedback): ApiEnvelope<FeedbackSentDto> =
        client.submitFormWithBinaryData(
            url = HelpUrls.FEEDBACK,
            formData = formData {
                append("category", feedback.category.apiValue)
                append("message", feedback.message)
                feedback.email?.let { append("email", it) }
                append("platform", device.platform)
                append("appVersion", device.appVersion)
                append("build", device.build.toString())
                device.osVersion?.let { append("osVersion", it) }
                device.model?.let { append("model", it) }
                append("locale", language())
                feedback.screenshot?.let { screenshot ->
                    append(
                        key = "screenshot",
                        value = screenshot.bytes,
                        headers = Headers.build {
                            // The server reads the real type from the bytes.
                            append(HttpHeaders.ContentType, ContentType.Application.OctetStream.toString())
                            append(HttpHeaders.ContentDisposition, "filename=\"${screenshot.fileName.safeFileName()}\"")
                        },
                    )
                }
            },
        ) {
            header(HelpUrls.INSTALLATION_HEADER, installationId.get())
        }.body()

    private fun String.safeFileName() = filter { it.isLetterOrDigit() || it in "._-" }.ifEmpty { DEFAULT_FILE_NAME }

    private companion object {
        const val DEFAULT_FILE_NAME = "screenshot.jpg"
    }
}
