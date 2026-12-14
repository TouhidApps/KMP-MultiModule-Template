package bd.kmp.notification

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.notification.presentation.NotificationContract
import bd.kmp.notification.presentation.NotificationScreen
import bd.kmp.notification.presentation.NotificationViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.notificationEntry() {
    entry<Route.Notification>(
        metadata = TwoPaneScene.twoPane()
    ) {
        val contract: NotificationContract = koinViewModel<NotificationViewModel>()
        NotificationScreen(contract)
    }
}
