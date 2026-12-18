package bd.kmp.notification.data.mapper

import bd.kmp.notification.data.dto.InboxItemDto
import bd.kmp.notification.domain.PushActions
import bd.kmp.notification.domain.model.InboxItem
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.time.Instant

/** Null for an item without an id: it can't be marked read or reported. */
fun InboxItemDto.toDomainOrNull(): InboxItem? {
    val id = id?.takeIf { it.isNotBlank() } ?: return null
    return InboxItem(
        id = id,
        title = title.orEmpty(),
        body = body.orEmpty(),
        imageUrl = imageUrl?.takeIf { it.startsWith("https://") },
        action = PushActions.from(type, target, stringParams(), url),
        sentAt = sentAt?.let { runCatching { Instant.parse(it) }.getOrNull() },
        isRead = readAt != null,
    )
}

private fun InboxItemDto.stringParams(): Map<String, String> =
    (params as? JsonObject).orEmpty().mapNotNull { (key, value) ->
        (value as? JsonPrimitive)?.takeIf { it.isString }?.let { key to it.content }
    }.toMap()
