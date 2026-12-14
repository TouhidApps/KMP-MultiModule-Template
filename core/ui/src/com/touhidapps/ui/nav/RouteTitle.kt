package com.touhidapps.ui.nav

import androidx.navigation3.runtime.NavKey
import com.touhidapps.common.localization.Strings

/** The top bar title for the screen on top of the back stack. */
fun NavKey?.screenTitle(strings: Strings): String = when (this) {
    is Route.Home -> strings.appName
    is Route.Language -> strings.language
    is Route.FlowerList -> strings.flowerList
    is Route.FlowerDetails -> strings.flowerDetails
    is Route.About -> strings.titleAboutUs
    is Route.AboutNext -> data?.title ?: strings.titleAboutUs
    is Route.More -> strings.more
    is Route.Settings -> strings.settings
    is Route.Notification -> strings.notifications
    else -> strings.appName
}
