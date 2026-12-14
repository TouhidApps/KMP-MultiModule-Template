package bd.kmp.more

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.more.presentation.MoreContract
import bd.kmp.more.presentation.MoreScreen
import bd.kmp.more.presentation.MoreViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.moreEntry() {
    entry<Route.More>(
        metadata = TwoPaneScene.twoPane()
    ) {
        val contract: MoreContract = koinViewModel<MoreViewModel>()
        MoreScreen(contract)
    }
}
