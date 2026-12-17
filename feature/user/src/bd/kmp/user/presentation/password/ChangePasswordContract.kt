package bd.kmp.user.presentation.password

import bd.kmp.user.domain.model.UserError
import kotlinx.coroutines.flow.StateFlow

data class ChangePasswordState(
    /** false: a code-only account sets its first password, with no current one. */
    val hasPassword: Boolean = true,
    val current: String = "",
    val new: String = "",
    val isLoading: Boolean = false,
    val error: UserError? = null,
    /** Saved: the screen says so and offers OK. */
    val isDone: Boolean = false,
)

sealed interface ChangePasswordEvents {
    data class CurrentChanged(val password: String) : ChangePasswordEvents
    data class NewChanged(val password: String) : ChangePasswordEvents
    data object Submit : ChangePasswordEvents
}

interface ChangePasswordContract {
    val state: StateFlow<ChangePasswordState>
    fun onEvent(event: ChangePasswordEvents)
}
