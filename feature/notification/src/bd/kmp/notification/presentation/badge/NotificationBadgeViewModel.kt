package bd.kmp.notification.presentation.badge

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.notification.domain.usecase.RefreshUnreadUseCase
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** The bell's count. It follows the shared inbox, so reading in the list updates it. */
class NotificationBadgeViewModel(
    private val refreshUnread: RefreshUnreadUseCase,
    val unread: StateFlow<Int>,
) : BaseViewModel() {

    /** Asks the server again; a failure keeps the last count. */
    fun refresh() {
        viewModelScope.launch { refreshUnread() }
    }
}
