package bd.kmp.auth.presentation.code

import bd.kmp.auth.domain.model.AuthError
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

data class EmailCodeState(
    val email: String = "",
    val code: String = "",
    /** After the code is sent the screen asks for it; the email is fixed until ChangeEmail. */
    val codeSent: Boolean = false,
    val isLoading: Boolean = false,
    val error: AuthError? = null,
)

sealed interface EmailCodeEvents {
    data class EmailChanged(val email: String) : EmailCodeEvents
    data class CodeChanged(val code: String) : EmailCodeEvents
    data object SendCode : EmailCodeEvents
    data object Verify : EmailCodeEvents
    data object ChangeEmail : EmailCodeEvents
}

sealed interface EmailCodeActions {
    data object SignedIn : EmailCodeActions
}

interface EmailCodeContract {
    val state: StateFlow<EmailCodeState>
    val actions: Flow<EmailCodeActions>
    fun onEvent(event: EmailCodeEvents)
}
