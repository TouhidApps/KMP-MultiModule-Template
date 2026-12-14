package com.touhidapps.kmp

import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import com.touhidapps.about.aboutEntry
import com.touhidapps.flowers.flowersEntry
import com.touhidapps.home.homeEntry
import com.touhidapps.language.languageEntry
import com.touhidapps.more.moreEntry
import com.touhidapps.notification.notificationEntry
import com.touhidapps.settings.settingsEntry

/** Every screen of the app. App status and welcome alerts are overlays, not routes. */
fun appEntryProvider(): (NavKey) -> NavEntry<NavKey> = entryProvider {
    homeEntry()
    flowersEntry()
    languageEntry()
    aboutEntry()
    moreEntry()
    notificationEntry()
    settingsEntry()
}
