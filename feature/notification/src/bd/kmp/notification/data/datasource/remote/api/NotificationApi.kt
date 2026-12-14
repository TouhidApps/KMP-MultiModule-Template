package bd.kmp.notification.data.datasource.remote.api

import bd.kmp.notification.data.datasource.remote.dto.NotificationListDto

interface NotificationApi {
    suspend fun getNotifications(): NotificationListDto
}
