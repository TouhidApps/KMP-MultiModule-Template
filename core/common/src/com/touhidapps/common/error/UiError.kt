package com.touhidapps.common.error

/**
 * What went wrong, in terms the UI can explain. ViewModels put a [UiError] in
 * their state; screens turn it into text with `Strings.message(error)` from
 * core/ui. Never show raw exception or server messages to users.
 */
enum class UiError {
    Offline,
    Timeout,
    Unauthorized,
    NotFound,
    Server,
    Maintenance,
    Unknown,
}
