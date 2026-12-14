package bd.kmp.language

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.language.presentation.LanguageContract
import bd.kmp.language.presentation.LanguageScreen
import bd.kmp.language.presentation.LanguageViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.languageEntry() {
    entry<Route.Language>(
        metadata = TwoPaneScene.twoPane()
    ) { key ->

        val contract: LanguageContract = koinViewModel<LanguageViewModel>()

        LanguageScreen(contract = contract)

    }

}
