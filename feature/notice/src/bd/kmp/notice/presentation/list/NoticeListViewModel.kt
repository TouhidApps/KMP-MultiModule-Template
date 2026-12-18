package bd.kmp.notice.presentation.list

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.error.UiError
import bd.kmp.network.ResultNet
import bd.kmp.network.toUiError
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.usecase.GetNoticesUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class NoticeListState(
    val isLoading: Boolean = false,
    val items: List<Notice> = emptyList(),
    val error: UiError? = null,
)

sealed interface NoticeListEvents {
    data object Load : NoticeListEvents
}

interface NoticeListContract {
    val state: StateFlow<NoticeListState>
    fun onEvent(event: NoticeListEvents)
}

class NoticeListViewModel(private val getNotices: GetNoticesUseCase) : BaseViewModel(), NoticeListContract {

    private val _state = MutableStateFlow(NoticeListState())
    override val state: StateFlow<NoticeListState> = _state.asStateFlow()

    init {
        onEvent(NoticeListEvents.Load)
    }

    override fun onEvent(event: NoticeListEvents) {
        when (event) {
            NoticeListEvents.Load -> load()
        }
    }

    private fun load() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            // Saved notices show at once; a failed refresh keeps them.
            getNotices().collect { result ->
                when (result) {
                    is ResultNet.Success -> _state.update { it.copy(isLoading = false, items = result.data) }
                    is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error.toUiError()) }
                }
            }
        }
    }
}
