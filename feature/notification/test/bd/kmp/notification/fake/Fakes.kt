package bd.kmp.notification.fake

import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushEventReporter
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.notification.domain.repository.InboxRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlin.time.Instant

fun item(id: String, isRead: Boolean = false, action: PushAction = PushAction.OpenList) = InboxItem(
    id = id,
    title = "Title $id",
    body = "Body $id",
    imageUrl = null,
    action = action,
    sentAt = Instant.parse("2026-12-16T08:40:00Z"),
    isRead = isRead,
)

class FakeInboxRepository(
    var items: ResultNet<List<InboxItem>, NetworkError> = ResultNet.Success(listOf(item("p1"), item("p2", isRead = true))),
) : InboxRepository {
    override val unread = MutableStateFlow(0)
    val markedRead = mutableListOf<List<String>>()
    var markedAllRead = 0
    var unreadRefreshes = 0

    override suspend fun inbox() = items

    override suspend fun refreshUnread(): ResultNet<Int, NetworkError> {
        unreadRefreshes++
        return ResultNet.Success(unread.value)
    }

    override suspend fun markRead(ids: List<String>): ResultNet<Int, NetworkError> {
        markedRead += ids
        return ResultNet.Success(unread.value)
    }

    override suspend fun markAllRead(): ResultNet<Int, NetworkError> {
        markedAllRead++
        unread.value = 0
        return ResultNet.Success(0)
    }
}

class FakeReporter : PushEventReporter {
    val events = mutableListOf<Pair<String, PushEvent>>()
    override fun report(pushId: String, event: PushEvent) {
        events += pushId to event
    }
}
