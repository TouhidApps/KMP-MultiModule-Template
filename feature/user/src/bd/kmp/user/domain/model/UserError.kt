package bd.kmp.user.domain.model

import bd.kmp.common.error.UiError
import bd.kmp.network.ErrorNet

/** A field of the profile forms that an error can point at (the API's `fields` keys). */
enum class UserField { Name, Photo, CurrentPassword, NewPassword, Email, Code, Password }

/** Why a profile change failed (`error.code` in docs/features/app-profile.md). */
sealed interface UserError : ErrorNet {
    /** No session, or it ended: the screen offers Sign in. */
    data object NotSignedIn : UserError
    data object TooManyRequests : UserError

    /** Shown under [field]. */
    data class InvalidField(val field: UserField) : UserError

    /** No connection, a server problem and the like. */
    data class Network(val error: UiError) : UserError
}
