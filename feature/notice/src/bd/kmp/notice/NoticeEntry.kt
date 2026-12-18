package bd.kmp.notice

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.notice.presentation.details.NoticeDetailsContract
import bd.kmp.notice.presentation.details.NoticeDetailsScreen
import bd.kmp.notice.presentation.details.NoticeDetailsViewModel
import bd.kmp.notice.presentation.list.NoticeListContract
import bd.kmp.notice.presentation.list.NoticeListScreen
import bd.kmp.notice.presentation.list.NoticeListViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

fun EntryProviderScope<NavKey>.noticeEntry() {
    entry<Route.Notices>(metadata = TwoPaneScene.twoPane()) {
        val contract: NoticeListContract = koinViewModel<NoticeListViewModel>()
        NoticeListScreen(contract)
    }
    entry<Route.NoticeDetails>(metadata = TwoPaneScene.twoPane()) { key ->
        val contract: NoticeDetailsContract = koinViewModel<NoticeDetailsViewModel>(key = key.noticeId) {
            parametersOf(key.noticeId)
        }
        NoticeDetailsScreen(contract)
    }
}
