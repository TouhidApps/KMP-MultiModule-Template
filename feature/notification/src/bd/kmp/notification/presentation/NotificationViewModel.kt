package bd.kmp.notification.presentation

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushEventReporter
import bd.kmp.network.ResultNet
import bd.kmp.network.toUiError
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.usecase.GetInboxUseCase
import bd.kmp.notification.domain.usecase.MarkAllPushesReadUseCase
import bd.kmp.notification.domain.usecase.MarkPushReadUseCase
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class NotificationViewModel(
    private val getInbox: GetInboxUseCase,
    private val markRead: MarkPushReadUseCase,
    private val markAllRead: MarkAllPushesReadUseCase,
    private val reporter: PushEventReporter,
) : BaseViewModel(), NotificationContract {

    private val _state = MutableStateFlow(NotificationState())
    override val state: StateFlow<NotificationState> = _state.asStateFlow()

    private val _actions = MutableSharedFlow<NotificationActions>(extraBufferCapacity = 1)
    override val actions: Flow<NotificationActions> = _actions

    init {
        onEvent(NotificationEvents.Load)
    }

    override fun onEvent(event: NotificationEvents) {
        when (event) {
            NotificationEvents.Load -> load()
            is NotificationEvents.Open -> open(event.item)
            NotificationEvents.MarkAllRead -> readAll()
        }
    }

    private fun load() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = getInbox()) {
                is ResultNet.Success -> _state.update { it.copy(isLoading = false, items = result.data) }
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error.toUiError()) }
            }
        }
    }

    /** A tap counts as `list_opened` even when the item was read already. */
    private fun open(item: InboxItem) {
        reporter.report(item.id, PushEvent.ListOpened)
        viewModelScope.launch {
            if (!item.isRead) {
                setRead { it.id == item.id }
                markRead(item.id)
            }
            _actions.emit(NotificationActions.Perform(item.action))
        }
    }

    private fun readAll() {
        setRead { true }
        viewModelScope.launch { markAllRead() }
    }

    private fun setRead(which: (InboxItem) -> Boolean) = _state.update { state ->
        state.copy(items = state.items.map { if (which(it)) it.copy(isRead = true) else it })
    }
}
