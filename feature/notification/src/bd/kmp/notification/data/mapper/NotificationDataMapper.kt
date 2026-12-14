package bd.kmp.notification.data.mapper

import bd.kmp.notification.data.datasource.remote.dto.NotificationDto
import bd.kmp.notification.data.datasource.remote.dto.NotificationListDto
import bd.kmp.notification.domain.model.NotificationData
import bd.kmp.notification.domain.model.NotificationListData

fun NotificationListDto.toDomain(): NotificationListData =
    NotificationListData(notifications = notifications.mapNotNull { it.toDomainOrNull() })

private fun NotificationDto.toDomainOrNull(): NotificationData? {
    val id = id ?: return null
    return NotificationData(
        id = id,
        title = title.orEmpty(),
        body = body.orEmpty(),
        createdAt = createdAt.orEmpty(),
    )
}
