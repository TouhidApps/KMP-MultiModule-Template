package bd.kmp.notification.data.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
data class InboxDto(
    @SerialName("items") val items: List<InboxItemDto> = emptyList(),
    @SerialName("unread") val unread: Int = 0,
)

@Serializable
data class InboxItemDto(
    @SerialName("id") val id: String? = null,
    @SerialName("type") val type: String? = null,
    @SerialName("title") val title: String? = null,
    @SerialName("body") val body: String? = null,
    @SerialName("imageUrl") val imageUrl: String? = null,
    @SerialName("target") val target: String? = null,
    /** `{"id": "42"}`; read loosely, so a newer server can't break the list. */
    @SerialName("params") val params: JsonElement? = null,
    @SerialName("url") val url: String? = null,
    @SerialName("sentAt") val sentAt: String? = null,
    @SerialName("readAt") val readAt: String? = null,
)

@Serializable
data class UnreadDto(@SerialName("unread") val unread: Int = 0)

@Serializable
data class ReadBodyDto(@SerialName("pushIds") val pushIds: List<String>)

@Serializable
data class PushEventDto(
    @SerialName("pushId") val pushId: String,
    @SerialName("event") val event: String,
    @SerialName("occurredAt") val occurredAt: String,
)

@Serializable
data class PushEventsBodyDto(
    @SerialName("installationId") val installationId: String,
    @SerialName("events") val events: List<PushEventDto>,
)
