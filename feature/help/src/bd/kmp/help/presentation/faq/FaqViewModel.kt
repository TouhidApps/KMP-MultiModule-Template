package bd.kmp.help.presentation.faq

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.error.UiError
import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.usecase.GetFaqsUseCase
import bd.kmp.network.ResultNet
import bd.kmp.network.toUiError
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** [openId]: the question whose answer shows; one at a time. */
data class FaqState(
    val isLoading: Boolean = false,
    val faqs: List<Faq> = emptyList(),
    val error: UiError? = null,
    val openId: String? = null,
)

sealed interface FaqEvents {
    data object Load : FaqEvents
    data class Toggle(val id: String) : FaqEvents
}

interface FaqContract {
    val state: StateFlow<FaqState>
    fun onEvent(event: FaqEvents)
}

class FaqViewModel(private val getFaqs: GetFaqsUseCase) : BaseViewModel(), FaqContract {

    private val _state = MutableStateFlow(FaqState())
    override val state: StateFlow<FaqState> = _state.asStateFlow()

    init {
        onEvent(FaqEvents.Load)
    }

    override fun onEvent(event: FaqEvents) {
        when (event) {
            FaqEvents.Load -> load()
            is FaqEvents.Toggle -> _state.update { it.copy(openId = event.id.takeIf { id -> id != it.openId }) }
        }
    }

    private fun load() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            // Saved questions show at once; a failed refresh keeps them.
            getFaqs().collect { result ->
                when (result) {
                    is ResultNet.Success -> _state.update { it.copy(isLoading = false, faqs = result.data) }
                    is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error.toUiError()) }
                }
            }
        }
    }
}
