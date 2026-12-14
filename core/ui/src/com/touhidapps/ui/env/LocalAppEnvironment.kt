package com.touhidapps.ui.env

import androidx.compose.runtime.staticCompositionLocalOf
import com.touhidapps.common.env.AppEnvironment

/**
 * The active environment, provided once in App.kt from Koin, so UI such as
 * the top bar title and the version label can read it.
 */
val LocalAppEnvironment = staticCompositionLocalOf<AppEnvironment> {
    error("LocalAppEnvironment not provided. Provide it in App.kt.")
}
