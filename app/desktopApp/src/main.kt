package com.touhidapps.kmp

import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import com.touhidapps.common.env.GeneratedEnvironment
import com.touhidapps.common.localization.StringsEn
import org.koin.core.context.startKoin

fun main() {
    // main() runs exactly once on desktop, so unlike iOS's ComposeUIViewController
    // (which can re-enter), Koin can start unconditionally, before any UI runs.
    startKoin {
        modules(listOf(desktopKoinModule) + appModules)
    }

    application {
        Window(onCloseRequest = ::exitApplication, title = StringsEn.appName + GeneratedEnvironment.current.titleSuffix) {
            App()
        }
    }
}
