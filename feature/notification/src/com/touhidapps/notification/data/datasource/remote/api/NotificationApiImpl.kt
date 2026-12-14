package com.touhidapps.notification.data.datasource.remote.api

import com.touhidapps.notification.data.datasource.remote.dto.NotificationListDto
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get

private object ApiUrls {
    // TODO - point this at your real backend endpoint
    // Relative (no leading "/") so a path-based UAT base URL keeps its prefix.
    const val NOTIFICATIONS = "api/demo/notifications.php"
}

class NotificationApiImpl(private val client: HttpClient) : NotificationApi {
    override suspend fun getNotifications(): NotificationListDto {
        return client.get(ApiUrls.NOTIFICATIONS).body()
    }
}
