package bd.kmp.about

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.about.presentation.AboutContract
import bd.kmp.about.presentation.AboutScreen
import bd.kmp.about.presentation.AboutScreenContent
import bd.kmp.about.presentation.AboutViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.aboutEntry() {

    entry<Route.About>(
        metadata = TwoPaneScene.twoPane()
    ) { key ->

        val contract: AboutContract = koinViewModel<AboutViewModel>()

        AboutScreen(contract)

    }

    entry<Route.AboutNext>(
        metadata = TwoPaneScene.twoPane()
    ) { key ->

        AboutScreenContent(key.data?.aboutType ?: "")

    }

}
