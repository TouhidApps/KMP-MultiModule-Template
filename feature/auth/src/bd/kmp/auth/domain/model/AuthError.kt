package bd.kmp.auth.domain.model

import bd.kmp.common.error.UiError
import bd.kmp.network.ErrorNet

/** A field of the sign-in forms that an error can point at. */
enum class AuthField { Email, Password, Name, Code, Terms }

/** Why a sign-in step failed (`error.code` in docs/features/app-auth.md). */
sealed interface AuthError : ErrorNet {
    data object InvalidCredentials : AuthError
    data object InvalidCode : AuthError
    data object InvalidIdToken : AuthError

    /** The server has no client id for this provider: hide its button. */
    data object ProviderDisabled : AuthError
    data object AccountSuspended : AuthError
    data object SignUpClosed : AuthError
    data object TooManyRequests : AuthError

    /** Shown under [field]. */
    data class InvalidField(val field: AuthField) : AuthError

    /** No connection, a server problem and the like. */
    data class Network(val error: UiError) : AuthError
}
