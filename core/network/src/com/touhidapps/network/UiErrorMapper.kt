package com.touhidapps.network

import com.touhidapps.common.error.UiError

/** What the user should be told. ViewModels store the result in their state. */
fun NetworkError.toUiError(): UiError = when (this) {
    is NetworkError.NoInternet -> UiError.Offline
    is NetworkError.RequestTimeout -> UiError.Timeout
    is NetworkError.Unauthorized -> UiError.Unauthorized
    is NetworkError.NotFound -> UiError.NotFound
    is NetworkError.ServerError,
    is NetworkError.TooManyRequests -> UiError.Server
    is NetworkError.Maintenance -> UiError.Maintenance
    is NetworkError.Conflict,
    is NetworkError.PayloadTooLarge,
    is NetworkError.Serialization,
    is NetworkError.Unknown -> UiError.Unknown
}
