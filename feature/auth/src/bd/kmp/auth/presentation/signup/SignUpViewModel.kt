package bd.kmp.auth.presentation.signup

import androidx.lifecycle.viewModelScope
import bd.kmp.auth.domain.usecase.RegisterUseCase
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class SignUpViewModel(private val register: RegisterUseCase) : BaseViewModel(), SignUpContract {

    private val _state = MutableStateFlow(SignUpState())
    override val state: StateFlow<SignUpState> = _state.asStateFlow()

    private val _actions = MutableSharedFlow<SignUpActions>(extraBufferCapacity = 1)
    override val actions: Flow<SignUpActions> = _actions

    override fun onEvent(event: SignUpEvents) {
        when (event) {
            is SignUpEvents.NameChanged -> _state.update { it.copy(name = event.name, error = null) }
            is SignUpEvents.EmailChanged -> _state.update { it.copy(email = event.email, error = null) }
            is SignUpEvents.PasswordChanged -> _state.update { it.copy(password = event.password, error = null) }
            is SignUpEvents.TermsChanged -> _state.update { it.copy(acceptedTerms = event.accepted, error = null) }
            SignUpEvents.Submit -> submit()
        }
    }

    private fun submit() {
        val form = _state.value
        if (form.isLoading) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = register(form.email, form.password, form.name, form.acceptedTerms)) {
                is ResultNet.Success -> {
                    _state.update { it.copy(isLoading = false, password = "") }
                    _actions.emit(SignUpActions.SignedIn)
                }
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error) }
            }
        }
    }
}
