package bd.kmp.auth.presentation.signup

import bd.kmp.auth.domain.model.AuthError
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

data class SignUpState(
    val name: String = "",
    val email: String = "",
    val password: String = "",
    /** The required "I agree to the Terms and Privacy policy" checkbox. */
    val acceptedTerms: Boolean = false,
    val isLoading: Boolean = false,
    val error: AuthError? = null,
)

sealed interface SignUpEvents {
    data class NameChanged(val name: String) : SignUpEvents
    data class EmailChanged(val email: String) : SignUpEvents
    data class PasswordChanged(val password: String) : SignUpEvents
    data class TermsChanged(val accepted: Boolean) : SignUpEvents
    data object Submit : SignUpEvents
}

sealed interface SignUpActions {
    data object SignedIn : SignUpActions
}

interface SignUpContract {
    val state: StateFlow<SignUpState>
    val actions: Flow<SignUpActions>
    fun onEvent(event: SignUpEvents)
}
