package bd.kmp.home

import androidx.compose.runtime.Composable
import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.home.presentation.HomeViewModel
import bd.kmp.home.presentation.HomeContract
import bd.kmp.home.presentation.HomeScreen
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel


/** [top] goes above the home content: the app puts notices and banners there. */
fun EntryProviderScope<NavKey>.homeEntry(top: @Composable () -> Unit = {}) {
    entry<Route.Home>(
        metadata = TwoPaneScene.twoPane()
    ) { key ->

        val homeContract: HomeContract = koinViewModel<HomeViewModel>()

        HomeScreen(homeContract, top)

    }
}
