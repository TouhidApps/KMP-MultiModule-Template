package bd.kmp.help.presentation.feedback

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.error.UiError
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.help.domain.usecase.SendFeedbackUseCase
import bd.kmp.help.domain.usecase.ShouldAskEmailUseCase
import bd.kmp.network.ResultNet
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * The form. [askEmail] false when signed in (the server uses the account's).
 * [fieldError] points at one field; [error] and [tooMany] are about the send.
 */
data class FeedbackState(
    val category: FeedbackCategory? = null,
    val message: String = "",
    val email: String = "",
    val screenshot: Screenshot? = null,
    val askEmail: Boolean = false,
    val isSending: Boolean = false,
    val fieldError: FeedbackField? = null,
    val error: UiError? = null,
    val tooMany: Boolean = false,
    val sent: Boolean = false,
)

sealed interface FeedbackEvents {
    data class CategoryChosen(val category: FeedbackCategory) : FeedbackEvents
    data class MessageChanged(val message: String) : FeedbackEvents
    data class EmailChanged(val email: String) : FeedbackEvents
    data class ScreenshotPicked(val screenshot: Screenshot) : FeedbackEvents
    data object RemoveScreenshot : FeedbackEvents
    data object Send : FeedbackEvents
}

interface FeedbackContract {
    val state: StateFlow<FeedbackState>
    fun onEvent(event: FeedbackEvents)
}

class FeedbackViewModel(
    private val sendFeedback: SendFeedbackUseCase,
    private val shouldAskEmail: ShouldAskEmailUseCase,
) : BaseViewModel(), FeedbackContract {

    private val _state = MutableStateFlow(FeedbackState())
    override val state: StateFlow<FeedbackState> = _state.asStateFlow()

    init {
        viewModelScope.launch {
            val ask = shouldAskEmail()
            _state.update { it.copy(askEmail = ask) }
        }
    }

    override fun onEvent(event: FeedbackEvents) {
        when (event) {
            is FeedbackEvents.CategoryChosen -> edit(FeedbackField.Category) { it.copy(category = event.category) }
            is FeedbackEvents.MessageChanged -> edit(FeedbackField.Message) { it.copy(message = event.message) }
            is FeedbackEvents.EmailChanged -> edit(FeedbackField.Email) { it.copy(email = event.email) }
            is FeedbackEvents.ScreenshotPicked -> edit(FeedbackField.Screenshot) { it.copy(screenshot = event.screenshot) }
            FeedbackEvents.RemoveScreenshot -> edit(FeedbackField.Screenshot) { it.copy(screenshot = null) }
            FeedbackEvents.Send -> send()
        }
    }

    /** An edit clears the mistake shown on that field. */
    private fun edit(field: FeedbackField, change: (FeedbackState) -> FeedbackState) = _state.update { state ->
        change(state).let { if (it.fieldError == field) it.copy(fieldError = null) else it }
    }

    private fun send() {
        val form = _state.value
        if (form.isSending) return
        _state.update { it.copy(isSending = true, fieldError = null, error = null, tooMany = false) }
        viewModelScope.launch {
            val email = if (form.askEmail) form.email else ""
            val draft = SendFeedbackUseCase.Draft(form.category, form.message, email, form.screenshot)
            when (val result = sendFeedback(draft)) {
                is ResultNet.Success -> _state.update { it.copy(isSending = false, sent = true) }
                is ResultNet.Error -> _state.update { failed(it, result.error) }
            }
        }
    }

    private fun failed(state: FeedbackState, error: FeedbackError): FeedbackState = when (error) {
        is FeedbackError.InvalidField -> state.copy(isSending = false, fieldError = error.field)
        FeedbackError.TooManyRequests -> state.copy(isSending = false, tooMany = true)
        is FeedbackError.Network -> state.copy(isSending = false, error = error.error)
    }
}
