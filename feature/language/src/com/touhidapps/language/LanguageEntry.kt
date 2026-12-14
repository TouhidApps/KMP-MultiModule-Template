package com.touhidapps.language

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import com.touhidapps.language.presentation.LanguageContract
import com.touhidapps.language.presentation.LanguageScreen
import com.touhidapps.language.presentation.LanguageViewModel
import com.touhidapps.ui.nav.Route
import com.touhidapps.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.languageEntry() {
    entry<Route.Language>(
        metadata = TwoPaneScene.twoPane()
    ) { key ->

        val contract: LanguageContract = koinViewModel<LanguageViewModel>()

        LanguageScreen(contract = contract)

    }

}
