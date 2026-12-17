package bd.kmp.user.presentation.password

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.user.domain.usecase.ChangePasswordUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class ChangePasswordViewModel(
    hasPassword: Boolean,
    private val changePassword: ChangePasswordUseCase,
) : BaseViewModel(), ChangePasswordContract {

    private val _state = MutableStateFlow(ChangePasswordState(hasPassword = hasPassword))
    override val state: StateFlow<ChangePasswordState> = _state.asStateFlow()

    override fun onEvent(event: ChangePasswordEvents) {
        when (event) {
            is ChangePasswordEvents.CurrentChanged -> _state.update { it.copy(current = event.password, error = null) }
            is ChangePasswordEvents.NewChanged -> _state.update { it.copy(new = event.password, error = null) }
            ChangePasswordEvents.Submit -> submit()
        }
    }

    private fun submit() {
        val form = _state.value
        if (form.isLoading) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = changePassword(form.hasPassword, form.current, form.new)) {
                // Passwords don't stay in memory longer than needed.
                is ResultNet.Success -> _state.update { it.copy(isLoading = false, isDone = true, current = "", new = "") }
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error) }
            }
        }
    }
}
