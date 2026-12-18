package bd.kmp.notification.data.api

import bd.kmp.common.config.InstallationId
import bd.kmp.network.ApiEnvelope
import bd.kmp.notification.data.dto.InboxDto
import bd.kmp.notification.data.dto.ReadBodyDto
import bd.kmp.notification.data.dto.UnreadDto
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType

/** Relative (no leading "/") so a UAT build keeps its /uat/ prefix. */
internal object InboxUrls {
    const val INBOX = "api/v1/push/inbox"
    const val UNREAD = "api/v1/push/inbox/unread"
    const val READ = "api/v1/push/inbox/read"
    const val READ_ALL = "api/v1/push/inbox/read-all"
    const val EVENTS = "api/v1/push/events"
    const val INSTALLATION_HEADER = "X-Installation-Id"
}

interface InboxApi {
    suspend fun inbox(): ApiEnvelope<InboxDto>
    suspend fun unread(): ApiEnvelope<UnreadDto>
    suspend fun markRead(ids: List<String>): ApiEnvelope<UnreadDto>
    suspend fun markAllRead(): ApiEnvelope<UnreadDto>
}

/**
 * Sends this install's id on every call; the shared client adds the user's
 * token when signed in, so the list also has the user's pushes.
 */
class InboxApiImpl(
    private val client: HttpClient,
    private val installationId: InstallationId,
    /** The app's language code ("en", "bn"): the texts come in it. */
    private val language: () -> String,
) : InboxApi {

    override suspend fun inbox(): ApiEnvelope<InboxDto> =
        client.get(InboxUrls.INBOX) {
            install()
            parameter("locale", language())
        }.body()

    override suspend fun unread(): ApiEnvelope<UnreadDto> = client.get(InboxUrls.UNREAD) { install() }.body()

    override suspend fun markRead(ids: List<String>): ApiEnvelope<UnreadDto> =
        client.post(InboxUrls.READ) {
            install()
            contentType(ContentType.Application.Json)
            setBody(ReadBodyDto(ids))
        }.body()

    override suspend fun markAllRead(): ApiEnvelope<UnreadDto> = client.post(InboxUrls.READ_ALL) { install() }.body()

    private fun HttpRequestBuilder.install() = header(InboxUrls.INSTALLATION_HEADER, installationId.get())
}
