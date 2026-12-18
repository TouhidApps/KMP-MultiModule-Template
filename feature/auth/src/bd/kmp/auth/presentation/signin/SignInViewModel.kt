package bd.kmp.auth.presentation.signin

import androidx.lifecycle.viewModelScope
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.usecase.GetCurrentUserUseCase
import bd.kmp.auth.domain.usecase.SignInUseCase
import bd.kmp.auth.domain.usecase.SignOutUseCase
import bd.kmp.auth.domain.usecase.SocialSignInUseCase
import bd.kmp.common.base.BaseViewModel
import bd.kmp.common.config.FeatureSwitches
import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.observe
import bd.kmp.network.ResultNet
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class SignInViewModel(
    private val signIn: SignInUseCase,
    private val socialSignIn: SocialSignInUseCase,
    private val getCurrentUser: GetCurrentUserUseCase,
    private val signOut: SignOutUseCase,
    remoteConfig: RemoteConfig,
) : BaseViewModel(), SignInContract {

    private val _state = MutableStateFlow(SignInState(providers = socialSignIn.availableProviders()))
    override val state: StateFlow<SignInState> = _state.asStateFlow()

    private val _actions = MutableSharedFlow<SignInActions>(extraBufferCapacity = 1)
    override val actions: Flow<SignInActions> = _actions

    init {
        viewModelScope.launch {
            val user = (getCurrentUser() as? ResultNet.Success)?.data
            _state.update { it.copy(isCheckingSession = false, user = user) }
        }
        // Admins can close sign-ups (users.sign_up); the link follows the switch.
        viewModelScope.launch {
            remoteConfig.observe(FeatureSwitches.SignUp).collect { on -> _state.update { it.copy(canSignUp = on) } }
        }
    }

    override fun onEvent(event: SignInEvents) {
        when (event) {
            is SignInEvents.EmailChanged -> _state.update { it.copy(email = event.email, error = null) }
            is SignInEvents.PasswordChanged -> _state.update { it.copy(password = event.password, error = null) }
            SignInEvents.Submit -> run(provider = null) { signIn(_state.value.email, _state.value.password) }
            is SignInEvents.SignInWith -> run(event.provider) { socialSignIn(event.provider) }
            SignInEvents.SignOut -> viewModelScope.launch {
                signOut()
                _state.update { it.copy(user = null) }
            }
        }
    }

    /**
     * Runs one sign-in at a time; a null user means the provider sheet was
     * closed. [provider] is hidden when the server has it turned off.
     */
    private fun run(provider: SocialProvider?, attempt: suspend () -> ResultNet<AuthUser?, AuthError>) {
        if (_state.value.isLoading) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            when (val result = attempt()) {
                is ResultNet.Success -> {
                    _state.update { it.copy(isLoading = false, user = result.data ?: it.user, password = "") }
                    if (result.data != null) _actions.emit(SignInActions.SignedIn)
                }
                is ResultNet.Error -> _state.update { state ->
                    val hide = result.error == AuthError.ProviderDisabled
                    state.copy(
                        isLoading = false,
                        error = result.error,
                        providers = if (hide) state.providers - setOfNotNull(provider) else state.providers,
                    )
                }
            }
        }
    }
}
