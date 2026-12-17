package bd.kmp.auth.presentation.components

import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.common.localization.Strings
import bd.kmp.ui.error.message

/** The text for [error]; field errors are shown under their field instead. */
internal fun Strings.authMessage(error: AuthError): String = when (error) {
    AuthError.InvalidCredentials -> errorInvalidCredentials
    AuthError.InvalidCode -> errorInvalidCode
    AuthError.InvalidIdToken -> errorInvalidIdToken
    AuthError.ProviderDisabled -> errorProviderDisabled
    AuthError.AccountSuspended -> errorAccountSuspended
    AuthError.SignUpClosed -> errorSignUpClosed
    AuthError.TooManyRequests -> errorTooManyTries
    is AuthError.InvalidField -> fieldMessage(error.field)
    is AuthError.Network -> message(error.error)
}

internal fun Strings.fieldMessage(field: AuthField): String = when (field) {
    AuthField.Email -> errorEmailField
    AuthField.Password -> errorPasswordField
    AuthField.Name -> errorNameField
    AuthField.Code -> errorCodeField
    AuthField.Terms -> errorTermsField
}

/** The error to show under [field], if the current error points at it. */
internal fun AuthError?.on(field: AuthField): Boolean = (this as? AuthError.InvalidField)?.field == field

/** An error that belongs to no field, shown above the main button. */
internal val AuthError?.general: AuthError? get() = this?.takeUnless { it is AuthError.InvalidField }
