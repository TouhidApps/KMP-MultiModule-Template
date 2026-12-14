package com.touhidapps.flowers

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import com.touhidapps.flowers.presentation.flowerDetails.DetailsContract
import com.touhidapps.flowers.presentation.flowerDetails.DetailsScreen
import com.touhidapps.flowers.presentation.flowerDetails.DetailsViewModel
import com.touhidapps.flowers.presentation.flowerList.FlowerListContract
import com.touhidapps.flowers.presentation.flowerList.FlowerListScreen
import com.touhidapps.flowers.presentation.flowerList.FlowerListViewModel
import com.touhidapps.ui.nav.Route
import com.touhidapps.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

fun EntryProviderScope<NavKey>.flowersEntry() {

    entry<Route.FlowerList>(metadata = TwoPaneScene.twoPane()) {
        val contract: FlowerListContract = koinViewModel<FlowerListViewModel>()
        FlowerListScreen(contract)
    }

    entry<Route.FlowerDetails>(metadata = TwoPaneScene.twoPane()) { key ->
        val contract: DetailsContract = koinViewModel<DetailsViewModel> { parametersOf(key.flowerId) }
        DetailsScreen(contract)
    }
}
