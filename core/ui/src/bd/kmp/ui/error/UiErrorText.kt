package bd.kmp.ui.error

import bd.kmp.common.error.UiError
import bd.kmp.common.localization.Strings

/** The localized text for [error]. Screens call `env.strings.message(state.error)`. */
fun Strings.message(error: UiError): String = when (error) {
    UiError.Offline -> errorOffline
    UiError.Timeout -> errorTimeout
    UiError.Unauthorized -> errorUnauthorized
    UiError.NotFound -> errorNotFound
    UiError.Server -> errorServer
    UiError.Maintenance -> errorMaintenance
    UiError.Unknown -> errorUnknown
}
