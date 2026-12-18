package bd.kmp.notification.presentation

import bd.kmp.common.error.UiError
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.model.PushAction
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

data class NotificationState(
    val isLoading: Boolean = false,
    val items: List<InboxItem> = emptyList(),
    val error: UiError? = null,
) {
    val hasUnread: Boolean get() = items.any { !it.isRead }
}

sealed interface NotificationEvents {
    data object Load : NotificationEvents
    data class Open(val item: InboxItem) : NotificationEvents
    data object MarkAllRead : NotificationEvents
}

sealed interface NotificationActions {
    /** Open what the push points at (a page, a web link or the store). */
    data class Perform(val action: PushAction) : NotificationActions
}

interface NotificationContract {
    val state: StateFlow<NotificationState>
    val actions: Flow<NotificationActions>
    fun onEvent(event: NotificationEvents)
}
