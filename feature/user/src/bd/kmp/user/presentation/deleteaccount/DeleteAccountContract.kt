package bd.kmp.user.presentation.deleteaccount

import bd.kmp.user.domain.model.UserError
import kotlinx.coroutines.flow.StateFlow

data class DeleteAccountState(
    /** false: deletion is confirmed with an emailed code instead of the password. */
    val hasPassword: Boolean = true,
    val password: String = "",
    val code: String = "",
    val codeSent: Boolean = false,
    val isLoading: Boolean = false,
    val error: UserError? = null,
    /** Deleted and signed out: the screen says so and offers OK, which goes home. */
    val isDone: Boolean = false,
)

sealed interface DeleteAccountEvents {
    data class PasswordChanged(val password: String) : DeleteAccountEvents
    data class CodeChanged(val code: String) : DeleteAccountEvents
    data object SendCode : DeleteAccountEvents
    data object Delete : DeleteAccountEvents
}

interface DeleteAccountContract {
    val state: StateFlow<DeleteAccountState>
    fun onEvent(event: DeleteAccountEvents)
}
