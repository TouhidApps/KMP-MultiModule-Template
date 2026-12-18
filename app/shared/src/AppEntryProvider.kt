package bd.kmp.app

import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import bd.kmp.about.aboutEntry
import bd.kmp.auth.authEntry
import bd.kmp.flowers.flowersEntry
import bd.kmp.help.helpEntry
import bd.kmp.home.homeEntry
import bd.kmp.language.languageEntry
import bd.kmp.more.moreEntry
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.noticeEntry
import bd.kmp.notice.presentation.banner.BannerSlot
import bd.kmp.notice.presentation.card.HomeNoticeCard
import bd.kmp.notification.notificationEntry
import bd.kmp.settings.settingsEntry
import bd.kmp.user.userEntry

/** Every screen of the app. App status and welcome alerts are overlays, not routes. */
fun appEntryProvider(): (NavKey) -> NavEntry<NavKey> = entryProvider {
    // Home and More show notices and banners from feature/notice through their slots.
    homeEntry(top = {
        HomeNoticeCard()
        BannerSlot(BannerPlacement.HomeTop)
    })
    flowersEntry()
    languageEntry()
    aboutEntry()
    moreEntry(top = { BannerSlot(BannerPlacement.More) })
    notificationEntry()
    noticeEntry()
    helpEntry()
    settingsEntry()
    authEntry()
    userEntry()
}
