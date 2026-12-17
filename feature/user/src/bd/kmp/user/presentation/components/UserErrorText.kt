package bd.kmp.user.presentation.components

import bd.kmp.common.localization.Strings
import bd.kmp.ui.error.message
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField

/** The text for [error]; field errors are shown under their field instead. */
internal fun Strings.userMessage(error: UserError): String = when (error) {
    UserError.NotSignedIn -> signInToSeeProfile
    UserError.TooManyRequests -> errorTooManyTries
    is UserError.InvalidField -> fieldMessage(error.field)
    is UserError.Network -> message(error.error)
}

internal fun Strings.fieldMessage(field: UserField): String = when (field) {
    UserField.Name -> errorNameField
    UserField.Photo -> errorPhotoField
    UserField.CurrentPassword, UserField.Password -> errorCurrentPasswordField
    UserField.NewPassword -> errorPasswordField
    UserField.Email -> errorEmailUnavailable
    UserField.Code -> errorCodeField
}

/** The message to show under [field], if the current error points at it. */
internal fun Strings.under(error: UserError?, field: UserField): String? =
    fieldMessage(field).takeIf { (error as? UserError.InvalidField)?.field == field }

/** An error that belongs to no field on this form, shown above the main button. */
internal fun Strings.general(error: UserError?, vararg shownFields: UserField): String? {
    if (error == null) return null
    if (error is UserError.InvalidField && error.field in shownFields) return null
    return userMessage(error)
}
