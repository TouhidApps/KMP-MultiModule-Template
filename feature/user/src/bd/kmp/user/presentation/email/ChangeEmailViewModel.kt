package bd.kmp.user.presentation.email

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.usecase.ChangeEmailUseCase
import bd.kmp.user.domain.usecase.SendEmailChangeCodeUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class ChangeEmailViewModel(
    private val sendCode: SendEmailChangeCodeUseCase,
    private val changeEmail: ChangeEmailUseCase,
) : BaseViewModel(), ChangeEmailContract {

    private val _state = MutableStateFlow(ChangeEmailState())
    override val state: StateFlow<ChangeEmailState> = _state.asStateFlow()

    override fun onEvent(event: ChangeEmailEvents) {
        when (event) {
            is ChangeEmailEvents.EmailChanged -> _state.update { it.copy(email = event.email, error = null) }
            is ChangeEmailEvents.CodeChanged -> _state.update { it.copy(code = event.code, error = null) }
            ChangeEmailEvents.SendCode -> run({ sendCode(_state.value.email) }) { it.copy(codeSent = true) }
            ChangeEmailEvents.Confirm -> run({ changeEmail(_state.value.email, _state.value.code) }) {
                it.copy(isDone = true)
            }
            ChangeEmailEvents.UseAnotherEmail -> _state.update { it.copy(codeSent = false, code = "", error = null) }
        }
    }

    private fun <T> run(call: suspend () -> ResultNet<T, UserError>, onSuccess: (ChangeEmailState) -> ChangeEmailState) {
        if (_state.value.isLoading) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = call()) {
                is ResultNet.Success -> _state.update { onSuccess(it.copy(isLoading = false)) }
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error) }
            }
        }
    }
}
