package bd.kmp.user.presentation.email

import bd.kmp.user.domain.model.UserError
import kotlinx.coroutines.flow.StateFlow

data class ChangeEmailState(
    val email: String = "",
    val code: String = "",
    /** After the code is sent the screen asks for it; the email is fixed until UseAnotherEmail. */
    val codeSent: Boolean = false,
    val isLoading: Boolean = false,
    val error: UserError? = null,
    val isDone: Boolean = false,
)

sealed interface ChangeEmailEvents {
    data class EmailChanged(val email: String) : ChangeEmailEvents
    data class CodeChanged(val code: String) : ChangeEmailEvents
    data object SendCode : ChangeEmailEvents
    data object Confirm : ChangeEmailEvents
    data object UseAnotherEmail : ChangeEmailEvents
}

interface ChangeEmailContract {
    val state: StateFlow<ChangeEmailState>
    fun onEvent(event: ChangeEmailEvents)
}
