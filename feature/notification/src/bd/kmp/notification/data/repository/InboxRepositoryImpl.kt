package bd.kmp.notification.data.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import bd.kmp.notification.data.api.InboxApi
import bd.kmp.notification.data.mapper.toDomainOrNull
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.repository.InboxRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** One instance for the app, so the list and the badge share [unread]. */
class InboxRepositoryImpl(private val api: InboxApi) : InboxRepository {

    private val _unread = MutableStateFlow(0)
    override val unread: StateFlow<Int> = _unread.asStateFlow()

    override suspend fun inbox(): ResultNet<List<InboxItem>, NetworkError> = safeApiCall {
        val inbox = api.inbox().requireData()
        _unread.value = inbox.unread
        inbox.items.mapNotNull { it.toDomainOrNull() }
    }

    override suspend fun refreshUnread() = count { api.unread().requireData().unread }

    override suspend fun markRead(ids: List<String>) = count { api.markRead(ids).requireData().unread }

    override suspend fun markAllRead() = count { api.markAllRead().requireData().unread }

    private suspend fun count(call: suspend () -> Int): ResultNet<Int, NetworkError> =
        safeApiCall { call().also { _unread.value = it } }
}
