package bd.kmp.notification.data.api

import bd.kmp.notification.data.dto.PushEventDto
import bd.kmp.notification.data.dto.PushEventsBodyDto
import io.ktor.client.HttpClient
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType

interface PushEventsApi {
    suspend fun send(installationId: String, events: List<PushEventDto>)
}

class PushEventsApiImpl(private val client: HttpClient) : PushEventsApi {
    override suspend fun send(installationId: String, events: List<PushEventDto>) {
        client.post(InboxUrls.EVENTS) {
            contentType(ContentType.Application.Json)
            setBody(PushEventsBodyDto(installationId, events))
        }
    }
}
