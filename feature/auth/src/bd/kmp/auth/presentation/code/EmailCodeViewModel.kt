package bd.kmp.auth.presentation.code

import androidx.lifecycle.viewModelScope
import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.usecase.SendCodeUseCase
import bd.kmp.auth.domain.usecase.VerifyCodeUseCase
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * Sign in with a code sent by email. It is also "forgot password": the
 * backend has no reset link; the user signs in with a code, then changes the
 * password in their profile. A first code sign-in creates the account.
 */
class EmailCodeViewModel(
    initialEmail: String,
    private val sendCode: SendCodeUseCase,
    private val verifyCode: VerifyCodeUseCase,
) : BaseViewModel(), EmailCodeContract {

    private val _state = MutableStateFlow(EmailCodeState(email = initialEmail))
    override val state: StateFlow<EmailCodeState> = _state.asStateFlow()

    private val _actions = MutableSharedFlow<EmailCodeActions>(extraBufferCapacity = 1)
    override val actions: Flow<EmailCodeActions> = _actions

    override fun onEvent(event: EmailCodeEvents) {
        when (event) {
            is EmailCodeEvents.EmailChanged -> _state.update { it.copy(email = event.email, error = null) }
            is EmailCodeEvents.CodeChanged -> _state.update {
                it.copy(code = event.code.filter(Char::isDigit).take(AuthValidator.CODE_LENGTH), error = null)
            }
            EmailCodeEvents.SendCode -> send()
            EmailCodeEvents.Verify -> verify()
            EmailCodeEvents.ChangeEmail -> _state.update { it.copy(codeSent = false, code = "", error = null) }
        }
    }

    private fun send() = launchStep(
        call = { sendCode(it.email) },
        onSuccess = { _state.update { it.copy(isLoading = false, codeSent = true, code = "") } },
    )

    private fun verify() = launchStep(
        call = { verifyCode(it.email, it.code) },
        onSuccess = {
            _state.update { it.copy(isLoading = false) }
            _actions.emit(EmailCodeActions.SignedIn)
        },
    )

    private fun launchStep(
        call: suspend (EmailCodeState) -> ResultNet<Any, AuthError>,
        onSuccess: suspend () -> Unit,
    ) {
        val form = _state.value
        if (form.isLoading) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = call(form)) {
                is ResultNet.Success -> onSuccess()
                is ResultNet.Error -> _state.update { it.copy(isLoading = false, error = result.error) }
            }
        }
    }
}
