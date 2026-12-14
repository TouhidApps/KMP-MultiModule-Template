package bd.kmp.flowers

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.flowers.presentation.flowerDetails.DetailsContract
import bd.kmp.flowers.presentation.flowerDetails.DetailsScreen
import bd.kmp.flowers.presentation.flowerDetails.DetailsViewModel
import bd.kmp.flowers.presentation.flowerList.FlowerListContract
import bd.kmp.flowers.presentation.flowerList.FlowerListScreen
import bd.kmp.flowers.presentation.flowerList.FlowerListViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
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
