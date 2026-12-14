package com.touhidapps.ui.error

import com.touhidapps.common.error.UiError
import com.touhidapps.common.localization.Strings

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
