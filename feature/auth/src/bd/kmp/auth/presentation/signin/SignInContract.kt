package bd.kmp.auth.presentation.signin

import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialProvider
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

data class SignInState(
    val isCheckingSession: Boolean = true,
    /** Set when signed in: the screen shows the account and Sign out. */
    val user: AuthUser? = null,
    val email: String = "",
    val password: String = "",
    val providers: List<SocialProvider> = emptyList(),
    /** False while the users.sign_up switch is off: "Create account" is hidden. */
    val canSignUp: Boolean = true,
    val isLoading: Boolean = false,
    val error: AuthError? = null,
)

sealed interface SignInEvents {
    data class EmailChanged(val email: String) : SignInEvents
    data class PasswordChanged(val password: String) : SignInEvents
    data object Submit : SignInEvents
    data class SignInWith(val provider: SocialProvider) : SignInEvents
    data object SignOut : SignInEvents
}

sealed interface SignInActions {
    data object SignedIn : SignInActions
}

interface SignInContract {
    val state: StateFlow<SignInState>
    val actions: Flow<SignInActions>
    fun onEvent(event: SignInEvents)
}
