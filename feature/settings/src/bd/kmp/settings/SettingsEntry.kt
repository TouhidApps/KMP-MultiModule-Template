package bd.kmp.settings

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.settings.presentation.SettingsContract
import bd.kmp.settings.presentation.SettingsScreen
import bd.kmp.settings.presentation.SettingsViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.settingsEntry() {
    entry<Route.Settings>(
        metadata = TwoPaneScene.twoPane()
    ) {
        val contract: SettingsContract = koinViewModel<SettingsViewModel>()
        SettingsScreen(contract)
    }
}
