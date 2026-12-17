package bd.kmp.user.presentation.deleteaccount

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.usecase.DeleteAccountUseCase
import bd.kmp.user.domain.usecase.SendDeleteCodeUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class DeleteAccountViewModel(
    hasPassword: Boolean,
    private val sendCode: SendDeleteCodeUseCase,
    private val deleteAccount: DeleteAccountUseCase,
) : BaseViewModel(), DeleteAccountContract {

    private val _state = MutableStateFlow(DeleteAccountState(hasPassword = hasPassword))
    override val state: StateFlow<DeleteAccountState> = _state.asStateFlow()

    override fun onEvent(event: DeleteAccountEvents) {
        when (event) {
            is DeleteAccountEvents.PasswordChanged -> _state.update { it.copy(password = event.password, error = null) }
            is DeleteAccountEvents.CodeChanged -> _state.update { it.copy(code = event.code, error = null) }
            DeleteAccountEvents.SendCode -> run({ sendCode() }) { it.copy(codeSent = true) }
            DeleteAccountEvents.Delete -> run({ delete() }) { it.copy(isDone = true, password = "", code = "") }
        }
    }

    private suspend fun delete(): ResultNet<Unit, UserError> {
        val form = _state.value
        return if (form.hasPassword) deleteAccount(password = form.password, code = null)
        else deleteAccount(password = null, code = form.code)
    }

    private fun run(call: suspend () -> ResultNet<Unit, UserError>, onSuccess: (DeleteAccountState) -> DeleteAccountState) {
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
