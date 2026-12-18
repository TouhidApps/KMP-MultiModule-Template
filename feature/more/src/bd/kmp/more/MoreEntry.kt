package bd.kmp.more

import androidx.compose.runtime.Composable
import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.more.presentation.MoreContract
import bd.kmp.more.presentation.MoreScreen
import bd.kmp.more.presentation.MoreViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

/** [top] goes under the title: the app puts a banner there. */
fun EntryProviderScope<NavKey>.moreEntry(top: @Composable () -> Unit = {}) {
    entry<Route.More>(
        metadata = TwoPaneScene.twoPane()
    ) {
        val contract: MoreContract = koinViewModel<MoreViewModel>()
        MoreScreen(contract, top)
    }
}
