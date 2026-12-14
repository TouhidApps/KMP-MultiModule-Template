package bd.kmp.notification.domain.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.model.NotificationListData

interface NotificationRepository {
    suspend fun getNotifications(): ResultNet<NotificationListData, NetworkError>

    /** Marks read locally (in-memory) so re-opening the list keeps state within the session. */
    fun markRead(id: Int)

    fun markAllRead()
}
