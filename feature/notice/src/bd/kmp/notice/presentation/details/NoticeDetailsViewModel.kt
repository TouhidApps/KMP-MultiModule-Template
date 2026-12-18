package bd.kmp.notice.presentation.details

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.error.UiError
import bd.kmp.network.ResultNet
import bd.kmp.network.toUiError
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.usecase.GetNoticeUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** [ended]: the notice is no longer live (an old push or link). */
data class NoticeDetailsState(
    val isLoading: Boolean = false,
    val notice: Notice? = null,
    val ended: Boolean = false,
    val error: UiError? = null,
)

sealed interface NoticeDetailsEvents {
    data object Load : NoticeDetailsEvents
}

interface NoticeDetailsContract {
    val state: StateFlow<NoticeDetailsState>
    fun onEvent(event: NoticeDetailsEvents)
}

class NoticeDetailsViewModel(
    private val noticeId: String,
    private val getNotice: GetNoticeUseCase,
) : BaseViewModel(), NoticeDetailsContract {

    private val _state = MutableStateFlow(NoticeDetailsState())
    override val state: StateFlow<NoticeDetailsState> = _state.asStateFlow()

    init {
        onEvent(NoticeDetailsEvents.Load)
    }

    override fun onEvent(event: NoticeDetailsEvents) {
        when (event) {
            NoticeDetailsEvents.Load -> load()
        }
    }

    private fun load() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = getNotice(noticeId)) {
                is ResultNet.Success -> _state.update {
                    it.copy(isLoading = false, notice = result.data, ended = result.data == null)
                }
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error.toUiError()) }
            }
        }
    }
}
