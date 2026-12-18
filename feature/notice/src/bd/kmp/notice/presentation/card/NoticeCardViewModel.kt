package bd.kmp.notice.presentation.card

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.usecase.DismissNoticeUseCase
import bd.kmp.notice.domain.usecase.GetHomeNoticeUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

data class NoticeCardState(val notice: Notice? = null)

sealed interface NoticeCardEvents {
    /** On start and each time the app comes back. */
    data object Refresh : NoticeCardEvents

    data object Close : NoticeCardEvents
}

interface NoticeCardContract {
    val state: StateFlow<NoticeCardState>
    fun onEvent(event: NoticeCardEvents)
}

/** The home screen's notice. A failed refresh keeps what is shown. */
class NoticeCardViewModel(
    private val getHomeNotice: GetHomeNoticeUseCase,
    private val dismissNotice: DismissNoticeUseCase,
) : BaseViewModel(), NoticeCardContract {

    private val _state = MutableStateFlow(NoticeCardState())
    override val state: StateFlow<NoticeCardState> = _state.asStateFlow()

    init {
        onEvent(NoticeCardEvents.Refresh)
    }

    override fun onEvent(event: NoticeCardEvents) {
        when (event) {
            NoticeCardEvents.Refresh -> refresh()
            NoticeCardEvents.Close -> close()
        }
    }

    private fun refresh() {
        viewModelScope.launch {
            getHomeNotice().collect { result ->
                if (result is ResultNet.Success) _state.value = NoticeCardState(result.data)
            }
        }
    }

    private fun close() {
        val notice = _state.value.notice ?: return
        dismissNotice(notice)
        refresh()
    }
}
