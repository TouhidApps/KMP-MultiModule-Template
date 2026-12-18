package bd.kmp.notification.domain.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.model.InboxItem
import kotlinx.coroutines.flow.StateFlow

/** The server's notification list for this install and its user (latest 30). */
interface InboxRepository {
    /** Unread pushes, for the badge; the last known count when a call fails. */
    val unread: StateFlow<Int>

    suspend fun inbox(): ResultNet<List<InboxItem>, NetworkError>
    suspend fun refreshUnread(): ResultNet<Int, NetworkError>
    suspend fun markRead(ids: List<String>): ResultNet<Int, NetworkError>
    suspend fun markAllRead(): ResultNet<Int, NetworkError>
}
